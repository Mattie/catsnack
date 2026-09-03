use crate::{CatsnackError, DiagnosticCode};

/// Hard ceilings prevent library callers from selecting an effectively
/// unbounded invocation. Defaults remain intentionally much lower.
pub const MAX_SOURCE_BYTES_PER_FILE: usize = 64 * 1024 * 1024;
pub const MAX_TOTAL_UNIQUE_SOURCE_BYTES: usize = 256 * 1024 * 1024;
pub const MAX_INCLUDE_DEPTH: usize = 256;
pub const MAX_INCLUDE_EDGES: usize = 65_536;
pub const MAX_NAMED_ROOTS: usize = 256;
pub const MAX_VALUE_NODES: usize = 65_536;
pub const MAX_CONDITIONAL_ARMS: usize = 65_536;
pub const MAX_CONDITIONAL_DEPTH: usize = 256;
pub const MAX_EXPRESSION_BYTES: usize = 1024 * 1024;
pub const MAX_EXPRESSION_FUEL: u64 = 10_000_000;
pub const MAX_EXPRESSION_RECURSION: usize = 256;
pub const MAX_CONTEXT_JSON_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_EXPANDED_OUTPUT_BYTES: usize = 512 * 1024 * 1024;

/// Resource ceilings applied to one planning and rendering invocation.
#[derive(Clone, Debug)]
pub struct Limits {
    pub source_bytes_per_file: usize,
    pub total_unique_source_bytes: usize,
    pub include_depth: usize,
    pub include_edges: usize,
    pub named_roots: usize,
    pub value_nodes: usize,
    pub conditional_arms: usize,
    pub conditional_depth: usize,
    pub expression_bytes: usize,
    pub expression_fuel: u64,
    pub expression_recursion: usize,
    pub context_json_bytes: usize,
    pub expanded_output_bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            source_bytes_per_file: 4 * 1024 * 1024,
            total_unique_source_bytes: 16 * 1024 * 1024,
            include_depth: 32,
            include_edges: 1_024,
            named_roots: 32,
            value_nodes: 4_096,
            conditional_arms: 4_096,
            conditional_depth: 64,
            expression_bytes: 8 * 1024,
            expression_fuel: 10_000,
            expression_recursion: 64,
            context_json_bytes: 4 * 1024 * 1024,
            expanded_output_bytes: 32 * 1024 * 1024,
        }
    }
}

impl Limits {
    /// Validate every resource limit against its finite implementation range.
    pub fn validate(&self) -> Result<(), CatsnackError> {
        validate_usize(
            "source_bytes_per_file",
            self.source_bytes_per_file,
            MAX_SOURCE_BYTES_PER_FILE,
        )?;
        validate_usize(
            "total_unique_source_bytes",
            self.total_unique_source_bytes,
            MAX_TOTAL_UNIQUE_SOURCE_BYTES,
        )?;
        validate_usize("include_depth", self.include_depth, MAX_INCLUDE_DEPTH)?;
        validate_usize("include_edges", self.include_edges, MAX_INCLUDE_EDGES)?;
        validate_usize("named_roots", self.named_roots, MAX_NAMED_ROOTS)?;
        validate_usize("value_nodes", self.value_nodes, MAX_VALUE_NODES)?;
        validate_usize(
            "conditional_arms",
            self.conditional_arms,
            MAX_CONDITIONAL_ARMS,
        )?;
        validate_usize(
            "conditional_depth",
            self.conditional_depth,
            MAX_CONDITIONAL_DEPTH,
        )?;
        validate_usize(
            "expression_bytes",
            self.expression_bytes,
            MAX_EXPRESSION_BYTES,
        )?;
        if self.expression_fuel == 0 || self.expression_fuel > MAX_EXPRESSION_FUEL {
            return Err(limit_range_error("expression_fuel", MAX_EXPRESSION_FUEL));
        }
        validate_usize(
            "expression_recursion",
            self.expression_recursion,
            MAX_EXPRESSION_RECURSION,
        )?;
        validate_usize(
            "context_json_bytes",
            self.context_json_bytes,
            MAX_CONTEXT_JSON_BYTES,
        )?;
        validate_usize(
            "expanded_output_bytes",
            self.expanded_output_bytes,
            MAX_EXPANDED_OUTPUT_BYTES,
        )?;
        Ok(())
    }
}

pub(crate) fn checked_increment(
    current: usize,
    limit: usize,
    code: DiagnosticCode,
    label: &str,
) -> Result<usize, CatsnackError> {
    let next = current
        .checked_add(1)
        .ok_or_else(|| CatsnackError::new(code, format!("{label} counter overflowed")))?;
    if next > limit {
        Err(CatsnackError::new(
            code,
            format!("{label} exceed the limit of {limit}"),
        ))
    } else {
        Ok(next)
    }
}

fn validate_usize(name: &str, value: usize, maximum: usize) -> Result<(), CatsnackError> {
    if value == 0 || value > maximum {
        Err(limit_range_error(name, maximum))
    } else {
        Ok(())
    }
}

fn limit_range_error(name: &str, maximum: impl std::fmt::Display) -> CatsnackError {
    CatsnackError::new(
        DiagnosticCode::Context,
        format!("limit '{name}' must be between 1 and {maximum}"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_inside_the_hard_ceilings() {
        Limits::default().validate().expect("valid defaults");
    }

    #[test]
    fn zero_and_over_ceiling_values_are_rejected() {
        let limits = Limits {
            include_depth: 0,
            ..Limits::default()
        };
        assert_eq!(
            limits.validate().expect_err("zero must fail").code,
            DiagnosticCode::Context
        );

        let limits = Limits {
            expression_fuel: MAX_EXPRESSION_FUEL + 1,
            ..Limits::default()
        };
        assert!(
            limits
                .validate()
                .expect_err("over ceiling must fail")
                .message
                .contains("expression_fuel")
        );
    }

    #[test]
    fn every_hard_ceiling_accepts_its_boundary_and_rejects_boundary_plus_one() {
        Limits {
            source_bytes_per_file: MAX_SOURCE_BYTES_PER_FILE,
            total_unique_source_bytes: MAX_TOTAL_UNIQUE_SOURCE_BYTES,
            include_depth: MAX_INCLUDE_DEPTH,
            include_edges: MAX_INCLUDE_EDGES,
            named_roots: MAX_NAMED_ROOTS,
            value_nodes: MAX_VALUE_NODES,
            conditional_arms: MAX_CONDITIONAL_ARMS,
            conditional_depth: MAX_CONDITIONAL_DEPTH,
            expression_bytes: MAX_EXPRESSION_BYTES,
            expression_fuel: MAX_EXPRESSION_FUEL,
            expression_recursion: MAX_EXPRESSION_RECURSION,
            context_json_bytes: MAX_CONTEXT_JSON_BYTES,
            expanded_output_bytes: MAX_EXPANDED_OUTPUT_BYTES,
        }
        .validate()
        .expect("every exact hard ceiling is valid");

        let invalid = [
            Limits {
                source_bytes_per_file: MAX_SOURCE_BYTES_PER_FILE + 1,
                ..Limits::default()
            },
            Limits {
                total_unique_source_bytes: MAX_TOTAL_UNIQUE_SOURCE_BYTES + 1,
                ..Limits::default()
            },
            Limits {
                include_depth: MAX_INCLUDE_DEPTH + 1,
                ..Limits::default()
            },
            Limits {
                include_edges: MAX_INCLUDE_EDGES + 1,
                ..Limits::default()
            },
            Limits {
                named_roots: MAX_NAMED_ROOTS + 1,
                ..Limits::default()
            },
            Limits {
                value_nodes: MAX_VALUE_NODES + 1,
                ..Limits::default()
            },
            Limits {
                conditional_arms: MAX_CONDITIONAL_ARMS + 1,
                ..Limits::default()
            },
            Limits {
                conditional_depth: MAX_CONDITIONAL_DEPTH + 1,
                ..Limits::default()
            },
            Limits {
                expression_bytes: MAX_EXPRESSION_BYTES + 1,
                ..Limits::default()
            },
            Limits {
                expression_fuel: MAX_EXPRESSION_FUEL + 1,
                ..Limits::default()
            },
            Limits {
                expression_recursion: MAX_EXPRESSION_RECURSION + 1,
                ..Limits::default()
            },
            Limits {
                context_json_bytes: MAX_CONTEXT_JSON_BYTES + 1,
                ..Limits::default()
            },
            Limits {
                expanded_output_bytes: MAX_EXPANDED_OUTPUT_BYTES + 1,
                ..Limits::default()
            },
        ];
        for limits in invalid {
            assert!(limits.validate().is_err());
        }
    }
}
