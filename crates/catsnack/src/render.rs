use crate::plan::{PlanNodeKind, PlannedSource};
use crate::syntax::{expression_environment, location};
use crate::{CatsnackError, DiagnosticCode, IncludePolicy, Plan, SourceSpan};
use minijinja::ErrorKind;
use minijinja::value::{Value, ValueKind};
use serde::Serialize;

/// The semantic boundary represented by a render event.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RenderEventKind {
    Literal,
    EscapedLiteral,
    Value,
    Include,
    Conditional,
}

/// The arm selected by one rendered conditional section.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ConditionalSelection {
    If,
    Elif { index: usize },
    Else,
    None,
}

/// An ordered render event with enough provenance for future output sinks.
#[derive(Clone, Debug, Serialize)]
pub struct RenderEvent {
    pub node_id: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<u64>,
    pub kind: RenderEventKind,
    pub source: String,
    pub span_start: usize,
    pub span_end: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resolved_source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub include_policy: Option<IncludePolicy>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conditional_selection: Option<ConditionalSelection>,
    pub text: String,
}

/// Flattened text, ordered provenance, and selected-path render warnings.
#[derive(Clone, Debug)]
pub struct Rendered {
    pub text: String,
    pub events: Vec<RenderEvent>,
    pub warnings: Vec<CatsnackError>,
}

/// Render a frozen plan from one JSON object.
pub fn render(plan: &Plan, context: &serde_json::Value) -> Result<Rendered, CatsnackError> {
    render_with_decisions(plan, context, &std::collections::BTreeMap::new())
}

/// Render with typed, precomputed answers keyed by the plan's decision IDs.
pub fn render_with_decisions(
    plan: &Plan,
    context: &serde_json::Value,
    decisions: &std::collections::BTreeMap<String, bool>,
) -> Result<Rendered, CatsnackError> {
    let context_object = context.as_object().ok_or_else(|| {
        CatsnackError::new(
            DiagnosticCode::LimitContext,
            "render context must be a JSON object",
        )
    })?;
    if let Some(key) = ["os", "__catsnack_decisions"]
        .into_iter()
        .find(|key| context_object.contains_key(*key))
    {
        return Err(CatsnackError::new(
            DiagnosticCode::Context,
            format!("render context key '{key}' is reserved by catsnack"),
        ));
    }

    for decision in plan.decisions() {
        if !decisions.contains_key(&decision.id) {
            return Err(CatsnackError::new(
                DiagnosticCode::Decision,
                format!("missing Boolean answer for {}", decision.id),
            )
            .at(decision.sources[0].clone()));
        }
    }
    if decisions.len() != plan.decisions().len() {
        return Err(CatsnackError::new(
            DiagnosticCode::Decision,
            "unknown decision answer ID",
        ));
    }
    let context_bytes = serde_json::to_vec(context).map_err(|error| {
        CatsnackError::new(
            DiagnosticCode::LimitContext,
            format!("cannot freeze render context: {error}"),
        )
    })?;
    if context_bytes.len() > plan.limits.context_json_bytes {
        return Err(CatsnackError::new(
            DiagnosticCode::LimitContext,
            format!(
                "context is {} bytes; limit is {} bytes",
                context_bytes.len(),
                plan.limits.context_json_bytes
            ),
        ));
    }

    let mut environment = expression_environment(
        plan.limits.expression_fuel,
        plan.limits.expression_recursion,
    );
    environment.add_global(
        "os",
        minijinja::Value::from_serialize(plan.target_os.defines()),
    );
    environment.add_global(
        "__catsnack_decisions",
        minijinja::Value::from_serialize(decisions),
    );
    let mut state = RenderState {
        environment,
        context,
        output: String::new(),
        events: Vec::new(),
        warnings: Vec::new(),
        output_limit: plan.limits.expanded_output_bytes,
    };
    state.render_source(&plan.root)?;
    Ok(Rendered {
        text: state.output,
        events: state.events,
        warnings: state.warnings,
    })
}

struct RenderState<'environment, 'context> {
    environment: minijinja::Environment<'environment>,
    context: &'context serde_json::Value,
    output: String,
    events: Vec<RenderEvent>,
    warnings: Vec<CatsnackError>,
    output_limit: usize,
}

impl RenderState<'_, '_> {
    fn render_source(&mut self, source: &PlannedSource) -> Result<(), CatsnackError> {
        self.render_nodes(&source.nodes)
    }

    fn render_nodes(&mut self, nodes: &[crate::plan::PlanNode]) -> Result<(), CatsnackError> {
        for node in nodes {
            match &node.kind {
                PlanNodeKind::Literal(text) => {
                    self.push_text(
                        text,
                        node.span,
                        &node.source.display_path,
                        &node.source.text,
                    )?;
                    self.events.push(event(
                        node.id,
                        node.parent_id,
                        RenderEventKind::Literal,
                        &node.source.display_path,
                        node.span,
                        None,
                        None,
                        None,
                        None,
                        text,
                    ));
                }
                PlanNodeKind::Escaped(text) => {
                    self.push_text(
                        text,
                        node.span,
                        &node.source.display_path,
                        &node.source.text,
                    )?;
                    self.events.push(event(
                        node.id,
                        node.parent_id,
                        RenderEventKind::EscapedLiteral,
                        &node.source.display_path,
                        node.span,
                        None,
                        None,
                        None,
                        None,
                        text,
                    ));
                }
                PlanNodeKind::Value {
                    expression,
                    evaluation_expression,
                } => {
                    let compiled =
                        self.environment
                            .compile_expression(evaluation_expression)
                            .map_err(|error| {
                                CatsnackError::new(DiagnosticCode::Expression, error.to_string())
                                    .at(location(
                                        &node.source.display_path,
                                        &node.source.text,
                                        node.span.start,
                                    ))
                            })?;
                    let source_location = || {
                        location(
                            &node.source.display_path,
                            &node.source.text,
                            node.span.start,
                        )
                    };
                    let value = match compiled.eval(self.context) {
                        Ok(value) => Some(value),
                        Err(error) if error.kind() == ErrorKind::UndefinedError => {
                            self.warnings.push(missing_value_warning(source_location()));
                            None
                        }
                        Err(error) => {
                            return Err(CatsnackError::new(
                                DiagnosticCode::Expression,
                                error.to_string(),
                            )
                            .at(source_location()));
                        }
                    };
                    let text = match value.map(scalar_text).transpose() {
                        Ok(Some(text)) => text,
                        Ok(None) => String::new(),
                        Err(error) if error.code == DiagnosticCode::Undefined => {
                            self.warnings.push(missing_value_warning(source_location()));
                            String::new()
                        }
                        Err(error) => return Err(error.at(source_location())),
                    };
                    self.push_text(
                        &text,
                        node.span,
                        &node.source.display_path,
                        &node.source.text,
                    )?;
                    self.events.push(event(
                        node.id,
                        node.parent_id,
                        RenderEventKind::Value,
                        &node.source.display_path,
                        node.span,
                        Some(expression),
                        None,
                        None,
                        None,
                        &text,
                    ));
                }
                PlanNodeKind::Include {
                    request,
                    policy,
                    resolved_path,
                    child,
                    warning,
                } => {
                    self.events.push(event(
                        node.id,
                        node.parent_id,
                        RenderEventKind::Include,
                        &node.source.display_path,
                        node.span,
                        Some(request),
                        resolved_path.as_deref(),
                        Some(*policy),
                        None,
                        "",
                    ));
                    if let Some(warning) = warning {
                        self.warnings.push(warning.clone());
                    }
                    if let Some(child) = child {
                        self.render_source(child)?;
                    }
                }
                PlanNodeKind::Conditional { arms, else_nodes } => {
                    let mut selected_nodes = None;
                    let mut selected_expression = None;
                    let mut selection = ConditionalSelection::None;

                    for (index, arm) in arms.iter().enumerate() {
                        if self.evaluate_condition(
                            &arm.evaluation_expression,
                            arm.span,
                            &node.source.display_path,
                            &node.source.text,
                        )? {
                            selected_nodes = Some(arm.nodes.as_slice());
                            selected_expression = Some(arm.expression.as_str());
                            selection = if index == 0 {
                                ConditionalSelection::If
                            } else {
                                ConditionalSelection::Elif { index: index - 1 }
                            };
                            break;
                        }
                    }
                    if selected_nodes.is_none() {
                        if let Some(nodes) = else_nodes {
                            selected_nodes = Some(nodes.as_slice());
                            selection = ConditionalSelection::Else;
                        }
                    }

                    self.events.push(event(
                        node.id,
                        node.parent_id,
                        RenderEventKind::Conditional,
                        &node.source.display_path,
                        node.span,
                        selected_expression,
                        None,
                        None,
                        Some(selection),
                        "",
                    ));
                    if let Some(nodes) = selected_nodes {
                        self.render_nodes(nodes)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn evaluate_condition(
        &mut self,
        expression: &str,
        span: SourceSpan,
        source_path: &str,
        source_text: &str,
    ) -> Result<bool, CatsnackError> {
        let source_location = || location(source_path, source_text, span.start);
        let compiled = self
            .environment
            .compile_expression(expression)
            .map_err(|error| {
                CatsnackError::new(DiagnosticCode::Expression, error.to_string())
                    .at(source_location())
            })?;
        match compiled.eval(self.context) {
            Ok(value) if value.kind() == ValueKind::Undefined => {
                self.warnings
                    .push(missing_condition_warning(source_location()));
                Ok(false)
            }
            Ok(value) => Ok(value.is_true()),
            Err(error) if error.kind() == ErrorKind::UndefinedError => {
                self.warnings
                    .push(missing_condition_warning(source_location()));
                Ok(false)
            }
            Err(error) => Err(
                CatsnackError::new(DiagnosticCode::Expression, error.to_string())
                    .at(source_location()),
            ),
        }
    }

    fn push_text(
        &mut self,
        text: &str,
        span: SourceSpan,
        source_path: &str,
        source_text: &str,
    ) -> Result<(), CatsnackError> {
        let next_len = self.output.len().checked_add(text.len()).ok_or_else(|| {
            CatsnackError::new(
                DiagnosticCode::LimitOutput,
                "expanded output byte counter overflowed",
            )
        })?;
        if next_len > self.output_limit {
            return Err(CatsnackError::new(
                DiagnosticCode::LimitOutput,
                format!(
                    "expanded output exceeds the {} byte limit",
                    self.output_limit
                ),
            )
            .at(location(source_path, source_text, span.start)));
        }
        self.output.push_str(text);
        Ok(())
    }
}

fn missing_value_warning(source: crate::SourceLocation) -> CatsnackError {
    CatsnackError::new(
        DiagnosticCode::MissingEntry,
        "expression evaluated to an undefined value",
    )
    .at(source)
}

fn missing_condition_warning(source: crate::SourceLocation) -> CatsnackError {
    CatsnackError::new(
        DiagnosticCode::MissingEntry,
        "condition evaluated to an undefined value",
    )
    .at(source)
}

fn scalar_text(value: Value) -> Result<String, CatsnackError> {
    match value.kind() {
        ValueKind::Undefined => Err(CatsnackError::new(
            DiagnosticCode::Undefined,
            "expression evaluated to an undefined value",
        )),
        ValueKind::None => Ok("null".to_owned()),
        ValueKind::String => Ok(value.as_str().unwrap_or_default().to_owned()),
        ValueKind::Bool | ValueKind::Number => {
            let json = serde_json::to_value(&value).map_err(|error| {
                CatsnackError::new(
                    DiagnosticCode::ValueType,
                    format!("cannot format scalar value: {error}"),
                )
            })?;
            match json {
                serde_json::Value::Bool(boolean) => Ok(boolean.to_string()),
                serde_json::Value::Number(number) => Ok(number.to_string()),
                _ => Err(CatsnackError::new(
                    DiagnosticCode::ValueType,
                    "expression result did not serialize as a scalar",
                )),
            }
        }
        kind => Err(CatsnackError::new(
            DiagnosticCode::ValueType,
            format!("expression result has unsupported type '{kind}'"),
        )),
    }
}

#[allow(clippy::too_many_arguments)]
fn event(
    node_id: u64,
    parent_id: Option<u64>,
    kind: RenderEventKind,
    source: &str,
    span: SourceSpan,
    request: Option<&str>,
    resolved_source: Option<&str>,
    include_policy: Option<IncludePolicy>,
    conditional_selection: Option<ConditionalSelection>,
    text: &str,
) -> RenderEvent {
    RenderEvent {
        node_id,
        parent_id,
        kind,
        source: source.to_owned(),
        span_start: span.start,
        span_end: span.end,
        request: request.map(str::to_owned),
        resolved_source: resolved_source.map(str::to_owned),
        include_policy,
        conditional_selection,
        text: text.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FileRoot, Limits, Planner, SyntaxProfile};
    use serde_json::json;
    use std::fs;

    fn render_fixture(source: &str, context: serde_json::Value) -> Rendered {
        let temp = tempfile::tempdir().expect("temporary root");
        fs::write(temp.path().join("entry.md"), source).expect("fixture");
        let root = FileRoot::entry(temp.path()).expect("root");
        let plan = Planner::new(root, [], SyntaxProfile::Unicode, Limits::default())
            .expect("planner")
            .plan("entry.md")
            .expect("plan");
        render(&plan, &context).expect("render")
    }

    #[test]
    fn scalar_values_have_owned_stable_formatting() {
        let rendered = render_fixture(
            "🐈{null_value}|🐈{bool_value}|🐈{integer}|🐈{float}",
            json!({
                "null_value": null,
                "bool_value": false,
                "integer": 42,
                "float": 1.0
            }),
        );
        assert_eq!(rendered.text, "null|false|42|1.0");
    }

    #[test]
    fn inserted_cat_syntax_is_opaque() {
        let rendered = render_fixture("🐈{value}", json!({"value": "🐈{other}"}));
        assert_eq!(rendered.text, "🐈{other}");
        assert_eq!(rendered.events.len(), 1);
    }

    #[test]
    fn undefined_values_emit_empty_text_and_a_warning() {
        let rendered = render_fixture("before🐈{missing}after", json!({}));

        assert_eq!(rendered.text, "beforeafter");
        assert_eq!(rendered.warnings.len(), 1);
        assert_eq!(rendered.warnings[0].code, DiagnosticCode::MissingEntry);
        assert_eq!(rendered.events[1].text, "");
    }

    #[test]
    fn collections_are_rejected_at_the_value_boundary() {
        let temp = tempfile::tempdir().expect("temporary root");
        fs::write(temp.path().join("entry.md"), "🐈{items}").expect("fixture");
        let plan = Planner::new(
            FileRoot::entry(temp.path()).expect("root"),
            [],
            SyntaxProfile::Unicode,
            Limits::default(),
        )
        .expect("planner")
        .plan("entry.md")
        .expect("plan");
        let error = render(&plan, &json!({"items": [1, 2]})).expect_err("collection");
        assert_eq!(error.code, DiagnosticCode::ValueType);
    }
}
