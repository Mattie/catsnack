use crate::limits::checked_increment;
use crate::syntax::{IncludePolicy, ParsedNode, decision_calls, location, parse_source};
use crate::{
    CatsnackError, DiagnosticCode, IncludeFrame, Limits, SourceLocation, SourceSpan, SyntaxProfile,
    TargetOs,
};
use cap_std::ambient_authority;
use cap_std::fs::Dir;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const ENTRY_ROOT_ID: &str = "__ENTRY__";

/// An opened filesystem authority used for entry or named-root access.
#[derive(Clone)]
pub struct FileRoot {
    pub(crate) id: String,
    pub(crate) dir: Arc<Dir>,
    pub(crate) ambient_path: PathBuf,
    pub(crate) named: bool,
}

impl FileRoot {
    /// Open the default entry root with ambient authority at the caller boundary.
    pub fn entry(path: impl AsRef<Path>) -> Result<Self, CatsnackError> {
        Self::open(ENTRY_ROOT_ID, path.as_ref(), false)
    }

    /// Open an explicitly named root with ambient authority at the caller boundary.
    pub fn named(name: &str, path: impl AsRef<Path>) -> Result<Self, CatsnackError> {
        if !valid_root_name(name) {
            return Err(CatsnackError::new(
                DiagnosticCode::Root,
                format!("invalid root name '{name}'; expected [A-Z][A-Z0-9_]*"),
            ));
        }
        Self::open(name, path.as_ref(), true)
    }

    fn open(id: &str, path: &Path, named: bool) -> Result<Self, CatsnackError> {
        let dir = Dir::open_ambient_dir(path, ambient_authority()).map_err(|error| {
            CatsnackError::new(
                DiagnosticCode::Root,
                format!("cannot open root '{}': {error}", path.display()),
            )
        })?;
        Ok(Self {
            id: id.to_owned(),
            dir: Arc::new(dir),
            ambient_path: path.to_path_buf(),
            named,
        })
    }

    fn display_path(&self, relative: &Path) -> String {
        if self.named {
            let relative = relative.to_string_lossy().replace('\\', "/");
            format!("%{}%/{relative}", self.id)
        } else {
            self.ambient_path.join(relative).display().to_string()
        }
    }
}

fn valid_root_name(name: &str) -> bool {
    let mut characters = name.chars();
    matches!(characters.next(), Some('A'..='Z'))
        && characters.all(|character| {
            character.is_ascii_uppercase() || character.is_ascii_digit() || character == '_'
        })
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
struct SourceIdentity {
    root_id: String,
    canonical_relative: PathBuf,
}

#[derive(Clone, Debug)]
pub(crate) struct Source {
    identity: SourceIdentity,
    authority_root_id: String,
    pub(crate) display_path: String,
    pub(crate) text: Arc<str>,
    parsed: Arc<Vec<ParsedNode>>,
}

#[derive(Clone, Debug)]
pub(crate) enum PlanNodeKind {
    Literal(String),
    Escaped(String),
    Value {
        expression: String,
        evaluation_expression: String,
    },
    Include {
        request: String,
        policy: IncludePolicy,
        resolved_path: Option<String>,
        child: Option<Box<PlannedSource>>,
        warning: Option<CatsnackError>,
    },
    Conditional {
        arms: Vec<PlannedConditionalArm>,
        else_nodes: Option<Vec<PlanNode>>,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct PlannedConditionalArm {
    pub(crate) expression: String,
    pub(crate) evaluation_expression: String,
    pub(crate) span: SourceSpan,
    pub(crate) nodes: Vec<PlanNode>,
}

#[derive(Clone, Debug)]
pub(crate) struct PlanNode {
    pub(crate) id: u64,
    pub(crate) parent_id: Option<u64>,
    pub(crate) source: Arc<Source>,
    pub(crate) span: SourceSpan,
    pub(crate) kind: PlanNodeKind,
}

#[derive(Clone, Debug)]
pub(crate) struct PlannedSource {
    pub(crate) source: Arc<Source>,
    pub(crate) nodes: Vec<PlanNode>,
}

/// One statically discovered expression reference across all planned arms.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Reference {
    pub name: String,
    pub source: SourceLocation,
}

/// Every reference site, including its physical Markdown owner when file-backed.
#[derive(Clone, Debug, serde::Serialize)]
pub struct ReferenceSite {
    pub name: String,
    pub source: SourceLocation,
    pub source_path: Option<PathBuf>,
}

/// One unique literal question and all its occurrences in this plan.
#[derive(Clone, Debug, serde::Serialize)]
pub struct Decision {
    pub id: String,
    pub question: String,
    pub sources: Vec<SourceLocation>,
}

/// A frozen file graph ready for repeated deterministic rendering.
#[derive(Clone, Debug)]
pub struct Plan {
    pub(crate) root: PlannedSource,
    pub(crate) limits: Limits,
    pub(crate) target_os: TargetOs,
    references: Vec<Reference>,
    reference_sites: Vec<ReferenceSite>,
    decisions: Vec<Decision>,
    source_paths: Vec<PathBuf>,
    warnings: Vec<CatsnackError>,
}

impl Plan {
    /// Return the bounds selected when this plan was built.
    pub fn limits(&self) -> &Limits {
        &self.limits
    }
    /// Return unique inline questions in discovery order, including every arm.
    pub fn decisions(&self) -> &[Decision] {
        &self.decisions
    }

    /// Return every static reference occurrence with its physical source owner.
    pub fn reference_sites(&self) -> &[ReferenceSite] {
        &self.reference_sites
    }
    /// Return static references from every conditional arm in source order.
    pub fn required_references(&self) -> &[Reference] {
        &self.references
    }

    pub fn source_paths(&self) -> &[PathBuf] {
        &self.source_paths
    }

    /// Return standard missing-include warnings from the entire frozen graph.
    pub fn warnings(&self) -> &[CatsnackError] {
        &self.warnings
    }
}

/// Builds one immutable plan from opened roots and an entry-relative path.
pub struct Planner {
    roots: BTreeMap<String, FileRoot>,
    profile: SyntaxProfile,
    limits: Limits,
    target_os: TargetOs,
    cache: HashMap<SourceIdentity, Arc<Source>>,
    active: HashSet<SourceIdentity>,
    references: Vec<Reference>,
    seen_references: HashSet<String>,
    reference_sites: Vec<ReferenceSite>,
    decisions: Vec<Decision>,
    decision_indices: HashMap<String, usize>,
    source_paths: Vec<PathBuf>,
    warnings: Vec<CatsnackError>,
    unique_source_bytes: usize,
    include_edges: usize,
    value_nodes: usize,
    conditional_arms: usize,
    next_node_id: u64,
}

impl Planner {
    pub fn new(
        entry_root: FileRoot,
        named_roots: impl IntoIterator<Item = FileRoot>,
        profile: SyntaxProfile,
        limits: Limits,
    ) -> Result<Self, CatsnackError> {
        Self::with_optional_entry_root(Some(entry_root), named_roots, profile, limits)
    }

    /// Build a planner for a virtual stdin entry.
    ///
    /// With no entry root, relative includes fail closed while explicitly named
    /// roots remain available. Supplying an entry root gives relative includes
    /// the same capability base as file-backed plans.
    pub fn for_stdin(
        entry_root: Option<FileRoot>,
        named_roots: impl IntoIterator<Item = FileRoot>,
        profile: SyntaxProfile,
        limits: Limits,
    ) -> Result<Self, CatsnackError> {
        Self::with_optional_entry_root(entry_root, named_roots, profile, limits)
    }

    fn with_optional_entry_root(
        entry_root: Option<FileRoot>,
        named_roots: impl IntoIterator<Item = FileRoot>,
        profile: SyntaxProfile,
        limits: Limits,
    ) -> Result<Self, CatsnackError> {
        limits.validate()?;
        let mut roots = BTreeMap::new();
        if let Some(entry_root) = entry_root {
            roots.insert(entry_root.id.clone(), entry_root);
        }
        let mut named_root_count = 0_usize;
        for root in named_roots {
            if roots.contains_key(&root.id) {
                return Err(CatsnackError::new(
                    DiagnosticCode::Root,
                    format!("root '{}' is registered more than once", root.id),
                ));
            }
            named_root_count = named_root_count.saturating_add(1);
            roots.insert(root.id.clone(), root);
        }
        if named_root_count > limits.named_roots {
            return Err(CatsnackError::new(
                DiagnosticCode::LimitNamedRoots,
                format!(
                    "{} named roots exceed the limit of {}",
                    named_root_count, limits.named_roots
                ),
            ));
        }
        Ok(Self {
            roots,
            profile,
            limits,
            target_os: TargetOs::current(),
            cache: HashMap::new(),
            active: HashSet::new(),
            references: Vec::new(),
            seen_references: HashSet::new(),
            reference_sites: Vec::new(),
            decisions: Vec::new(),
            decision_indices: HashMap::new(),
            source_paths: Vec::new(),
            warnings: Vec::new(),
            unique_source_bytes: 0,
            include_edges: 0,
            value_nodes: 0,
            conditional_arms: 0,
            next_node_id: 1,
        })
    }

    /// Select the operating system whose frozen built-in defines this plan uses.
    pub fn with_target_os(mut self, target_os: TargetOs) -> Self {
        self.target_os = target_os;
        self
    }

    pub fn plan(mut self, entry_relative: impl AsRef<Path>) -> Result<Plan, CatsnackError> {
        let root = self
            .build_source(ENTRY_ROOT_ID, entry_relative.as_ref(), 1, None, &[], 0)
            .map_err(|mut error| {
                if error.code == DiagnosticCode::MissingEntry {
                    error.code = DiagnosticCode::IncludePath;
                }
                error
            })?;
        Ok(Plan {
            root,
            limits: self.limits,
            target_os: self.target_os,
            references: self.references,
            reference_sites: self.reference_sites,
            decisions: self.decisions,
            source_paths: self.source_paths,
            warnings: self.warnings,
        })
    }

    /// Plan a virtual stdin entry whose relative includes start at the entry root.
    pub fn plan_bytes(mut self, bytes: &[u8]) -> Result<Plan, CatsnackError> {
        if bytes.len() > self.limits.source_bytes_per_file {
            return Err(CatsnackError::new(
                DiagnosticCode::LimitSourceFile,
                format!(
                    "stdin is larger than the {} byte per-file limit",
                    self.limits.source_bytes_per_file
                ),
            ));
        }
        self.unique_source_bytes = bytes.len();
        if self.unique_source_bytes > self.limits.total_unique_source_bytes {
            return Err(CatsnackError::new(
                DiagnosticCode::LimitSourceTotal,
                format!(
                    "unique source bytes exceed the {} byte limit",
                    self.limits.total_unique_source_bytes
                ),
            ));
        }
        let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
        let text = std::str::from_utf8(bytes).map_err(|error| {
            let valid = &bytes[..error.valid_up_to()];
            let valid_text = std::str::from_utf8(valid).unwrap_or_default();
            CatsnackError::new(
                DiagnosticCode::Utf8,
                format!("stdin is not valid UTF-8: {error}"),
            )
            .at(location("<stdin>", valid_text, valid_text.len()))
        })?;
        let parsed = parse_source(
            text,
            "<stdin>",
            self.profile,
            self.limits.expression_bytes,
            self.limits.conditional_arms,
            self.limits.conditional_depth,
        )?;
        let source = Arc::new(Source {
            identity: SourceIdentity {
                root_id: "__VIRTUAL_STDIN__".to_owned(),
                canonical_relative: PathBuf::from("__stdin__"),
            },
            authority_root_id: ENTRY_ROOT_ID.to_owned(),
            display_path: "<stdin>".to_owned(),
            text: Arc::from(text),
            parsed: Arc::new(parsed),
        });
        self.active.insert(source.identity.clone());
        let root = self.build_loaded_source(&source, 1, None, &[], 0)?;
        self.active.remove(&source.identity);
        Ok(Plan {
            root,
            limits: self.limits,
            target_os: self.target_os,
            references: self.references,
            reference_sites: self.reference_sites,
            decisions: self.decisions,
            source_paths: self.source_paths,
            warnings: self.warnings,
        })
    }

    fn build_source(
        &mut self,
        root_id: &str,
        requested: &Path,
        depth: usize,
        parent_id: Option<u64>,
        include_stack: &[IncludeFrame],
        conditional_depth: usize,
    ) -> Result<PlannedSource, CatsnackError> {
        if depth > self.limits.include_depth {
            return Err(CatsnackError::new(
                DiagnosticCode::LimitIncludeDepth,
                format!(
                    "include depth {depth} exceeds the limit of {}",
                    self.limits.include_depth
                ),
            )
            .with_include_stack(include_stack.to_vec()));
        }

        let source = self
            .load_source(root_id, requested)
            .map_err(|error| error.with_include_stack(include_stack.to_vec()))?;
        if !self.active.insert(source.identity.clone()) {
            return Err(CatsnackError::new(
                DiagnosticCode::Cycle,
                format!("include cycle reaches '{}'", source.display_path),
            )
            .at(location(&source.display_path, &source.text, 0))
            .with_include_stack(include_stack.to_vec()));
        }

        let result =
            self.build_loaded_source(&source, depth, parent_id, include_stack, conditional_depth);
        self.active.remove(&source.identity);
        result
    }

    fn build_loaded_source(
        &mut self,
        source: &Arc<Source>,
        depth: usize,
        parent_id: Option<u64>,
        include_stack: &[IncludeFrame],
        conditional_depth: usize,
    ) -> Result<PlannedSource, CatsnackError> {
        let nodes = self.build_nodes(
            source,
            source.parsed.as_slice(),
            depth,
            parent_id,
            include_stack,
            conditional_depth,
        )?;
        Ok(PlannedSource {
            source: source.clone(),
            nodes,
        })
    }

    fn build_nodes(
        &mut self,
        source: &Arc<Source>,
        parsed_nodes: &[ParsedNode],
        include_depth: usize,
        parent_id: Option<u64>,
        include_stack: &[IncludeFrame],
        conditional_depth: usize,
    ) -> Result<Vec<PlanNode>, CatsnackError> {
        let mut planned_nodes = Vec::with_capacity(parsed_nodes.len());
        for parsed in parsed_nodes {
            let id = self.allocate_node_id()?;
            let (span, kind) = match parsed {
                ParsedNode::Literal { text, span } => (*span, PlanNodeKind::Literal(text.clone())),
                ParsedNode::Escaped { text, span } => (*span, PlanNodeKind::Escaped(text.clone())),
                ParsedNode::Value {
                    expression,
                    references,
                    span,
                } => {
                    self.value_nodes = checked_increment(
                        self.value_nodes,
                        self.limits.value_nodes,
                        DiagnosticCode::LimitValueNodes,
                        "value nodes",
                    )
                    .map_err(|error| {
                        error
                            .at(location(&source.display_path, &source.text, span.start))
                            .with_include_stack(include_stack.to_vec())
                    })?;
                    self.record_references(references, source, *span);
                    (
                        *span,
                        PlanNodeKind::Value {
                            expression: expression.clone(),
                            evaluation_expression: self.record_decisions(expression, source, *span),
                        },
                    )
                }
                ParsedNode::Include { spec, policy, span } => {
                    self.include_edges = checked_increment(
                        self.include_edges,
                        self.limits.include_edges,
                        DiagnosticCode::LimitIncludeEdges,
                        "include edges",
                    )
                    .map_err(|error| {
                        error
                            .at(location(&source.display_path, &source.text, span.start))
                            .with_include_stack(include_stack.to_vec())
                    })?;
                    let (target_root, target_path) = self.resolve_include(source, spec, *span)?;
                    let frame_location = location(&source.display_path, &source.text, span.start);
                    let mut child_stack = include_stack.to_vec();
                    child_stack.push(IncludeFrame {
                        path: frame_location.path.clone(),
                        line: frame_location.line,
                        column: frame_location.column,
                    });
                    let child = self.build_source(
                        &target_root,
                        &target_path,
                        include_depth + 1,
                        Some(id),
                        &child_stack,
                        conditional_depth,
                    );
                    let (resolved_path, child, warning) = match child {
                        Ok(child) => (
                            Some(child.source.display_path.clone()),
                            Some(Box::new(child)),
                            None,
                        ),
                        Err(error) if error.code == DiagnosticCode::MissingEntry => match policy {
                            IncludePolicy::Optional => (None, None, None),
                            IncludePolicy::Standard => {
                                let warning =
                                    CatsnackError::new(DiagnosticCode::MissingEntry, error.message)
                                        .at(frame_location)
                                        .with_include_stack(include_stack.to_vec());
                                self.warnings.push(warning.clone());
                                (None, None, Some(warning))
                            }
                            IncludePolicy::Required => {
                                return Err(CatsnackError::new(
                                    DiagnosticCode::RequiredInclude,
                                    error.message,
                                )
                                .at(frame_location)
                                .with_include_stack(include_stack.to_vec()));
                            }
                        },
                        Err(error) => return Err(error),
                    };
                    (
                        *span,
                        PlanNodeKind::Include {
                            request: spec.clone(),
                            policy: *policy,
                            resolved_path,
                            child,
                            warning,
                        },
                    )
                }
                ParsedNode::Conditional {
                    arms,
                    else_arm,
                    span,
                } => {
                    // Parsing protects one source while this depth follows the
                    // expanded graph through includes in every planned arm.
                    let next_depth = conditional_depth + 1;
                    if next_depth > self.limits.conditional_depth {
                        return Err(CatsnackError::new(
                            DiagnosticCode::LimitConditionalDepth,
                            format!(
                                "conditional depth {next_depth} exceeds the limit of {}",
                                self.limits.conditional_depth
                            ),
                        )
                        .at(location(&source.display_path, &source.text, span.start))
                        .with_include_stack(include_stack.to_vec()));
                    }
                    let mut planned_arms = Vec::with_capacity(arms.len());
                    for arm in arms {
                        self.conditional_arms = checked_increment(
                            self.conditional_arms,
                            self.limits.conditional_arms,
                            DiagnosticCode::LimitConditionalArms,
                            "conditional arms",
                        )
                        .map_err(|error| {
                            error
                                .at(location(&source.display_path, &source.text, arm.span.start))
                                .with_include_stack(include_stack.to_vec())
                        })?;
                        self.record_references(&arm.references, source, arm.span);
                        planned_arms.push(PlannedConditionalArm {
                            expression: arm.expression.clone(),
                            evaluation_expression: self.record_decisions(
                                &arm.expression,
                                source,
                                arm.span,
                            ),
                            span: arm.span,
                            nodes: self.build_nodes(
                                source,
                                &arm.body,
                                include_depth,
                                Some(id),
                                include_stack,
                                next_depth,
                            )?,
                        });
                    }
                    let else_nodes = if let Some(else_arm) = else_arm {
                        self.conditional_arms = checked_increment(
                            self.conditional_arms,
                            self.limits.conditional_arms,
                            DiagnosticCode::LimitConditionalArms,
                            "conditional arms",
                        )
                        .map_err(|error| {
                            error
                                .at(location(
                                    &source.display_path,
                                    &source.text,
                                    else_arm.span.start,
                                ))
                                .with_include_stack(include_stack.to_vec())
                        })?;
                        Some(self.build_nodes(
                            source,
                            &else_arm.body,
                            include_depth,
                            Some(id),
                            include_stack,
                            next_depth,
                        )?)
                    } else {
                        None
                    };
                    (
                        *span,
                        PlanNodeKind::Conditional {
                            arms: planned_arms,
                            else_nodes,
                        },
                    )
                }
            };
            planned_nodes.push(PlanNode {
                id,
                parent_id,
                source: source.clone(),
                span,
                kind,
            });
        }
        Ok(planned_nodes)
    }

    fn record_references(&mut self, references: &[String], source: &Arc<Source>, span: SourceSpan) {
        for reference in references {
            self.reference_sites.push(ReferenceSite {
                name: reference.clone(),
                source: location(&source.display_path, &source.text, span.start),
                source_path: self
                    .roots
                    .get(&source.identity.root_id)
                    .map(|root| root.ambient_path.join(&source.identity.canonical_relative)),
            });
            if self.seen_references.insert(reference.clone()) {
                self.references.push(Reference {
                    name: reference.clone(),
                    source: location(&source.display_path, &source.text, span.start),
                });
            }
        }
    }

    fn record_decisions(&mut self, expression: &str, source: &Source, span: SourceSpan) -> String {
        let mut lowered = String::new();
        let mut offset = 0;
        // Parsing has already checked the narrow call grammar.
        for call in decision_calls(expression).expect("validated decision calls") {
            let index = *self
                .decision_indices
                .entry(call.question.clone())
                .or_insert_with(|| {
                    let index = self.decisions.len();
                    self.decisions.push(Decision {
                        id: format!("decision_{index}"),
                        question: call.question.clone(),
                        sources: Vec::new(),
                    });
                    index
                });
            let decision = &mut self.decisions[index];
            decision
                .sources
                .push(location(&source.display_path, &source.text, span.start));
            lowered.push_str(&expression[offset..call.start]);
            lowered.push_str(&format!("__catsnack_decisions['{}']", decision.id));
            offset = call.end;
        }
        lowered.push_str(&expression[offset..]);
        lowered
    }

    fn load_source(
        &mut self,
        root_id: &str,
        requested: &Path,
    ) -> Result<Arc<Source>, CatsnackError> {
        let root = self.roots.get(root_id).ok_or_else(|| {
            CatsnackError::new(
                DiagnosticCode::Root,
                format!("root '{root_id}' is not registered"),
            )
        })?;
        let canonical = root.dir.canonicalize(requested).map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                CatsnackError::new(
                    DiagnosticCode::MissingEntry,
                    format!("missing entry '{}'", requested.display()),
                )
            } else {
                CatsnackError::new(
                    DiagnosticCode::IncludePath,
                    format!("cannot resolve '{}': {error}", requested.display()),
                )
            }
        })?;
        let identity = SourceIdentity {
            root_id: root_id.to_owned(),
            canonical_relative: canonical.clone(),
        };
        if let Some(source) = self.cache.get(&identity) {
            return Ok(source.clone());
        }

        let display_path = root.display_path(&canonical);
        let ambient_path = root.ambient_path.join(&canonical);
        let mut file = root.dir.open(&canonical).map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                CatsnackError::new(
                    DiagnosticCode::MissingEntry,
                    format!("missing entry '{}'", requested.display()),
                )
            } else {
                CatsnackError::new(
                    DiagnosticCode::IncludeIo,
                    format!("cannot open '{display_path}': {error}"),
                )
            }
        })?;
        let read_limit = self.limits.source_bytes_per_file.saturating_add(1);
        let mut bytes = Vec::with_capacity(read_limit.min(64 * 1024));
        file.by_ref()
            .take(read_limit as u64)
            .read_to_end(&mut bytes)
            .map_err(|error| {
                CatsnackError::new(
                    DiagnosticCode::IncludeIo,
                    format!("cannot read '{display_path}': {error}"),
                )
            })?;
        if bytes.len() > self.limits.source_bytes_per_file {
            return Err(CatsnackError::new(
                DiagnosticCode::LimitSourceFile,
                format!(
                    "source is larger than the {} byte per-file limit",
                    self.limits.source_bytes_per_file
                ),
            ));
        }
        self.unique_source_bytes = self
            .unique_source_bytes
            .checked_add(bytes.len())
            .ok_or_else(|| {
                CatsnackError::new(
                    DiagnosticCode::LimitSourceTotal,
                    "total source byte counter overflowed",
                )
            })?;
        if self.unique_source_bytes > self.limits.total_unique_source_bytes {
            return Err(CatsnackError::new(
                DiagnosticCode::LimitSourceTotal,
                format!(
                    "unique source bytes exceed the {} byte limit",
                    self.limits.total_unique_source_bytes
                ),
            ));
        }

        let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
        let text = std::str::from_utf8(bytes).map_err(|error| {
            let valid = &bytes[..error.valid_up_to()];
            let valid_text = std::str::from_utf8(valid).unwrap_or_default();
            CatsnackError::new(
                DiagnosticCode::Utf8,
                format!("source is not valid UTF-8: {error}"),
            )
            .at(location(&display_path, valid_text, valid_text.len()))
        })?;
        let parsed = parse_source(
            text,
            &display_path,
            self.profile,
            self.limits.expression_bytes,
            self.limits.conditional_arms,
            self.limits.conditional_depth,
        )?;
        let source = Arc::new(Source {
            identity: identity.clone(),
            authority_root_id: root_id.to_owned(),
            display_path,
            text: Arc::from(text),
            parsed: Arc::new(parsed),
        });
        self.source_paths.push(ambient_path);
        self.cache.insert(identity, source.clone());
        Ok(source)
    }

    fn resolve_include(
        &self,
        source: &Source,
        spec: &str,
        span: SourceSpan,
    ) -> Result<(String, PathBuf), CatsnackError> {
        if let Some((root_name, remaining)) = parse_named_root(spec) {
            if remaining.is_empty() {
                return Err(CatsnackError::new(
                    DiagnosticCode::IncludePath,
                    format!("named root '{root_name}' requires a relative file path"),
                )
                .at(location(&source.display_path, &source.text, span.start)));
            }
            if !self.roots.contains_key(root_name) {
                return Err(CatsnackError::new(
                    DiagnosticCode::Root,
                    format!("named root '{root_name}' is not registered"),
                )
                .at(location(&source.display_path, &source.text, span.start)));
            }
            return Ok((root_name.to_owned(), PathBuf::from(remaining)));
        }

        let mut relative = source
            .identity
            .canonical_relative
            .parent()
            .unwrap_or_else(|| Path::new(""))
            .to_path_buf();
        relative.push(spec);
        Ok((source.authority_root_id.clone(), relative))
    }

    fn allocate_node_id(&mut self) -> Result<u64, CatsnackError> {
        let id = self.next_node_id;
        self.next_node_id = self.next_node_id.checked_add(1).ok_or_else(|| {
            CatsnackError::new(
                DiagnosticCode::LimitValueNodes,
                "node ID counter overflowed",
            )
        })?;
        Ok(id)
    }
}

fn parse_named_root(spec: &str) -> Option<(&str, &str)> {
    let rest = spec.strip_prefix('%')?;
    let closing = rest.find('%')?;
    let name = &rest[..closing];
    let path = rest[closing + 1..].strip_prefix('/')?;
    if valid_root_name(name) {
        Some((name, path))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn named_root_validation_is_ascii_and_explicit() {
        assert!(valid_root_name("SKILLDIR"));
        assert!(valid_root_name("ROOT_2"));
        assert!(!valid_root_name("skilldir"));
        assert!(!valid_root_name("2ROOT"));
        assert!(!valid_root_name("ROOT-DIR"));
    }

    #[test]
    fn planner_freezes_recursive_source_graph() {
        let temp = tempfile::tempdir().expect("temporary root");
        fs::write(temp.path().join("entry.md"), "A🐈<child.md>Z").expect("entry");
        fs::write(temp.path().join("child.md"), "🐈{name}").expect("child");
        let root = FileRoot::entry(temp.path()).expect("entry root");
        let plan = Planner::new(root, [], SyntaxProfile::Unicode, Limits::default())
            .expect("planner")
            .plan("entry.md")
            .expect("plan");
        fs::write(temp.path().join("child.md"), "changed").expect("mutate fixture");

        assert_eq!(plan.required_references()[0].name, "name");
        assert_eq!(plan.source_paths().len(), 2);
        assert!(matches!(
            &plan.root.nodes[1].kind,
            PlanNodeKind::Include { child, .. }
                if matches!(child.as_deref(), Some(child)
                    if matches!(&child.nodes[0].kind, PlanNodeKind::Value { expression, .. } if expression == "name"))
        ));
    }

    #[test]
    fn planner_records_missing_includes_as_empty_nodes() {
        let temp = tempfile::tempdir().expect("temporary root");
        fs::write(temp.path().join("entry.md"), "A🐈<missing.md>Z").expect("entry");
        let root = FileRoot::entry(temp.path()).expect("entry root");
        let plan = Planner::new(root, [], SyntaxProfile::Unicode, Limits::default())
            .expect("planner")
            .plan("entry.md")
            .expect("plan");

        assert_eq!(plan.warnings().len(), 1);
        assert_eq!(plan.warnings()[0].code, DiagnosticCode::MissingEntry);
        assert_eq!(
            plan.warnings()[0].source.as_ref().expect("source").column,
            2
        );
        assert!(matches!(
            &plan.root.nodes[1].kind,
            PlanNodeKind::Include {
                resolved_path: None,
                child: None,
                ..
            }
        ));
    }
}
