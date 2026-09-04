# catsnack 0.1 Git installation readiness

## Implemented

- one unpublished `catsnack` Cargo package with a reusable library target and
  a CLI target enabled by the default `cli` feature;
- an unpublished `catsnack-python` wrapper that reuses the Rust library with
  default features disabled;
- locked installation from the GitHub source tree, including documented
  moving-branch, forced-update, and commit-pinned commands;
- isolated installed-command CI jobs for Linux, macOS, and Windows;
- ABI3 Python-wheel matrices with installation tests, checksums, notices, and
  GitHub Actions artifacts.

All workspace packages use `publish = false`. catsnack 0.1 does not publish a
crate, native archive, installer, SBOM, attestation, or signed binary.
Chatsnack 0.8.1 has been verified locally against the real adapter; hosted
contract testing remains pending until that version is published.

## Local evidence

- `cargo test --workspace --locked`;
- `cargo check -p catsnack --no-default-features --lib --locked`;
- `cargo check -p catsnack --all-features --bin catsnack --locked`;
- `cargo install --path crates/catsnack --locked --root <temporary-root>`
  followed by command invocation from that root's `bin` directory;
- a public-shaped Git repository install of the exact current commit;
- the Python binding's shared-corpus and adapter suites.

## Gates before advertising the Git command

1. Create the public `Mattie/catsnack` repository with `main` as its default
   branch and push the reviewed workspace.
2. Require hosted CI to install the exact pushed SHA through the public GitHub
   URL and invoke `catsnack` from a fresh step.
3. Require the installed command to pass G6 plus the G1 rendering and G3
   authority companion smokes on supported hosted platforms.
4. Require every Python wheel to pass installation and shared-corpus tests;
   after Chatsnack 0.8.1 is published, the Ubuntu x64 leg must also install that
   exact version and pass the real resolver contract, while unavailable platform
   fixtures remain explicit recorded skips.
5. Confirm the crate-local `LICENSE.md` is byte-identical to the repository
   license and the generated third-party notices match the locked graph.

Crates.io publication is a later, explicit decision. That work starts with a
fresh package inspection and does not inherit authorization from this Git-only
installation phase.
