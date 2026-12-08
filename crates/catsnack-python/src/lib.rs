use catsnack::{
    CatsnackError, FileRoot, Limits, Plan, Planner, SyntaxProfile, TargetOs, render_with_decisions,
};
use pyo3::create_exception;
use pyo3::exceptions::PyException;
use pyo3::prelude::*;
use serde_json::{Map, Value, json};

create_exception!(_native, CatsnackNativeError, PyException);

#[pyclass(frozen, name = "Plan")]
struct PyPlan {
    plan: Plan,
}

#[pymethods]
impl PyPlan {
    #[getter]
    fn decisions_json(&self) -> String {
        serde_json::to_string(self.plan.decisions()).expect("serializable decision metadata")
    }

    #[getter]
    fn reference_sites_json(&self) -> String {
        serde_json::to_string(self.plan.reference_sites()).expect("serializable reference metadata")
    }

    #[getter]
    fn context_json_bytes(&self) -> usize {
        self.plan.limits().context_json_bytes
    }
    #[getter]
    fn required_references(&self) -> Vec<String> {
        self.plan
            .required_references()
            .iter()
            .map(|reference| reference.name.clone())
            .collect()
    }

    #[getter]
    fn source_paths(&self) -> Vec<String> {
        self.plan
            .source_paths()
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect()
    }

    #[pyo3(signature = (context_json, decisions_json=None))]
    fn render_json(&self, context_json: &str, decisions_json: Option<&str>) -> PyResult<String> {
        let context: Value = serde_json::from_str(context_json).map_err(|_| {
            CatsnackNativeError::new_err((
                "E_CONTEXT",
                "render context must be valid JSON",
                r#"{"code":"E_CONTEXT","message":"render context must be valid JSON"}"#,
            ))
        })?;
        let decisions = serde_json::from_str(decisions_json.unwrap_or("{}")).map_err(|_| {
            native_error(CatsnackError::new(
                catsnack::DiagnosticCode::Decision,
                "decisions must map IDs to Boolean answers",
            ))
        })?;
        let rendered =
            render_with_decisions(&self.plan, &context, &decisions).map_err(native_error)?;
        serde_json::to_string(&json!({
            "text": rendered.text,
            "events": rendered.events,
        }))
        .map_err(|_| {
            CatsnackNativeError::new_err((
                "E_CONTEXT",
                "could not serialize the render result",
                r#"{"code":"E_CONTEXT","message":"could not serialize the render result"}"#,
            ))
        })
    }
}

#[pyfunction]
#[pyo3(signature = (entry_root, entry_relative, named_roots, profile, limits_json=None, target_os=None))]
fn plan_file(
    entry_root: &str,
    entry_relative: &str,
    named_roots: Vec<(String, String)>,
    profile: &str,
    limits_json: Option<&str>,
    target_os: Option<&str>,
) -> PyResult<PyPlan> {
    let limits = parse_limits(limits_json)?;
    let entry_root = FileRoot::entry(entry_root).map_err(native_error)?;
    let named_roots = open_named_roots(named_roots)?;
    let profile = parse_profile(profile)?;
    let target_os = parse_target_os(target_os)?;
    let plan = Planner::new(entry_root, named_roots, profile, limits)
        .map_err(native_error)?
        .with_target_os(target_os)
        .plan(entry_relative)
        .map_err(native_error)?;
    Ok(PyPlan { plan })
}

#[pyfunction]
#[pyo3(signature = (source, entry_root, named_roots, profile, limits_json=None, target_os=None))]
fn plan_text(
    source: &str,
    entry_root: Option<&str>,
    named_roots: Vec<(String, String)>,
    profile: &str,
    limits_json: Option<&str>,
    target_os: Option<&str>,
) -> PyResult<PyPlan> {
    let limits = parse_limits(limits_json)?;
    let entry_root = entry_root
        .map(FileRoot::entry)
        .transpose()
        .map_err(native_error)?;
    let named_roots = open_named_roots(named_roots)?;
    let profile = parse_profile(profile)?;
    let target_os = parse_target_os(target_os)?;
    let plan = Planner::for_stdin(entry_root, named_roots, profile, limits)
        .map_err(native_error)?
        .with_target_os(target_os)
        .plan_bytes(source.as_bytes())
        .map_err(native_error)?;
    Ok(PyPlan { plan })
}

fn parse_target_os(target_os: Option<&str>) -> PyResult<TargetOs> {
    match target_os {
        None => Ok(TargetOs::current()),
        Some("windows") => Ok(TargetOs::Windows),
        Some("linux") => Ok(TargetOs::Linux),
        Some("macos") => Ok(TargetOs::Macos),
        Some(_) => Err(CatsnackNativeError::new_err((
            "E_CONTEXT",
            "target_os must be 'windows', 'linux', or 'macos'",
            r#"{"code":"E_CONTEXT","message":"target_os must be 'windows', 'linux', or 'macos'"}"#,
        ))),
    }
}

fn open_named_roots(roots: Vec<(String, String)>) -> PyResult<Vec<FileRoot>> {
    roots
        .into_iter()
        .map(|(name, path)| FileRoot::named(&name, path).map_err(native_error))
        .collect()
}

fn parse_profile(profile: &str) -> PyResult<SyntaxProfile> {
    match profile {
        "unicode" => Ok(SyntaxProfile::Unicode),
        "ascii" => Ok(SyntaxProfile::Ascii),
        _ => Err(CatsnackNativeError::new_err((
            "E_CONTEXT",
            "profile must be 'unicode' or 'ascii'",
            r#"{"code":"E_CONTEXT","message":"profile must be 'unicode' or 'ascii'"}"#,
        ))),
    }
}

fn parse_limits(limits_json: Option<&str>) -> PyResult<Limits> {
    let mut limits = Limits::default();
    let Some(encoded) = limits_json else {
        return Ok(limits);
    };
    let values: Map<String, Value> = serde_json::from_str(encoded).map_err(|_| {
        CatsnackNativeError::new_err((
            "E_CONTEXT",
            "limits must be a JSON object",
            r#"{"code":"E_CONTEXT","message":"limits must be a JSON object"}"#,
        ))
    })?;
    for (name, value) in values {
        let integer = value.as_u64().ok_or_else(|| {
            CatsnackNativeError::new_err((
                "E_CONTEXT",
                format!("limit '{name}' must be a positive integer"),
                format!(
                    r#"{{"code":"E_CONTEXT","message":"limit '{}' must be a positive integer"}}"#,
                    json_escape(&name)
                ),
            ))
        })?;
        match name.as_str() {
            "source_bytes_per_file" => limits.source_bytes_per_file = to_usize(&name, integer)?,
            "total_unique_source_bytes" => {
                limits.total_unique_source_bytes = to_usize(&name, integer)?
            }
            "include_depth" => limits.include_depth = to_usize(&name, integer)?,
            "include_edges" => limits.include_edges = to_usize(&name, integer)?,
            "named_roots" => limits.named_roots = to_usize(&name, integer)?,
            "value_nodes" => limits.value_nodes = to_usize(&name, integer)?,
            "conditional_arms" => limits.conditional_arms = to_usize(&name, integer)?,
            "conditional_depth" => limits.conditional_depth = to_usize(&name, integer)?,
            "expression_bytes" => limits.expression_bytes = to_usize(&name, integer)?,
            "expression_fuel" => limits.expression_fuel = integer,
            "expression_recursion" => limits.expression_recursion = to_usize(&name, integer)?,
            "context_json_bytes" => limits.context_json_bytes = to_usize(&name, integer)?,
            "expanded_output_bytes" => limits.expanded_output_bytes = to_usize(&name, integer)?,
            _ => {
                return Err(CatsnackNativeError::new_err((
                    "E_CONTEXT",
                    format!("unknown limit '{name}'"),
                    format!(
                        r#"{{"code":"E_CONTEXT","message":"unknown limit '{}'"}}"#,
                        json_escape(&name)
                    ),
                )));
            }
        }
    }
    limits.validate().map_err(native_error)?;
    Ok(limits)
}

fn to_usize(name: &str, value: u64) -> PyResult<usize> {
    usize::try_from(value).map_err(|_| {
        CatsnackNativeError::new_err((
            "E_CONTEXT",
            format!("limit '{name}' is too large"),
            format!(
                r#"{{"code":"E_CONTEXT","message":"limit '{}' is too large"}}"#,
                json_escape(name)
            ),
        ))
    })
}

fn json_escape(value: &str) -> String {
    serde_json::to_string(value)
        .unwrap_or_else(|_| "\"invalid\"".to_owned())
        .trim_matches('"')
        .to_owned()
}

fn native_error(error: CatsnackError) -> PyErr {
    let diagnostic = serde_json::to_string(&error).unwrap_or_else(|_| {
        r#"{"code":"E_CONTEXT","message":"could not serialize diagnostic"}"#.to_owned()
    });
    CatsnackNativeError::new_err((error.code.as_str(), error.message, diagnostic))
}

#[pymodule]
fn _native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add(
        "CatsnackNativeError",
        module.py().get_type::<CatsnackNativeError>(),
    )?;
    module.add_class::<PyPlan>()?;
    module.add_function(wrap_pyfunction!(plan_file, module)?)?;
    module.add_function(wrap_pyfunction!(plan_text, module)?)?;
    Ok(())
}
