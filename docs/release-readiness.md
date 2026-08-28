# Catsnack 0.1 release readiness

## Implemented

- versioned Unicode and ASCII marker profiles, doubled-prefix literals,
  restricted scalar values, recursive capability-rooted includes, stable
  diagnostics, immutable planning, and ordered provenance events;
- native CLI authority boundaries for roots, environment names, typed context,
  finite configurable limits, stdin, checks, and atomic output;
- ABI3 Python planning/rendering through the same Rust core and the shared byte
  corpus;
- lazy Chatsnack adapter using the public static-reference resolver, explicit
  value precedence, chat denial by default, bounded transitive resolution, and
  frozen primitive context;
- native archives and Python-wheel matrices for x64/ARM64 Linux, Intel/Apple
  macOS, and x64 Windows, plus checksums, notices, SBOMs, and hosted artifact
  attestations.

## Local evidence

- `cargo test --workspace --locked`;
- `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`;
- `RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --locked`;
- `cargo audit --deny warnings` and `cargo deny check`;
- byte-identical regeneration of `THIRD_PARTY-LICENSES.html`;
- release-mode Windows x64 native archive and ABI3 wheel builds;
- the Python binding's complete shared-corpus run, adapter authority tests, and
  an integration run against the local Chatsnack public resolver;
- successful `dist plan` with every declared native artifact.

## Gates before publication

1. Run the checked-in CI and release workflows on their hosted Linux, macOS,
   and Windows runners. Local Windows evidence does not establish the other
   platforms.
2. Require every native archive and Python wheel to pass its unpacked smoke and
   shared-corpus tests. Treat an unavailable platform fixture as an explicit
   recorded skip, never an implicit pass.
3. Release a Chatsnack 0.8 build containing `resolve_fillings_a()` before
   advertising or testing `pip install catsnack[chatsnack]` from public indexes.
4. Inspect the release manifest, per-artifact SHA-256 files, SBOMs, generated
   license bundle, and GitHub attestations before moving a prerelease to stable.
5. Reserve and verify public package/repository names immediately before the
   first publication. The local implementation does not claim those names.

No release tag, GitHub release, crate upload, Python-index upload, or
package-manager publication is performed by the implementation work itself.
