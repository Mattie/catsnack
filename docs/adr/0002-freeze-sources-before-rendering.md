# Freeze sources before rendering

Catsnack resolves the recursive include tree and freezes source bytes, identities, include resolutions, static references, and limits in an immutable plan before evaluating values. This requires eager planning for every active include, and it gives rendering deterministic inputs, stable provenance, and no filesystem authority of its own.
