# Freeze target OS defines in the plan

catsnack owns an immutable `os` expression object with exactly `windows`, `linux`, and `macos` booleans. The target defaults to the executable's compiled platform, callers can deliberately cross-render a supported target through each planning API, and unsupported Rust targets make all three booleans false. The selected target is frozen into the plan so repeated rendering cannot drift with caller context or process environment; a top-level caller `os` key therefore fails with `E_CONTEXT`.

We chose target booleans over process-derived strings so platform branches remain simple, typed, deterministic, and available without environment authority. We accept reserving the top-level `os` name and retaining eager planning of every platform arm: cross-platform catsnack sources reduce rendered model-context tokens, while unselected includes and fillings can still require planning authority or authorized cost.

## References

- [ADR 0002: Freeze sources before rendering](0002-freeze-sources-before-rendering.md)
- [ADR 0006: Plan every conditional arm](0006-plan-every-conditional-arm.md)

<!-- 🐈{#raw} -->
