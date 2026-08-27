//! Broad guard for Catsnack's primary collision-avoidance invariant.

use catsnack_core::{FileRoot, Limits, Planner, SyntaxProfile, render};
use proptest::prelude::*;
use serde_json::json;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn bom_free_ascii_without_the_active_prefix_is_byte_identical(
        source in proptest::string::string_regex("[ -~\\r\\n]{0,512}").expect("valid generator")
    ) {
        let temp = tempfile::tempdir().expect("temporary root");
        let plan = Planner::new(
            FileRoot::entry(temp.path()).expect("entry root"),
            [],
            SyntaxProfile::Unicode,
            Limits::default(),
        )
        .expect("planner")
        .plan_bytes(source.as_bytes())
        .expect("inert plan");

        let rendered = render(&plan, &json!({})).expect("inert render");
        prop_assert_eq!(rendered.text.as_bytes(), source.as_bytes());
    }
}
