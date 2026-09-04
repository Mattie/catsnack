# Plan every conditional arm

catsnack freezes includes, source bytes, static references, and provenance from every conditional arm before rendering selects the first truthy arm. We chose deterministic authority review and repeatable rendering over lazy branch work, accepting that an unselected arm can fail planning or require filling/model authority and cost.

## References

- [ADR 0002: Freeze sources before rendering](0002-freeze-sources-before-rendering.md)
- [ADR 0008: Freeze target OS defines in the plan](0008-freeze-target-os-defines-in-the-plan.md)

<!-- 🐈{#raw} -->
