use serde::Serialize;
use std::fmt;

/// Stable categories used by CLI and structured diagnostics.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize)]
pub enum DiagnosticCode {
    #[serde(rename = "W_MISSING_ENTRY")]
    MissingEntry,
    #[serde(rename = "E_UTF8")]
    Utf8,
    #[serde(rename = "E_SYNTAX")]
    Syntax,
    #[serde(rename = "E_EXPR")]
    Expression,
    #[serde(rename = "E_DECISION")]
    Decision,
    #[serde(rename = "E_INCLUDE_PATH")]
    IncludePath,
    #[serde(rename = "E_ROOT")]
    Root,
    #[serde(rename = "E_INCLUDE_IO")]
    IncludeIo,
    #[serde(rename = "E_REQUIRED_INCLUDE")]
    RequiredInclude,
    #[serde(rename = "E_CYCLE")]
    Cycle,
    #[serde(rename = "E_LIMIT_SOURCE_FILE")]
    LimitSourceFile,
    #[serde(rename = "E_LIMIT_SOURCE_TOTAL")]
    LimitSourceTotal,
    #[serde(rename = "E_LIMIT_INCLUDE_DEPTH")]
    LimitIncludeDepth,
    #[serde(rename = "E_LIMIT_INCLUDE_EDGES")]
    LimitIncludeEdges,
    #[serde(rename = "E_LIMIT_NAMED_ROOTS")]
    LimitNamedRoots,
    #[serde(rename = "E_LIMIT_VALUE_NODES")]
    LimitValueNodes,
    #[serde(rename = "E_LIMIT_CONDITIONAL_ARMS")]
    LimitConditionalArms,
    #[serde(rename = "E_LIMIT_CONDITIONAL_DEPTH")]
    LimitConditionalDepth,
    #[serde(rename = "E_LIMIT_EXPRESSION_BYTES")]
    LimitExpressionBytes,
    #[serde(rename = "E_LIMIT_CONTEXT")]
    LimitContext,
    #[serde(rename = "E_CONTEXT")]
    Context,
    #[serde(rename = "E_LIMIT_OUTPUT")]
    LimitOutput,
    #[serde(rename = "E_ENV_DENIED")]
    EnvironmentDenied,
    #[serde(rename = "E_UNDEFINED")]
    Undefined,
    #[serde(rename = "E_VALUE_TYPE")]
    ValueType,
    #[serde(rename = "E_OUTPUT_IDENTITY")]
    OutputIdentity,
    #[serde(rename = "E_OUTPUT_IO")]
    OutputIo,
    #[serde(rename = "E_INPUT_IO")]
    InputIo,
}

impl DiagnosticCode {
    /// Return the stable wire spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MissingEntry => "W_MISSING_ENTRY",
            Self::Utf8 => "E_UTF8",
            Self::Syntax => "E_SYNTAX",
            Self::Expression => "E_EXPR",
            Self::Decision => "E_DECISION",
            Self::IncludePath => "E_INCLUDE_PATH",
            Self::Root => "E_ROOT",
            Self::IncludeIo => "E_INCLUDE_IO",
            Self::RequiredInclude => "E_REQUIRED_INCLUDE",
            Self::Cycle => "E_CYCLE",
            Self::LimitSourceFile => "E_LIMIT_SOURCE_FILE",
            Self::LimitSourceTotal => "E_LIMIT_SOURCE_TOTAL",
            Self::LimitIncludeDepth => "E_LIMIT_INCLUDE_DEPTH",
            Self::LimitIncludeEdges => "E_LIMIT_INCLUDE_EDGES",
            Self::LimitNamedRoots => "E_LIMIT_NAMED_ROOTS",
            Self::LimitValueNodes => "E_LIMIT_VALUE_NODES",
            Self::LimitConditionalArms => "E_LIMIT_CONDITIONAL_ARMS",
            Self::LimitConditionalDepth => "E_LIMIT_CONDITIONAL_DEPTH",
            Self::LimitExpressionBytes => "E_LIMIT_EXPRESSION_BYTES",
            Self::LimitContext => "E_LIMIT_CONTEXT",
            Self::Context => "E_CONTEXT",
            Self::LimitOutput => "E_LIMIT_OUTPUT",
            Self::EnvironmentDenied => "E_ENV_DENIED",
            Self::Undefined => "E_UNDEFINED",
            Self::ValueType => "E_VALUE_TYPE",
            Self::OutputIdentity => "E_OUTPUT_IDENTITY",
            Self::OutputIo => "E_OUTPUT_IO",
            Self::InputIo => "E_INPUT_IO",
        }
    }
}

/// A source position in decoded, BOM-stripped UTF-8.
#[derive(Clone, Debug, Eq, Hash, PartialEq, Serialize)]
pub struct SourceLocation {
    pub path: String,
    pub line: usize,
    pub column: usize,
    pub byte_offset: usize,
}

/// One caller in an include chain.
#[derive(Clone, Debug, Eq, Hash, PartialEq, Serialize)]
pub struct IncludeFrame {
    pub path: String,
    pub line: usize,
    pub column: usize,
}

/// A catsnack failure with safe, structured context.
#[derive(Clone, Debug, Eq, Hash, PartialEq, Serialize)]
pub struct CatsnackError {
    pub code: DiagnosticCode,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<SourceLocation>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub include_stack: Vec<IncludeFrame>,
}

impl CatsnackError {
    pub fn new(code: DiagnosticCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            source: None,
            include_stack: Vec::new(),
        }
    }

    pub fn at(mut self, source: SourceLocation) -> Self {
        self.source = Some(source);
        self
    }

    pub fn with_include_stack(mut self, include_stack: Vec<IncludeFrame>) -> Self {
        self.include_stack = include_stack;
        self
    }
}

impl fmt::Display for CatsnackError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(source) = &self.source {
            write!(
                formatter,
                "{}:{}:{} [{}] {}",
                source.path,
                source.line,
                source.column,
                self.code.as_str(),
                self.message
            )?;
        } else {
            write!(formatter, "[{}] {}", self.code.as_str(), self.message)?;
        }
        for frame in &self.include_stack {
            write!(
                formatter,
                "\n  included from {}:{}:{}",
                frame.path, frame.line, frame.column
            )?;
        }
        Ok(())
    }
}

impl std::error::Error for CatsnackError {}
