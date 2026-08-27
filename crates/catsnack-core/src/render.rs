use crate::plan::{PlanNodeKind, PlannedSource};
use crate::syntax::{expression_environment, location};
use crate::{CatsnackError, DiagnosticCode, Plan, SourceSpan};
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
    pub text: String,
}

/// Flattened text plus the ordered provenance stream that produced it.
#[derive(Clone, Debug)]
pub struct Rendered {
    pub text: String,
    pub events: Vec<RenderEvent>,
}

/// Render a frozen plan from one JSON object.
pub fn render(plan: &Plan, context: &serde_json::Value) -> Result<Rendered, CatsnackError> {
    if !context.is_object() {
        return Err(CatsnackError::new(
            DiagnosticCode::LimitContext,
            "render context must be a JSON object",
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

    let environment = expression_environment(
        plan.limits.expression_fuel,
        plan.limits.expression_recursion,
    );
    let mut state = RenderState {
        environment,
        context,
        output: String::new(),
        events: Vec::new(),
        output_limit: plan.limits.expanded_output_bytes,
    };
    state.render_source(&plan.root)?;
    Ok(Rendered {
        text: state.output,
        events: state.events,
    })
}

struct RenderState<'environment, 'context> {
    environment: minijinja::Environment<'environment>,
    context: &'context serde_json::Value,
    output: String,
    events: Vec<RenderEvent>,
    output_limit: usize,
}

impl RenderState<'_, '_> {
    fn render_source(&mut self, source: &PlannedSource) -> Result<(), CatsnackError> {
        for node in &source.nodes {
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
                        text,
                    ));
                }
                PlanNodeKind::Value { expression } => {
                    let compiled =
                        self.environment
                            .compile_expression(expression)
                            .map_err(|error| {
                                CatsnackError::new(DiagnosticCode::Expression, error.to_string())
                                    .at(location(
                                        &node.source.display_path,
                                        &node.source.text,
                                        node.span.start,
                                    ))
                            })?;
                    let value = compiled.eval(self.context).map_err(|error| {
                        let code = if error.kind() == ErrorKind::UndefinedError {
                            DiagnosticCode::Undefined
                        } else {
                            DiagnosticCode::Expression
                        };
                        CatsnackError::new(code, error.to_string()).at(location(
                            &node.source.display_path,
                            &node.source.text,
                            node.span.start,
                        ))
                    })?;
                    let text = scalar_text(value).map_err(|error| {
                        error.at(location(
                            &node.source.display_path,
                            &node.source.text,
                            node.span.start,
                        ))
                    })?;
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
                        &text,
                    ));
                }
                PlanNodeKind::Include {
                    request,
                    resolved_path,
                    child,
                } => {
                    self.events.push(event(
                        node.id,
                        node.parent_id,
                        RenderEventKind::Include,
                        &node.source.display_path,
                        node.span,
                        Some(request),
                        Some(resolved_path),
                        "",
                    ));
                    self.render_source(child)?;
                }
            }
        }
        Ok(())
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
