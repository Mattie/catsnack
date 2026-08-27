/// Resource ceilings applied to one planning and rendering invocation.
#[derive(Clone, Debug)]
pub struct Limits {
    pub source_bytes_per_file: usize,
    pub total_unique_source_bytes: usize,
    pub include_depth: usize,
    pub include_edges: usize,
    pub named_roots: usize,
    pub value_nodes: usize,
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
            expression_bytes: 8 * 1024,
            expression_fuel: 10_000,
            expression_recursion: 64,
            context_json_bytes: 4 * 1024 * 1024,
            expanded_output_bytes: 32 * 1024 * 1024,
        }
    }
}
