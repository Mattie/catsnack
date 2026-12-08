mod telemetry;

use catsnack::{
    CatsnackError, DiagnosticCode, FileRoot, Limits, Planner, SyntaxProfile, TargetOs, render,
};
use clap::error::ErrorKind;
use clap::{Args, CommandFactory, FromArgMatches, Parser, Subcommand, ValueEnum};
use serde_json::{Map, Value};
use std::collections::HashSet;
use std::ffi::OsString;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "catsnack",
    version,
    about = "Assemble cat-prefixed values, conditional sections, and capability-rooted includes"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,

    #[command(flatten)]
    render: RenderArgs,
}

#[derive(Subcommand)]
enum Command {
    /// Validate planning and rendering without committing output.
    Check(Box<CheckArgs>),
    /// Copy one file or stdin to stdout without interpreting its bytes.
    Cat(CatArgs),
}

#[derive(Args)]
struct CatArgs {
    /// Input file, or '-' for stdin.
    input: PathBuf,
}

#[derive(Args)]
struct RenderArgs {
    /// Entry files in reading order. A non-final body missing its final LF gets one. Use '-' alone for stdin.
    #[arg(value_name = "INPUT")]
    inputs: Vec<PathBuf>,

    #[command(flatten)]
    common: CommonArgs,

    /// Print a path header before each rendered input on stdout.
    #[arg(long, conflicts_with = "output")]
    label: bool,

    /// Atomically replace this output after a successful render.
    #[arg(short = 'o', long)]
    output: Option<PathBuf>,
}

#[derive(Args)]
struct CheckArgs {
    /// Entry source file, or '-' for stdin.
    input: PathBuf,

    #[command(flatten)]
    common: CommonArgs,
}

#[derive(Args)]
struct CommonArgs {
    /// Add a top-level string value. Later definitions win.
    #[arg(short = 'D', value_name = "KEY=VALUE", action = clap::ArgAction::Append)]
    define: Vec<String>,

    /// Load one JSON object as typed context.
    #[arg(long, value_name = "CONTEXT.json")]
    data: Option<PathBuf>,

    /// Select the only active marker profile for this invocation.
    #[arg(long, value_enum, default_value_t = SyntaxArg::Unicode)]
    syntax: SyntaxArg,

    /// Render instructions for this operating system instead of the compiled host.
    #[arg(long, value_enum)]
    target_os: Option<TargetOsArg>,

    /// Widen the entry capability root.
    #[arg(long, value_name = "PATH")]
    root_dir: Option<PathBuf>,

    /// Register an explicit named root as NAME=PATH.
    #[arg(long, value_name = "NAME=PATH", action = clap::ArgAction::Append)]
    root: Vec<String>,

    /// Copy one process environment value into env.NAME when present.
    #[arg(long, value_name = "NAME", action = clap::ArgAction::Append)]
    allow_env: Vec<String>,

    /// Choose human stderr or one JSON object per diagnostic.
    #[arg(long, value_enum, default_value_t = DiagnosticFormat::Human)]
    diagnostic_format: DiagnosticFormat,

    /// Warn when a missing include or undefined value is omitted.
    #[arg(short = 'w', long)]
    warn_missing: bool,

    #[command(flatten)]
    limits: LimitArgs,
}

#[derive(Args, Default)]
struct LimitArgs {
    #[arg(long)]
    max_source_bytes: Option<usize>,
    #[arg(long)]
    max_total_source_bytes: Option<usize>,
    #[arg(long)]
    max_include_depth: Option<usize>,
    #[arg(long)]
    max_include_edges: Option<usize>,
    #[arg(long)]
    max_value_nodes: Option<usize>,
    #[arg(long)]
    max_conditional_arms: Option<usize>,
    #[arg(long)]
    max_conditional_depth: Option<usize>,
    #[arg(long)]
    max_expression_bytes: Option<usize>,
    #[arg(long)]
    max_expression_fuel: Option<u64>,
    #[arg(long)]
    max_context_bytes: Option<usize>,
    #[arg(long)]
    max_output_bytes: Option<usize>,
}

#[derive(Clone, Copy, Debug, Default, ValueEnum)]
enum SyntaxArg {
    #[default]
    Unicode,
    Ascii,
}

impl From<SyntaxArg> for SyntaxProfile {
    fn from(value: SyntaxArg) -> Self {
        match value {
            SyntaxArg::Unicode => Self::Unicode,
            SyntaxArg::Ascii => Self::Ascii,
        }
    }
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum TargetOsArg {
    Windows,
    Linux,
    Macos,
}

impl From<TargetOsArg> for TargetOs {
    fn from(value: TargetOsArg) -> Self {
        match value {
            TargetOsArg::Windows => Self::Windows,
            TargetOsArg::Linux => Self::Linux,
            TargetOsArg::Macos => Self::Macos,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, ValueEnum)]
enum DiagnosticFormat {
    #[default]
    Human,
    Json,
}

fn main() -> ExitCode {
    let arguments: Vec<OsString> = std::env::args_os().collect();
    let telemetry = telemetry::Session::start(&arguments);
    let exit_code = run(arguments);
    telemetry.finish(i32::from(exit_code));
    ExitCode::from(exit_code)
}

fn run(arguments: Vec<OsString>) -> u8 {
    let parsed = Cli::command()
        .try_get_matches_from(arguments)
        .and_then(|matches| {
            // Root render flags must not be silently ignored by the raw-copy path.
            if matches.subcommand_name() == Some("cat")
                && matches.ids().any(|id| {
                    matches.value_source(id.as_str())
                        == Some(clap::parser::ValueSource::CommandLine)
                })
            {
                return Err(Cli::command().error(
                    ErrorKind::ArgumentConflict,
                    "render options cannot be combined with cat",
                ));
            }
            if matches.subcommand_name() == Some("check") && matches.get_flag("label") {
                return Err(Cli::command().error(
                    ErrorKind::ArgumentConflict,
                    "--label requires rendered output",
                ));
            }
            Cli::from_arg_matches(&matches)
        });
    let cli = match parsed {
        Ok(cli) => cli,
        Err(error) => {
            let exit_code = clap_exit_code(&error);
            let _ = error.print();
            return exit_code;
        }
    };
    if cli.command.is_none() && cli.render.inputs.is_empty() {
        let error = Cli::command().error(
            ErrorKind::MissingRequiredArgument,
            "the following required argument was not provided: <INPUT>",
        );
        let exit_code = clap_exit_code(&error);
        let _ = error.print();
        return exit_code;
    }
    if cli.render.inputs.len() > 1
        && (cli.render.output.is_some() || cli.render.inputs.iter().any(|p| p == Path::new("-")))
    {
        let error = Cli::command().error(
            ErrorKind::ArgumentConflict,
            "stdin and -o each require a single input",
        );
        let _ = error.print();
        return 2;
    }
    let format = cli
        .command
        .as_ref()
        .map(|command| match command {
            Command::Check(args) => args.common.diagnostic_format,
            Command::Cat(_) => DiagnosticFormat::Human,
        })
        .unwrap_or(cli.render.common.diagnostic_format);

    match dispatch(cli) {
        Ok(()) => 0,
        Err(error) => {
            report_error(&error, format);
            1
        }
    }
}

fn clap_exit_code(error: &clap::Error) -> u8 {
    u8::try_from(error.exit_code()).unwrap_or(1)
}

fn dispatch(cli: Cli) -> Result<(), CatsnackError> {
    match cli.command {
        Some(Command::Check(args)) => execute(&[args.input], args.common, None, true, false),
        Some(Command::Cat(args)) => cat_input(&args.input),
        None => execute(
            &cli.render.inputs,
            cli.render.common,
            cli.render.output,
            false,
            cli.render.label,
        ),
    }
}

/// Stream raw input without decoding, planning, or applying render options.
fn cat_input(input: &Path) -> Result<(), CatsnackError> {
    let mut stdout = io::stdout().lock();
    if input == Path::new("-") {
        copy_raw(&mut io::stdin().lock(), &mut stdout)
    } else {
        let mut file = fs::File::open(input).map_err(|error| {
            CatsnackError::new(
                DiagnosticCode::InputIo,
                format!("cannot open '{}': {error}", input.display()),
            )
        })?;
        copy_raw(&mut file, &mut stdout)
    }
}

/// Keep input and output failures distinct while using bounded copy memory.
fn copy_raw(input: &mut impl Read, output: &mut impl Write) -> Result<(), CatsnackError> {
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let count = match input.read(&mut buffer) {
            Ok(count) => count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => {
                return Err(CatsnackError::new(
                    DiagnosticCode::InputIo,
                    format!("cannot read input: {error}"),
                ));
            }
        };
        if count == 0 {
            break;
        }
        output.write_all(&buffer[..count]).map_err(|error| {
            CatsnackError::new(
                DiagnosticCode::OutputIo,
                format!("cannot write output: {error}"),
            )
        })?;
    }
    output.flush().map_err(|error| {
        CatsnackError::new(
            DiagnosticCode::OutputIo,
            format!("cannot flush output: {error}"),
        )
    })
}

fn execute(
    inputs: &[PathBuf],
    common: CommonArgs,
    output: Option<PathBuf>,
    check: bool,
    label: bool,
) -> Result<(), CatsnackError> {
    let limits = common.limits.apply(Limits::default())?;
    let mut context = load_context(common.data.as_deref(), &limits)?;
    apply_definitions(&mut context, &common.define)?;
    reject_reserved_context(&context)?;
    apply_identity_defaults(&mut context)?;
    let mut context = Value::Object(context);
    for (index, input) in inputs.iter().enumerate() {
        let plan = plan_input(input, &common, &limits)?;
        apply_environment(
            &plan,
            context.as_object_mut().expect("CLI context is an object"),
            &common.allow_env,
        )?;
        let rendered = render(&plan, &context)?;
        if check {
            let warnings =
                deduplicated_warnings(plan.warnings().iter().chain(rendered.warnings.iter()));
            report_warnings(&warnings, common.diagnostic_format);
            return Ok(());
        }
        if let Some(destination) = &output {
            ensure_output_is_distinct(destination, plan.source_paths())?;
            atomic_write(destination, rendered.text.as_bytes())?;
        } else {
            if label {
                let path = serde_json::to_string(&input.to_string_lossy())
                    .expect("strings always serialize");
                write_stdout(format!("--- {path} ---\n").as_bytes())?;
            }
            write_stdout(rendered.text.as_bytes())?;
            if index + 1 < inputs.len() && !rendered.text.ends_with('\n') {
                write_stdout(b"\n")?;
            }
        }
        if common.warn_missing {
            report_warnings(&rendered.warnings, common.diagnostic_format);
        }
    }
    Ok(())
}

fn apply_identity_defaults(context: &mut Map<String, Value>) -> Result<(), CatsnackError> {
    for (key, variable) in [
        ("agent_harness", "CATSNACK_AGENT_HARNESS"),
        ("agent_orchestrator", "CATSNACK_AGENT_ORCHESTRATOR"),
        ("agent_model", "CATSNACK_AGENT_MODEL"),
    ] {
        if context.contains_key(key) {
            continue;
        }
        match std::env::var(variable) {
            Ok(value) if !value.is_empty() => {
                context.insert(key.to_owned(), Value::String(value));
            }
            Err(std::env::VarError::NotUnicode(_)) => {
                return Err(CatsnackError::new(
                    DiagnosticCode::Context,
                    format!("{variable} is not valid Unicode"),
                ));
            }
            _ => {}
        }
    }
    Ok(())
}

fn plan_input(
    input: &Path,
    common: &CommonArgs,
    limits: &Limits,
) -> Result<catsnack::Plan, CatsnackError> {
    let target_os = common
        .target_os
        .map(TargetOs::from)
        .unwrap_or_else(TargetOs::current);
    let current_dir = std::env::current_dir().map_err(|error| {
        CatsnackError::new(
            DiagnosticCode::Root,
            format!("cannot read the current directory: {error}"),
        )
    })?;
    let named_roots = parse_named_roots(&common.root, &current_dir)?;
    if input == Path::new("-") {
        let entry_root = common
            .root_dir
            .as_ref()
            .map(|path| FileRoot::entry(absolutize(&current_dir, path)))
            .transpose()?;
        let bytes = read_stdin(limits.source_bytes_per_file)?;
        Planner::for_stdin(
            entry_root,
            named_roots,
            common.syntax.into(),
            limits.clone(),
        )?
        .with_target_os(target_os)
        .plan_bytes(&bytes)
    } else {
        let absolute_input = absolutize(&current_dir, input);
        let root_path = common
            .root_dir
            .as_ref()
            .map(|path| absolutize(&current_dir, path))
            .unwrap_or_else(|| {
                absolute_input
                    .parent()
                    .unwrap_or_else(|| Path::new("."))
                    .to_path_buf()
            });
        let entry_relative =
            pathdiff::diff_paths(&absolute_input, &root_path).ok_or_else(|| {
                CatsnackError::new(
                    DiagnosticCode::Root,
                    format!(
                        "cannot express entry '{}' beneath root '{}'",
                        absolute_input.display(),
                        root_path.display()
                    ),
                )
            })?;
        Planner::new(
            FileRoot::entry(&root_path)?,
            named_roots,
            common.syntax.into(),
            limits.clone(),
        )?
        .with_target_os(target_os)
        .plan(&entry_relative)
    }
}

fn write_stdout(bytes: &[u8]) -> Result<(), CatsnackError> {
    let mut stdout = io::stdout().lock();
    stdout
        .write_all(bytes)
        .and_then(|()| stdout.flush())
        .map_err(|error| {
            CatsnackError::new(
                DiagnosticCode::OutputIo,
                format!("cannot write stdout: {error}"),
            )
        })
}

fn reject_reserved_context(context: &Map<String, Value>) -> Result<(), CatsnackError> {
    if context.contains_key("os") {
        return Err(CatsnackError::new(
            DiagnosticCode::Context,
            "render context key 'os' is reserved by catsnack",
        ));
    }
    Ok(())
}

fn read_stdin(maximum_bytes: usize) -> Result<Vec<u8>, CatsnackError> {
    let read_limit = maximum_bytes.saturating_add(1);
    let mut bytes = Vec::with_capacity(read_limit.min(64 * 1024));
    io::stdin()
        .lock()
        .take(read_limit as u64)
        .read_to_end(&mut bytes)
        .map_err(|error| {
            CatsnackError::new(
                DiagnosticCode::IncludeIo,
                format!("cannot read stdin: {error}"),
            )
        })?;
    if bytes.len() > maximum_bytes {
        return Err(CatsnackError::new(
            DiagnosticCode::LimitSourceFile,
            format!("stdin is larger than the {maximum_bytes} byte limit"),
        ));
    }
    Ok(bytes)
}

impl LimitArgs {
    fn apply(&self, mut limits: Limits) -> Result<Limits, CatsnackError> {
        if let Some(value) = self.max_source_bytes {
            limits.source_bytes_per_file = positive(value, "max-source-bytes")?;
        }
        if let Some(value) = self.max_total_source_bytes {
            limits.total_unique_source_bytes = positive(value, "max-total-source-bytes")?;
        }
        if let Some(value) = self.max_include_depth {
            limits.include_depth = positive(value, "max-include-depth")?;
        }
        if let Some(value) = self.max_include_edges {
            limits.include_edges = positive(value, "max-include-edges")?;
        }
        if let Some(value) = self.max_value_nodes {
            limits.value_nodes = positive(value, "max-value-nodes")?;
        }
        if let Some(value) = self.max_conditional_arms {
            limits.conditional_arms = positive(value, "max-conditional-arms")?;
        }
        if let Some(value) = self.max_conditional_depth {
            limits.conditional_depth = positive(value, "max-conditional-depth")?;
        }
        if let Some(value) = self.max_expression_bytes {
            limits.expression_bytes = positive(value, "max-expression-bytes")?;
        }
        if let Some(value) = self.max_expression_fuel {
            if value == 0 {
                return Err(CatsnackError::new(
                    DiagnosticCode::Context,
                    "max-expression-fuel must be greater than zero",
                ));
            }
            limits.expression_fuel = value;
        }
        if let Some(value) = self.max_context_bytes {
            limits.context_json_bytes = positive(value, "max-context-bytes")?;
        }
        if let Some(value) = self.max_output_bytes {
            limits.expanded_output_bytes = positive(value, "max-output-bytes")?;
        }
        limits.validate()?;
        Ok(limits)
    }
}

fn positive(value: usize, option: &str) -> Result<usize, CatsnackError> {
    if value == 0 {
        Err(CatsnackError::new(
            DiagnosticCode::Context,
            format!("{option} must be greater than zero"),
        ))
    } else {
        Ok(value)
    }
}

fn parse_named_roots(
    values: &[String],
    current_dir: &Path,
) -> Result<Vec<FileRoot>, CatsnackError> {
    values
        .iter()
        .map(|value| {
            let (name, path) = value.split_once('=').ok_or_else(|| {
                CatsnackError::new(
                    DiagnosticCode::Root,
                    format!("root '{value}' must use NAME=PATH"),
                )
            })?;
            FileRoot::named(name, absolutize(current_dir, Path::new(path)))
        })
        .collect()
}

fn load_context(path: Option<&Path>, limits: &Limits) -> Result<Map<String, Value>, CatsnackError> {
    let Some(path) = path else {
        return Ok(Map::new());
    };
    let mut file = fs::File::open(path).map_err(|error| {
        CatsnackError::new(
            DiagnosticCode::Context,
            format!("cannot open context '{}': {error}", path.display()),
        )
    })?;
    let read_limit = limits.context_json_bytes.saturating_add(1);
    let mut bytes = Vec::with_capacity(read_limit.min(64 * 1024));
    Read::by_ref(&mut file)
        .take(read_limit as u64)
        .read_to_end(&mut bytes)
        .map_err(|error| {
            CatsnackError::new(
                DiagnosticCode::Context,
                format!("cannot read context '{}': {error}", path.display()),
            )
        })?;
    if bytes.len() > limits.context_json_bytes {
        return Err(CatsnackError::new(
            DiagnosticCode::LimitContext,
            format!(
                "context is larger than the {} byte limit",
                limits.context_json_bytes
            ),
        ));
    }
    let value: Value = serde_json::from_slice(&bytes).map_err(|error| {
        CatsnackError::new(
            DiagnosticCode::Context,
            format!("context '{}' is not valid JSON: {error}", path.display()),
        )
    })?;
    value.as_object().cloned().ok_or_else(|| {
        CatsnackError::new(
            DiagnosticCode::Context,
            "context root must be one JSON object",
        )
    })
}

fn apply_definitions(
    context: &mut Map<String, Value>,
    definitions: &[String],
) -> Result<(), CatsnackError> {
    for definition in definitions {
        let (key, value) = definition.split_once('=').ok_or_else(|| {
            CatsnackError::new(
                DiagnosticCode::Context,
                format!("definition '{definition}' must use KEY=VALUE"),
            )
        })?;
        if !valid_identifier(key) {
            return Err(CatsnackError::new(
                DiagnosticCode::Context,
                format!("definition key '{key}' must be an ASCII identifier"),
            ));
        }
        context.insert(key.to_owned(), Value::String(value.to_owned()));
    }
    Ok(())
}

fn apply_environment(
    plan: &catsnack::Plan,
    context: &mut Map<String, Value>,
    allowed: &[String],
) -> Result<(), CatsnackError> {
    for name in allowed {
        if name.is_empty() || name.contains(['\0', '=']) {
            return Err(CatsnackError::new(
                DiagnosticCode::Context,
                "allowed environment names must be non-empty and cannot contain NUL or '='",
            ));
        }
    }
    let allowed: HashSet<_> = allowed.iter().cloned().collect();
    let explicit = match context.get("env") {
        Some(Value::Object(values)) => values.clone(),
        Some(_) => {
            return Err(CatsnackError::new(
                DiagnosticCode::Context,
                "context key 'env' must be an object",
            ));
        }
        None => Map::new(),
    };
    for reference in plan.required_references() {
        if let Some(rest) = reference.name.strip_prefix("env.") {
            let name = rest.split('.').next().unwrap_or(rest);
            if !explicit.contains_key(name) && !allowed.contains(name) {
                return Err(CatsnackError::new(
                    DiagnosticCode::EnvironmentDenied,
                    format!("process environment name '{name}' is not allowed"),
                )
                .at(reference.source.clone()));
            }
        }
    }

    let mut environment = explicit;
    for name in allowed {
        if environment.contains_key(&name) {
            continue;
        }
        match std::env::var(&name) {
            Ok(value) => {
                environment.insert(name, Value::String(value));
            }
            Err(std::env::VarError::NotPresent) => {}
            Err(std::env::VarError::NotUnicode(_)) => {
                return Err(CatsnackError::new(
                    DiagnosticCode::Context,
                    format!("allowed environment name '{name}' is not valid Unicode"),
                ));
            }
        }
    }
    context.insert("env".to_owned(), Value::Object(environment));
    Ok(())
}

fn valid_identifier(value: &str) -> bool {
    let mut bytes = value.bytes();
    matches!(bytes.next(), Some(b'A'..=b'Z' | b'a'..=b'z' | b'_'))
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

fn ensure_output_is_distinct(output: &Path, source_paths: &[PathBuf]) -> Result<(), CatsnackError> {
    if output.exists() {
        for source in source_paths {
            if same_file::is_same_file(output, source).unwrap_or(false) {
                return Err(CatsnackError::new(
                    DiagnosticCode::OutputIdentity,
                    format!("output '{}' identifies an input source", output.display()),
                ));
            }
        }
    } else if let (Some(parent), Some(name)) = (output.parent(), output.file_name()) {
        if let Ok(parent) = fs::canonicalize(parent) {
            let candidate = parent.join(name);
            for source in source_paths {
                if fs::canonicalize(source)
                    .map(|path| path == candidate)
                    .unwrap_or(false)
                {
                    return Err(CatsnackError::new(
                        DiagnosticCode::OutputIdentity,
                        format!("output '{}' identifies an input source", output.display()),
                    ));
                }
            }
        }
    }
    Ok(())
}

fn atomic_write(destination: &Path, bytes: &[u8]) -> Result<(), CatsnackError> {
    let parent = destination.parent().unwrap_or_else(|| Path::new("."));
    let mut temporary = tempfile::NamedTempFile::new_in(parent).map_err(|error| {
        CatsnackError::new(
            DiagnosticCode::OutputIo,
            format!("cannot create output temporary file: {error}"),
        )
    })?;
    temporary.write_all(bytes).map_err(|error| {
        CatsnackError::new(
            DiagnosticCode::OutputIo,
            format!("cannot write output temporary file: {error}"),
        )
    })?;
    temporary.as_file().sync_all().map_err(|error| {
        CatsnackError::new(
            DiagnosticCode::OutputIo,
            format!("cannot flush output temporary file: {error}"),
        )
    })?;
    let (_, temporary_path) = temporary.keep().map_err(|error| {
        CatsnackError::new(
            DiagnosticCode::OutputIo,
            format!("cannot retain output temporary file: {error}"),
        )
    })?;
    replace_file(&temporary_path, destination).map_err(|error| {
        let _ = fs::remove_file(&temporary_path);
        CatsnackError::new(
            DiagnosticCode::OutputIo,
            format!("cannot replace output '{}': {error}", destination.display()),
        )
    })
}

#[cfg(not(windows))]
fn replace_file(source: &Path, destination: &Path) -> io::Result<()> {
    fs::rename(source, destination)
}

#[cfg(windows)]
fn replace_file(source: &Path, destination: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
    };

    let source: Vec<u16> = source.as_os_str().encode_wide().chain(Some(0)).collect();
    let destination: Vec<u16> = destination
        .as_os_str()
        .encode_wide()
        .chain(Some(0))
        .collect();
    let result = unsafe {
        MoveFileExW(
            source.as_ptr(),
            destination.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if result == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

fn absolutize(current_dir: &Path, path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        current_dir.join(path)
    }
}

fn report_error(error: &CatsnackError, format: DiagnosticFormat) {
    match format {
        DiagnosticFormat::Human => eprintln!("{error}"),
        DiagnosticFormat::Json => match serde_json::to_string(error) {
            Ok(json) => eprintln!("{json}"),
            Err(_) => eprintln!("[E_OUTPUT_IO] cannot serialize diagnostic"),
        },
    }
}

fn report_warnings(warnings: &[CatsnackError], format: DiagnosticFormat) {
    for warning in warnings {
        report_error(warning, format);
    }
}

fn deduplicated_warnings<'a>(
    warnings: impl IntoIterator<Item = &'a CatsnackError>,
) -> Vec<CatsnackError> {
    let mut seen = HashSet::new();
    let mut deduplicated = Vec::new();
    for warning in warnings {
        if seen.insert(warning.clone()) {
            deduplicated.push(warning.clone());
        }
    }
    deduplicated
}

#[cfg(test)]
mod raw_copy_tests {
    use super::*;

    struct FailingIo;
    impl Read for FailingIo {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::other("input failure"))
        }
    }
    impl Write for FailingIo {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::new(io::ErrorKind::BrokenPipe, "output failure"))
        }
        fn flush(&mut self) -> io::Result<()> {
            Err(io::Error::other("flush failure"))
        }
    }

    #[test]
    fn copy_classifies_read_write_and_flush_errors() {
        assert_eq!(
            copy_raw(&mut FailingIo, &mut Vec::new()).unwrap_err().code,
            DiagnosticCode::InputIo
        );
        assert_eq!(
            copy_raw(&mut b"data".as_slice(), &mut FailingIo)
                .unwrap_err()
                .code,
            DiagnosticCode::OutputIo
        );
        assert_eq!(
            copy_raw(&mut b"".as_slice(), &mut FailingIo)
                .unwrap_err()
                .code,
            DiagnosticCode::OutputIo
        );
    }
}
