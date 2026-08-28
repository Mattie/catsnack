# Third-party notices

Catsnack's direct runtime components are pinned and reviewed before release.

| Component | Version | License | Role |
| --- | --- | --- | --- |
| [MiniJinja](https://github.com/mitsuhiko/minijinja/tree/0ca749f7ba507514fa6b052c74130ae6ae472e03) | 2.24.0 | Apache-2.0 | restricted expression evaluation |
| [`cap-std`](https://github.com/bytecodealliance/cap-std/tree/b7acf8e8807fe3fab991884d2208b7e03d35a409) | 4.0.3 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | capability-rooted filesystem access |
| [PyO3](https://github.com/PyO3/pyo3) | 0.29.2 | Apache-2.0 OR MIT | optional native Python binding |

Release archives include `THIRD_PARTY-LICENSES.html`, generated from the locked production dependency graph by cargo-about. CI rejects drift in that file. The checked-in `Cargo.lock` is the source of dependency versions, and cargo-dist also emits a CycloneDX SBOM.
