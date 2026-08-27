use crate::{CatsnackError, DiagnosticCode, SourceLocation};
use minijinja::{Environment, UndefinedBehavior};

/// Catsnack's one active marker profile for an invocation.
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
        span: SourceSpan,
    },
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
) -> Result<Vec<ParsedNode>, CatsnackError> {
    let prefix = profile.prefix();
    let mut nodes = Vec::new();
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
        let Some(opener) = text[cursor..].chars().next() else {
            continue;
        };
        if opener != '{' && opener != '<' {
            continue;
        }

        push_literal(&mut nodes, text, literal_start, run_start);
        let pairs = run_count / 2;
        let active_start = run_start + pairs * 2 * prefix.len();
        if pairs > 0 {
            nodes.push(ParsedNode::Escaped {
                text: prefix.repeat(pairs),
                span: SourceSpan {
                    start: run_start,
                    end: run_start + pairs * 2 * prefix.len(),
                },
            });
        }

        cursor += opener.len_utf8();
        if run_count % 2 == 0 {
            nodes.push(ParsedNode::Escaped {
                text: opener.to_string(),
                span: SourceSpan {
                    start: cursor - opener.len_utf8(),
                    end: cursor,
                },
            });
            literal_start = cursor;
            continue;
        }

        if opener == '{' {
            let close = find_value_close(text, cursor)
                .map_err(|(offset, message)| syntax_error(path, text, offset, message))?;
            let expression = &text[cursor..close];
            if expression.trim().is_empty() {
                return Err(syntax_error(
                    path,
                    text,
                    cursor,
                    "value expression cannot be empty",
                ));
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
                .at(location(path, text, cursor)));
            }
            validate_expression_policy(path, text, cursor, expression)?;
            let environment = expression_environment(10_000, 64);
            let compiled = environment
                .compile_expression(expression)
                .map_err(|error| {
                    CatsnackError::new(DiagnosticCode::Expression, error.to_string())
                        .at(location(path, text, cursor))
                })?;
            let mut references: Vec<_> = compiled.undeclared_variables(true).into_iter().collect();
            references.sort_by(|left, right| {
                expression
                    .find(left)
                    .unwrap_or(usize::MAX)
                    .cmp(&expression.find(right).unwrap_or(usize::MAX))
                    .then_with(|| left.cmp(right))
            });
            references.dedup();
            nodes.push(ParsedNode::Value {
                expression: expression.to_owned(),
                references,
                span: SourceSpan {
                    start: active_start,
                    end: close + 1,
                },
            });
            cursor = close + 1;
            literal_start = cursor;
        } else {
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
            nodes.push(ParsedNode::Include {
                spec: spec.to_owned(),
                span: SourceSpan {
                    start: active_start,
                    end: close + 1,
                },
            });
            cursor = close + 1;
            literal_start = cursor;
        }
    }

    push_literal(&mut nodes, text, literal_start, text.len());
    Ok(nodes)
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
                        "operator '{character}' is unavailable in Catsnack 0.1 because it can amplify allocations"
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

fn push_literal(nodes: &mut Vec<ParsedNode>, text: &str, start: usize, end: usize) {
    if start < end {
        nodes.push(ParsedNode::Literal {
            text: text[start..end].to_owned(),
            span: SourceSpan { start, end },
        });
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
    fn scanner_applies_maximal_prefix_runs() {
        let nodes = parse_source(
            "🐈{name}|🐈🐈{name}|🐈🐈🐈{name}|🐈🐈🐈🐈{name}",
            "case.md",
            SyntaxProfile::Unicode,
            8 * 1024,
        )
        .expect("valid syntax");

        let kinds: Vec<_> = nodes
            .iter()
            .map(|node| match node {
                ParsedNode::Literal { text, .. } => format!("literal:{text}"),
                ParsedNode::Escaped { text, .. } => format!("escaped:{text}"),
                ParsedNode::Value { expression, .. } => format!("value:{expression}"),
                ParsedNode::Include { spec, .. } => format!("include:{spec}"),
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
            let error = parse_source(&source, "case.md", SyntaxProfile::Unicode, 8 * 1024)
                .expect_err("amplifying operator");
            assert_eq!(error.code, DiagnosticCode::Expression);
        }
        parse_source("🐈{\"+*~\"}", "case.md", SyntaxProfile::Unicode, 8 * 1024)
            .expect("operators inside a string are inert");
    }
}
