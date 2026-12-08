use crate::limits::checked_increment;
use crate::{CatsnackError, DiagnosticCode, SourceLocation};
use minijinja::{Environment, UndefinedBehavior};
use serde::Serialize;

/// catsnack's one active marker profile for an invocation.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SyntaxProfile {
    #[default]
    Unicode,
    Ascii,
}

impl SyntaxProfile {
    pub const fn prefix(self) -> &'static str {
        match self {
            Self::Unicode => "🐈",
            Self::Ascii => "CAT",
        }
    }
}

/// A half-open source byte range in decoded, BOM-stripped UTF-8.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SourceSpan {
    pub start: usize,
    pub end: usize,
}

/// How a missing source at one include site is handled.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum IncludePolicy {
    Optional,
    Standard,
    Required,
}

#[derive(Clone, Debug)]
pub(crate) struct ParsedConditionalArm {
    pub(crate) expression: String,
    pub(crate) references: Vec<String>,
    pub(crate) span: SourceSpan,
    pub(crate) body: Vec<ParsedNode>,
}

#[derive(Clone, Debug)]
pub(crate) struct ParsedConditionalElse {
    pub(crate) span: SourceSpan,
    pub(crate) body: Vec<ParsedNode>,
}

#[derive(Clone, Debug)]
pub(crate) enum ParsedNode {
    Literal {
        text: String,
        span: SourceSpan,
    },
    Escaped {
        text: String,
        span: SourceSpan,
    },
    Value {
        expression: String,
        references: Vec<String>,
        span: SourceSpan,
    },
    Include {
        spec: String,
        policy: IncludePolicy,
        span: SourceSpan,
    },
    Conditional {
        arms: Vec<ParsedConditionalArm>,
        else_arm: Option<ParsedConditionalElse>,
        span: SourceSpan,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Marker {
    Brace,
    Include(IncludePolicy),
    LineComment,
    BlockCommentOpen,
    BlockCommentClose,
}

impl Marker {
    const fn text(self) -> &'static str {
        match self {
            Self::Brace => "{",
            Self::Include(IncludePolicy::Optional) => "?<",
            Self::Include(IncludePolicy::Standard) => "<",
            Self::Include(IncludePolicy::Required) => "!<",
            Self::LineComment => "//",
            Self::BlockCommentOpen => "/*",
            Self::BlockCommentClose => "*/",
        }
    }
}

#[derive(Clone, Debug)]
enum ScannedItem {
    Node(ParsedNode),
    Directive(ControlDirective),
}

#[derive(Clone, Debug)]
enum ControlDirective {
    If {
        expression: String,
        references: Vec<String>,
        span: SourceSpan,
    },
    Elif {
        expression: String,
        references: Vec<String>,
        span: SourceSpan,
    },
    Else {
        span: SourceSpan,
    },
    Endif {
        span: SourceSpan,
    },
}

#[derive(Debug)]
struct ConditionalFrame {
    opening_span: SourceSpan,
    arms: Vec<ParsedConditionalArm>,
    else_arm: Option<ParsedConditionalElse>,
}

pub(crate) fn expression_environment(fuel: u64, recursion: usize) -> Environment<'static> {
    let mut environment = Environment::empty();
    environment.set_undefined_behavior(UndefinedBehavior::Strict);
    environment.set_fuel(Some(fuel));
    environment.set_recursion_limit(recursion);
    environment.add_filter("default", minijinja::filters::default);
    environment
}

pub(crate) fn parse_source(
    text: &str,
    path: &str,
    profile: SyntaxProfile,
    expression_bytes: usize,
    conditional_arms: usize,
    conditional_depth: usize,
) -> Result<Vec<ParsedNode>, CatsnackError> {
    if let Some(declaration) = raw_declaration_span(text, profile) {
        return Ok([(0, declaration.start), (declaration.end, text.len())]
            .into_iter()
            .filter(|(start, end)| start < end)
            .map(|(start, end)| ParsedNode::Literal {
                text: text[start..end].to_owned(),
                span: SourceSpan { start, end },
            })
            .collect());
    }
    let prefix = profile.prefix();
    let mut items = Vec::new();
    let mut literal_start = 0;
    let mut cursor = 0;

    while cursor < text.len() {
        if !text[cursor..].starts_with(prefix) {
            cursor += text[cursor..]
                .chars()
                .next()
                .expect("cursor is on a character boundary")
                .len_utf8();
            continue;
        }

        let run_start = cursor;
        let mut run_count = 0usize;
        while text[cursor..].starts_with(prefix) {
            cursor += prefix.len();
            run_count += 1;
        }
        let Some(marker) = marker_at(&text[cursor..]) else {
            continue;
        };

        push_literal(&mut items, text, literal_start, run_start);
        let pairs = run_count / 2;
        let active_start = run_start + pairs * 2 * prefix.len();
        if pairs > 0 {
            items.push(ScannedItem::Node(ParsedNode::Escaped {
                text: prefix.repeat(pairs),
                span: SourceSpan {
                    start: run_start,
                    end: run_start + pairs * 2 * prefix.len(),
                },
            }));
        }

        let marker_start = cursor;
        cursor += marker.text().len();
        if run_count % 2 == 0 {
            items.push(ScannedItem::Node(ParsedNode::Escaped {
                text: marker.text().to_owned(),
                span: SourceSpan {
                    start: marker_start,
                    end: cursor,
                },
            }));
            literal_start = cursor;
            continue;
        }

        match marker {
            Marker::Brace => {
                let close = find_value_close(text, cursor)
                    .map_err(|(offset, message)| syntax_error(path, text, offset, message))?;
                let span = SourceSpan {
                    start: active_start,
                    end: close + 1,
                };
                let contents = &text[cursor..close];
                let trimmed = contents.trim_matches([' ', '\t']);
                if trimmed.starts_with('#') {
                    items.push(ScannedItem::Directive(parse_control_directive(
                        path,
                        text,
                        cursor,
                        contents,
                        span,
                        expression_bytes,
                    )?));
                } else {
                    let (expression, references) = parse_expression(
                        path,
                        text,
                        cursor,
                        contents,
                        expression_bytes,
                        "value expression cannot be empty",
                    )?;
                    items.push(ScannedItem::Node(ParsedNode::Value {
                        expression,
                        references,
                        span,
                    }));
                }
                cursor = close + 1;
                literal_start = cursor;
            }
            Marker::Include(policy) => {
                let remainder = &text[cursor..];
                let Some(relative_close) = remainder.find('>') else {
                    return Err(syntax_error(
                        path,
                        text,
                        cursor,
                        "include is missing its closing '>'",
                    ));
                };
                let close = cursor + relative_close;
                let spec = text[cursor..close].trim_matches([' ', '\t']);
                validate_include_spec(path, text, cursor, spec)?;
                items.push(ScannedItem::Node(ParsedNode::Include {
                    spec: spec.to_owned(),
                    policy,
                    span: SourceSpan {
                        start: active_start,
                        end: close + 1,
                    },
                }));
                cursor = close + 1;
                literal_start = cursor;
            }
            Marker::LineComment => {
                cursor = find_line_end(text, cursor);
                literal_start = cursor;
            }
            Marker::BlockCommentOpen => {
                cursor = find_block_comment_close(text, cursor, prefix).ok_or_else(|| {
                    syntax_error(
                        path,
                        text,
                        active_start,
                        "block comment is missing its closing marker",
                    )
                })?;
                literal_start = cursor;
            }
            Marker::BlockCommentClose => {
                return Err(syntax_error(
                    path,
                    text,
                    active_start,
                    "unexpected block comment closing marker",
                ));
            }
        }
    }

    push_literal(&mut items, text, literal_start, text.len());
    build_conditionals(items, path, text, conditional_arms, conditional_depth)
}

/// Locate the one consumed declaration before any body syntax is interpreted.
/// A header wins so everything after it, including a footer, remains literal.
fn raw_declaration_span(text: &str, profile: SyntaxProfile) -> Option<SourceSpan> {
    let (plain, hidden) = match profile {
        SyntaxProfile::Unicode => ("🐈{#raw}", "<!-- 🐈{#raw} -->"),
        SyntaxProfile::Ascii => ("CAT{#raw}", "<!-- CAT{#raw} -->"),
    };
    if text.starts_with(plain) {
        if let Some(end) = declaration_line_end(text, plain.len()) {
            return Some(SourceSpan { start: 0, end });
        }
    }

    // Only trailing whitespace is scanned; ordinary body text needs no extra pass.
    let content = text.trim_end_matches([' ', '\t', '\r', '\n']);
    for marker in [plain, hidden] {
        if let Some(before) = content.strip_suffix(marker) {
            let start = before.len();
            if start == 0 || matches!(text.as_bytes()[start - 1], b'\r' | b'\n') {
                return declaration_line_end(text, content.len())
                    .map(|end| SourceSpan { start, end });
            }
        }
    }
    None
}

/// Accept EOF or exactly one line terminator immediately after the marker.
fn declaration_line_end(text: &str, offset: usize) -> Option<usize> {
    let rest = &text[offset..];
    if rest.starts_with("\r\n") {
        Some(offset + 2)
    } else if rest.starts_with(['\r', '\n']) {
        Some(offset + 1)
    } else if rest.is_empty() {
        Some(offset)
    } else {
        None
    }
}

fn marker_at(text: &str) -> Option<Marker> {
    if text.starts_with("?<") {
        Some(Marker::Include(IncludePolicy::Optional))
    } else if text.starts_with("!<") {
        Some(Marker::Include(IncludePolicy::Required))
    } else if text.starts_with("//") {
        Some(Marker::LineComment)
    } else if text.starts_with("/*") {
        Some(Marker::BlockCommentOpen)
    } else if text.starts_with("*/") {
        Some(Marker::BlockCommentClose)
    } else if text.starts_with('{') {
        Some(Marker::Brace)
    } else if text.starts_with('<') {
        Some(Marker::Include(IncludePolicy::Standard))
    } else {
        None
    }
}

fn parse_control_directive(
    path: &str,
    text: &str,
    contents_start: usize,
    contents: &str,
    span: SourceSpan,
    expression_bytes: usize,
) -> Result<ControlDirective, CatsnackError> {
    let trimmed_start = contents.trim_start_matches([' ', '\t']);
    let leading = contents.len() - trimmed_start.len();
    let directive = trimmed_start.trim_end_matches([' ', '\t']);
    let directive_start = contents_start + leading;

    if directive == "#else" {
        return Ok(ControlDirective::Else { span });
    }
    if directive == "#endif" {
        return Ok(ControlDirective::Endif { span });
    }
    for (keyword, is_if) in [("#if", true), ("#elif", false)] {
        if let Some(rest) = directive.strip_prefix(keyword) {
            if !rest.starts_with([' ', '\t']) {
                let message = if rest.is_empty() {
                    format!("{keyword} requires an expression")
                } else {
                    format!("unknown control directive '{directive}'")
                };
                return Err(syntax_error(path, text, directive_start, message));
            }
            let expression_leading = rest.len() - rest.trim_start_matches([' ', '\t']).len();
            let expression = rest.trim_matches([' ', '\t']);
            let expression_start = directive_start + keyword.len() + expression_leading;
            let (expression, references) = parse_expression(
                path,
                text,
                expression_start,
                expression,
                expression_bytes,
                &format!("{keyword} requires an expression"),
            )?;
            return if is_if {
                Ok(ControlDirective::If {
                    expression,
                    references,
                    span,
                })
            } else {
                Ok(ControlDirective::Elif {
                    expression,
                    references,
                    span,
                })
            };
        }
    }

    Err(syntax_error(
        path,
        text,
        directive_start,
        format!("unknown control directive '{directive}'"),
    ))
}

fn parse_expression(
    path: &str,
    text: &str,
    expression_start: usize,
    expression: &str,
    expression_bytes: usize,
    empty_message: &str,
) -> Result<(String, Vec<String>), CatsnackError> {
    if expression.trim().is_empty() {
        return Err(syntax_error(path, text, expression_start, empty_message));
    }
    if expression.len() > expression_bytes {
        return Err(CatsnackError::new(
            DiagnosticCode::LimitExpressionBytes,
            format!(
                "expression is {} bytes; limit is {} bytes",
                expression.len(),
                expression_bytes
            ),
        )
        .at(location(path, text, expression_start)));
    }
    validate_expression_policy(path, text, expression_start, expression)?;
    decision_calls(expression).map_err(|message| {
        CatsnackError::new(DiagnosticCode::Decision, message).at(location(
            path,
            text,
            expression_start,
        ))
    })?;
    let environment = expression_environment(10_000, 64);
    let compiled = environment
        .compile_expression(expression)
        .map_err(|error| {
            CatsnackError::new(DiagnosticCode::Expression, error.to_string()).at(location(
                path,
                text,
                expression_start,
            ))
        })?;
    let mut references: Vec<_> = compiled.undeclared_variables(true).into_iter().collect();
    if references.iter().any(|reference| {
        reference == "__catsnack_decisions" || reference.starts_with("__catsnack_decisions.")
    }) {
        return Err(CatsnackError::new(
            DiagnosticCode::Decision,
            "the internal decision namespace is unavailable in authored expressions",
        )
        .at(location(path, text, expression_start)));
    }
    references.retain(|reference| reference != "decision");
    references.sort_by(|left, right| {
        expression
            .find(left)
            .unwrap_or(usize::MAX)
            .cmp(&expression.find(right).unwrap_or(usize::MAX))
            .then_with(|| left.cmp(right))
    });
    references.dedup();
    Ok((expression.to_owned(), references))
}

pub(crate) struct DecisionCall {
    pub question: String,
    pub start: usize,
    pub end: usize,
}

/// Inspect calls in an already bounded expression, ignoring quoted text and attributes.
pub(crate) fn decision_calls(expression: &str) -> Result<Vec<DecisionCall>, &'static str> {
    let bytes = expression.as_bytes();
    let mut calls = Vec::new();
    let mut index = 0;
    let mut previous = None;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'\'' || byte == b'"' {
            index = string_end(bytes, index).ok_or("invalid decision string literal")?;
            previous = Some(b'"');
        } else if byte.is_ascii_alphabetic() || byte == b'_' {
            let start = index;
            index += 1;
            while index < bytes.len()
                && (bytes[index].is_ascii_alphanumeric() || bytes[index] == b'_')
            {
                index += 1;
            }
            if &expression[start..index] == "decision" && previous != Some(b'.') {
                while bytes.get(index).is_some_and(u8::is_ascii_whitespace) {
                    index += 1;
                }
                if bytes.get(index) != Some(&b'(') {
                    return Err("decision requires exactly one nonempty string literal");
                }
                index += 1;
                while bytes.get(index).is_some_and(u8::is_ascii_whitespace) {
                    index += 1;
                }
                let literal_start = index;
                if !matches!(bytes.get(index), Some(b'\'' | b'"')) {
                    return Err("decision requires exactly one nonempty string literal");
                }
                index = string_end(bytes, index).ok_or("invalid decision string literal")?;
                let environment = expression_environment(10_000, 64);
                let value = environment
                    .compile_expression(&expression[literal_start..index])
                    .and_then(|literal| literal.eval(()))
                    .map_err(|_| "invalid decision string literal")?;
                let question = value
                    .as_str()
                    .ok_or("invalid decision string literal")?
                    .to_owned();
                if question.trim().is_empty() {
                    return Err("decision question must not be empty");
                }
                while bytes.get(index).is_some_and(u8::is_ascii_whitespace) {
                    index += 1;
                }
                if bytes.get(index) != Some(&b')') {
                    return Err("decision requires exactly one nonempty string literal");
                }
                index += 1;
                calls.push(DecisionCall {
                    question,
                    start,
                    end: index,
                });
            }
            previous = Some(b'a');
        } else {
            if !byte.is_ascii_whitespace() {
                previous = Some(byte);
            }
            index += 1;
        }
    }
    Ok(calls)
}

fn string_end(bytes: &[u8], start: usize) -> Option<usize> {
    let quote = bytes[start];
    let mut index = start + 1;
    while index < bytes.len() {
        if bytes[index] == b'\\' {
            index += 2;
        } else if bytes[index] == quote {
            return Some(index + 1);
        } else {
            index += 1;
        }
    }
    None
}

fn build_conditionals(
    items: Vec<ScannedItem>,
    path: &str,
    text: &str,
    conditional_arm_limit: usize,
    conditional_depth_limit: usize,
) -> Result<Vec<ParsedNode>, CatsnackError> {
    // These per-source guards bound the nested AST we construct. The planner
    // repeats them over the expanded include graph, where the totals can grow.
    let mut root = Vec::new();
    let mut stack: Vec<ConditionalFrame> = Vec::new();
    let mut conditional_arms = 0_usize;

    for item in items {
        match item {
            ScannedItem::Node(node) => append_parsed_node(&mut root, &mut stack, node),
            ScannedItem::Directive(ControlDirective::If {
                expression,
                references,
                span,
            }) => {
                let depth = stack.len() + 1;
                if depth > conditional_depth_limit {
                    return Err(CatsnackError::new(
                        DiagnosticCode::LimitConditionalDepth,
                        format!(
                            "conditional depth {depth} exceeds the limit of {conditional_depth_limit}"
                        ),
                    )
                    .at(location(path, text, span.start)));
                }
                conditional_arms = increment_conditional_arms(
                    conditional_arms,
                    conditional_arm_limit,
                    path,
                    text,
                    span.start,
                )?;
                stack.push(ConditionalFrame {
                    opening_span: span,
                    arms: vec![ParsedConditionalArm {
                        expression,
                        references,
                        span,
                        body: Vec::new(),
                    }],
                    else_arm: None,
                });
            }
            ScannedItem::Directive(ControlDirective::Elif {
                expression,
                references,
                span,
            }) => {
                let Some(frame) = stack.last_mut() else {
                    return Err(syntax_error(
                        path,
                        text,
                        span.start,
                        "#elif has no matching #if",
                    ));
                };
                if frame.else_arm.is_some() {
                    return Err(syntax_error(
                        path,
                        text,
                        span.start,
                        "#elif cannot follow #else",
                    ));
                }
                conditional_arms = increment_conditional_arms(
                    conditional_arms,
                    conditional_arm_limit,
                    path,
                    text,
                    span.start,
                )?;
                frame.arms.push(ParsedConditionalArm {
                    expression,
                    references,
                    span,
                    body: Vec::new(),
                });
            }
            ScannedItem::Directive(ControlDirective::Else { span }) => {
                let Some(frame) = stack.last_mut() else {
                    return Err(syntax_error(
                        path,
                        text,
                        span.start,
                        "#else has no matching #if",
                    ));
                };
                if frame.else_arm.is_some() {
                    return Err(syntax_error(
                        path,
                        text,
                        span.start,
                        "conditional has more than one #else",
                    ));
                }
                conditional_arms = increment_conditional_arms(
                    conditional_arms,
                    conditional_arm_limit,
                    path,
                    text,
                    span.start,
                )?;
                frame.else_arm = Some(ParsedConditionalElse {
                    span,
                    body: Vec::new(),
                });
            }
            ScannedItem::Directive(ControlDirective::Endif { span }) => {
                let Some(frame) = stack.pop() else {
                    return Err(syntax_error(
                        path,
                        text,
                        span.start,
                        "#endif has no matching #if",
                    ));
                };
                append_parsed_node(
                    &mut root,
                    &mut stack,
                    ParsedNode::Conditional {
                        arms: frame.arms,
                        else_arm: frame.else_arm,
                        span: SourceSpan {
                            start: frame.opening_span.start,
                            end: span.end,
                        },
                    },
                );
            }
        }
    }

    if let Some(frame) = stack.last() {
        return Err(syntax_error(
            path,
            text,
            frame.opening_span.start,
            "conditional is missing its #endif",
        ));
    }
    Ok(root)
}

fn append_parsed_node(
    root: &mut Vec<ParsedNode>,
    stack: &mut [ConditionalFrame],
    node: ParsedNode,
) {
    if let Some(frame) = stack.last_mut() {
        if let Some(else_arm) = frame.else_arm.as_mut() {
            else_arm.body.push(node);
        } else {
            frame
                .arms
                .last_mut()
                .expect("#if creates one arm")
                .body
                .push(node);
        }
    } else {
        root.push(node);
    }
}

fn increment_conditional_arms(
    current: usize,
    limit: usize,
    path: &str,
    text: &str,
    offset: usize,
) -> Result<usize, CatsnackError> {
    checked_increment(
        current,
        limit,
        DiagnosticCode::LimitConditionalArms,
        "conditional arms",
    )
    .map_err(|error| error.at(location(path, text, offset)))
}

fn find_line_end(text: &str, start: usize) -> usize {
    text[start..]
        .char_indices()
        .find_map(|(relative, character)| {
            matches!(character, '\r' | '\n').then_some(start + relative)
        })
        .unwrap_or(text.len())
}

fn find_block_comment_close(text: &str, start: usize, prefix: &str) -> Option<usize> {
    let mut cursor = start;
    while cursor < text.len() {
        if text[cursor..].starts_with(prefix) {
            let mut run_count = 0_usize;
            while text[cursor..].starts_with(prefix) {
                cursor += prefix.len();
                run_count += 1;
            }
            if run_count % 2 == 1 && text[cursor..].starts_with("*/") {
                return Some(cursor + 2);
            }
            continue;
        }
        cursor += text[cursor..]
            .chars()
            .next()
            .expect("cursor is on a character boundary")
            .len_utf8();
    }
    None
}

fn validate_expression_policy(
    path: &str,
    source_text: &str,
    expression_start: usize,
    expression: &str,
) -> Result<(), CatsnackError> {
    let mut quote = None;
    let mut escaped = false;
    for (relative, character) in expression.char_indices() {
        if let Some(active_quote) = quote {
            if escaped {
                escaped = false;
            } else if character == '\\' {
                escaped = true;
            } else if character == active_quote {
                quote = None;
            }
            continue;
        }
        match character {
            '\'' | '"' => quote = Some(character),
            '+' | '*' | '~' => {
                return Err(CatsnackError::new(
                    DiagnosticCode::Expression,
                    format!(
                        "operator '{character}' is unavailable in catsnack 0.1 because it can amplify allocations"
                    ),
                )
                .at(location(
                    path,
                    source_text,
                    expression_start + relative,
                )));
            }
            _ => {}
        }
    }
    Ok(())
}

fn push_literal(items: &mut Vec<ScannedItem>, text: &str, start: usize, end: usize) {
    if start < end {
        items.push(ScannedItem::Node(ParsedNode::Literal {
            text: text[start..end].to_owned(),
            span: SourceSpan { start, end },
        }));
    }
}

fn find_value_close(text: &str, start: usize) -> Result<usize, (usize, &'static str)> {
    let mut stack = Vec::new();
    let mut quote = None;
    let mut escaped = false;

    for (relative, character) in text[start..].char_indices() {
        let offset = start + relative;
        if let Some(active_quote) = quote {
            if escaped {
                escaped = false;
            } else if character == '\\' {
                escaped = true;
            } else if character == active_quote {
                quote = None;
            }
            continue;
        }

        match character {
            '\'' | '"' => quote = Some(character),
            '(' | '[' | '{' => stack.push(character),
            ')' => pop_expected(&mut stack, '(', offset)?,
            ']' => pop_expected(&mut stack, '[', offset)?,
            '}' if stack.is_empty() => return Ok(offset),
            '}' => pop_expected(&mut stack, '{', offset)?,
            _ => {}
        }
    }

    if quote.is_some() {
        Err((text.len(), "value expression has an unclosed string"))
    } else {
        Err((text.len(), "value expression is missing its closing '}'"))
    }
}

fn pop_expected(
    stack: &mut Vec<char>,
    expected: char,
    offset: usize,
) -> Result<(), (usize, &'static str)> {
    if stack.pop() == Some(expected) {
        Ok(())
    } else {
        Err((offset, "value expression has mismatched delimiters"))
    }
}

fn validate_include_spec(
    path: &str,
    text: &str,
    offset: usize,
    spec: &str,
) -> Result<(), CatsnackError> {
    if spec.is_empty() {
        return Err(syntax_error(
            path,
            text,
            offset,
            "include path cannot be empty",
        ));
    }
    if spec.starts_with('/') || spec.starts_with('\\') {
        return Err(CatsnackError::new(
            DiagnosticCode::IncludePath,
            "include path must be relative to a registered root",
        )
        .at(location(path, text, offset)));
    }
    let bytes = spec.as_bytes();
    if bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'/' {
        return Err(CatsnackError::new(
            DiagnosticCode::IncludePath,
            "include path cannot use a Windows drive prefix",
        )
        .at(location(path, text, offset)));
    }
    if spec.chars().any(|character| {
        character == '\\' || character == '\n' || character == '\r' || character.is_control()
    }) {
        return Err(CatsnackError::new(
            DiagnosticCode::IncludePath,
            "include path contains a forbidden control character or backslash",
        )
        .at(location(path, text, offset)));
    }
    Ok(())
}

pub(crate) fn location(path: &str, text: &str, byte_offset: usize) -> SourceLocation {
    let safe_offset = byte_offset.min(text.len());
    let prefix = &text[..safe_offset];
    let line = prefix.bytes().filter(|byte| *byte == b'\n').count() + 1;
    let line_start = prefix.rfind('\n').map_or(0, |index| index + 1);
    let column = text[line_start..safe_offset].chars().count() + 1;
    SourceLocation {
        path: path.to_owned(),
        line,
        column,
        byte_offset: safe_offset,
    }
}

fn syntax_error(
    path: &str,
    text: &str,
    byte_offset: usize,
    message: impl Into<String>,
) -> CatsnackError {
    CatsnackError::new(DiagnosticCode::Syntax, message).at(location(path, text, byte_offset))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decision_scanner_respects_quotes_attributes_and_multiple_calls() {
        let calls = decision_calls("decision('A\\'s?') and decision( \"B 🦊?\" ) and 'decision(ignored)' and obj.decision('method')").unwrap();
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].question, "A's?");
        assert_eq!(calls[1].question, "B 🦊?");
        assert_eq!(string_end(b"'trailing\\", 0), None);
    }

    #[test]
    fn raw_declaration_ranges_exclude_only_metadata() {
        for (source, start, end) in [
            ("CAT{#raw}\r\nbody", 0, 11),
            ("x\r\n<!-- CAT{#raw} -->\r\n \t\r\n", 3, 23),
            ("x\nCAT{#raw}", 2, 11),
        ] {
            assert_eq!(
                raw_declaration_span(source, SyntaxProfile::Ascii),
                Some(SourceSpan { start, end })
            );
        }
        assert_eq!(
            raw_declaration_span("CAT{#raw} \n", SyntaxProfile::Ascii),
            None
        );
        assert_eq!(
            raw_declaration_span("CATCAT{#raw}", SyntaxProfile::Ascii),
            None
        );
    }

    fn parse_fixture(source: &str) -> Result<Vec<ParsedNode>, CatsnackError> {
        parse_source(
            source,
            "case.md",
            SyntaxProfile::Unicode,
            8 * 1024,
            4_096,
            64,
        )
    }

    fn static_text(nodes: &[ParsedNode]) -> String {
        nodes
            .iter()
            .map(|node| match node {
                ParsedNode::Literal { text, .. } | ParsedNode::Escaped { text, .. } => {
                    text.as_str()
                }
                _ => panic!("fixture should contain only static nodes"),
            })
            .collect()
    }

    #[test]
    fn scanner_applies_maximal_prefix_runs() {
        let nodes = parse_source(
            "🐈{name}|🐈🐈{name}|🐈🐈🐈{name}|🐈🐈🐈🐈{name}",
            "case.md",
            SyntaxProfile::Unicode,
            8 * 1024,
            4_096,
            64,
        )
        .expect("valid syntax");

        let kinds: Vec<_> = nodes
            .iter()
            .map(|node| match node {
                ParsedNode::Literal { text, .. } => format!("literal:{text}"),
                ParsedNode::Escaped { text, .. } => format!("escaped:{text}"),
                ParsedNode::Value { expression, .. } => format!("value:{expression}"),
                ParsedNode::Include { spec, .. } => format!("include:{spec}"),
                ParsedNode::Conditional { .. } => "conditional".to_owned(),
            })
            .collect();

        assert_eq!(
            kinds,
            [
                "value:name",
                "literal:|",
                "escaped:🐈",
                "escaped:{",
                "literal:name}|",
                "escaped:🐈",
                "value:name",
                "literal:|",
                "escaped:🐈🐈",
                "escaped:{",
                "literal:name}",
            ]
        );
    }

    #[test]
    fn scanner_balances_nested_delimiters_and_quoted_closes() {
        let nodes = parse_source(
            "🐈{{'key': \"}\"}['key']}",
            "case.md",
            SyntaxProfile::Unicode,
            8 * 1024,
            4_096,
            64,
        )
        .expect("valid syntax");
        assert!(matches!(
            &nodes[0],
            ParsedNode::Value { expression, .. }
                if expression == "{'key': \"}\"}['key']"
        ));
    }

    #[test]
    fn nested_references_follow_source_order() {
        let nodes = parse_source(
            "🐈{[text.System, env.USERNAME]}",
            "case.md",
            SyntaxProfile::Unicode,
            8 * 1024,
            4_096,
            64,
        )
        .expect("valid syntax");
        assert!(matches!(
            &nodes[0],
            ParsedNode::Value { references, .. }
                if references == &["text.System", "env.USERNAME"]
        ));
    }

    #[test]
    fn allocation_operators_are_rejected_outside_string_literals() {
        for expression in ["value + value", "value * 10", "value ~ value"] {
            let source = format!("🐈{{{expression}}}");
            let error = parse_source(
                &source,
                "case.md",
                SyntaxProfile::Unicode,
                8 * 1024,
                4_096,
                64,
            )
            .expect_err("amplifying operator");
            assert_eq!(error.code, DiagnosticCode::Expression);
        }
        parse_source(
            "🐈{\"+*~\"}",
            "case.md",
            SyntaxProfile::Unicode,
            8 * 1024,
            4_096,
            64,
        )
        .expect("operators inside a string are inert");
    }

    #[test]
    fn comments_preserve_line_endings_and_use_maximal_prefix_escaping() {
        let nodes = parse_fixture(concat!(
            "🐈🐈//line\n",
            "🐈//gone\r\n",
            "x🐈🐈/*literal🐈🐈*/y",
            "🐈/*outer 🐈/* inner 🐈*/",
            "z",
        ))
        .expect("comment syntax");

        assert_eq!(static_text(&nodes), "🐈//line\n\r\nx🐈/*literal🐈*/yz");
    }

    #[test]
    fn comments_are_opaque_to_structural_syntax() {
        let nodes = parse_fixture(concat!(
            "a🐈/*",
            "🐈!<missing.md>🐈{#if}🐈{#endif}🐈//not a line comment",
            "🐈*/b",
        ))
        .expect("opaque block comment");
        assert_eq!(static_text(&nodes), "ab");
    }

    #[test]
    fn include_modifiers_map_to_typed_policies() {
        let nodes = parse_fixture("🐈?<optional.md>🐈<standard.md>🐈!<required.md>")
            .expect("include policies");
        let policies: Vec<_> = nodes
            .iter()
            .map(|node| match node {
                ParsedNode::Include { policy, .. } => *policy,
                _ => panic!("expected include"),
            })
            .collect();
        assert_eq!(
            policies,
            [
                IncludePolicy::Optional,
                IncludePolicy::Standard,
                IncludePolicy::Required,
            ]
        );
    }

    #[test]
    fn parser_builds_ordered_conditional_arms_and_nested_bodies() {
        let nodes = parse_fixture(concat!(
            "🐈{ #if first }one",
            "🐈{#elif second}two🐈{#if nested}inner🐈{#endif}",
            "🐈{#else}three",
            "🐈{#endif}",
        ))
        .expect("conditional syntax");

        assert!(matches!(
            &nodes[0],
            ParsedNode::Conditional { arms, else_arm: Some(else_arm), .. }
                if arms.len() == 2
                    && arms[0].expression == "first"
                    && arms[1].expression == "second"
                    && matches!(arms[1].body[1], ParsedNode::Conditional { .. })
                    && static_text(&else_arm.body) == "three"
        ));
    }

    #[test]
    fn local_conditional_limits_report_the_marker_that_crosses_the_boundary() {
        let arms = "🐈{#if first}one🐈{#else}two🐈{#endif}";
        let error = parse_source(arms, "case.md", SyntaxProfile::Unicode, 8 * 1024, 1, 64)
            .expect_err("the else arm crosses the local arm limit");
        assert_eq!(error.code, DiagnosticCode::LimitConditionalArms);
        assert_eq!(
            error.source.expect("arm limit location").byte_offset,
            arms.find("🐈{#else}").expect("else marker"),
        );

        let depth = "🐈{#if first}🐈{#if second}nested🐈{#endif}🐈{#endif}";
        let error = parse_source(depth, "case.md", SyntaxProfile::Unicode, 8 * 1024, 4_096, 1)
            .expect_err("the nested if crosses the local depth limit");
        assert_eq!(error.code, DiagnosticCode::LimitConditionalDepth);
        assert_eq!(
            error.source.expect("depth limit location").byte_offset,
            depth
                .match_indices("🐈{#if")
                .nth(1)
                .expect("nested if marker")
                .0,
        );
    }

    #[test]
    fn malformed_controls_and_block_comments_are_syntax_errors() {
        for source in [
            "🐈{#elif value}",
            "🐈{#else}",
            "🐈{#endif}",
            "🐈{#if value}",
            "🐈{#if value}🐈{#else}🐈{#else}🐈{#endif}",
            "🐈{#if value}🐈{#else}🐈{#elif other}🐈{#endif}",
            "🐈{#unknown value}",
            "🐈{#if}",
            "🐈*/",
            "🐈/* unterminated",
        ] {
            let error = parse_fixture(source).expect_err(source);
            assert_eq!(error.code, DiagnosticCode::Syntax, "{source}");
        }
    }
}
