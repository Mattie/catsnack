---
status: proposed
---

# Consider source-local Catspec versioning

catsnack has not accepted Catspec versioning. We are preserving a candidate design in which an optional source declaration pins that source's grammar and rendering semantics, unpinned included sources inherit their including source's effective version, and explicit declarations can create version islands within one deterministically planned include tree. This could support gradual migration and reuse of pinned older sources, but it also changes parsed-source identity, provenance, compatibility policy, and the testing burden, so the design remains open pending concrete use cases and resolution of the linked questions.

## References

- [Catspec versioning design notes](../reference/catspec-versioning-design-notes.md)
- [ADR 0001: Use one rare-prefix syntax profile](0001-use-one-rare-prefix-profile.md)
- [ADR 0002: Freeze sources before rendering](0002-freeze-sources-before-rendering.md)
- [ADR 0005: Reserve cat-prefixed structural syntax](0005-reserve-cat-prefixed-structural-syntax.md)

<!-- 🐈{#raw} -->
