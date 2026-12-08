# Third-party notices

catsnack's direct runtime components are pinned and reviewed before release.

| Component | Version | License | Role |
| --- | --- | --- | --- |
| [MiniJinja](https://github.com/mitsuhiko/minijinja/tree/0ca749f7ba507514fa6b052c74130ae6ae472e03) | 2.24.0 | Apache-2.0 | restricted expression evaluation |
| [`cap-std`](https://github.com/bytecodealliance/cap-std/tree/b7acf8e8807fe3fab991884d2208b7e03d35a409) | 4.0.3 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | capability-rooted filesystem access |
| [Jiff](https://github.com/BurntSushi/jiff/tree/cc6b064d0e412a4553030d4ac324d392e1f3b283) | 1.1.0 | Unlicense OR MIT | UTC telemetry timestamps |
| [`file-rotate`](https://github.com/kstrafe/file-rotate/tree/75c50b6f41b9a44656aaff9e381dc3dc244cd46b) | 0.9.0 | MIT | bounded telemetry log rotation |
| [`fs2`](https://github.com/danburkert/fs2-rs/tree/e1d4843b7c19e3ce1ecbae92255223de31b36d3b) | 0.4.3 | Apache-2.0 OR MIT | cross-process telemetry file locking |
| [PyO3](https://github.com/PyO3/pyo3) | 0.29.2 | Apache-2.0 OR MIT | optional native Python binding |
| [`toml`](https://github.com/toml-rs/toml/tree/beee9fe5a93347722335e1b99a693f3216986132) | 1.1.4 | Apache-2.0 OR MIT | local CLI configuration parsing |

Python wheels include `THIRD_PARTY-LICENSES.html`, generated from the locked
production dependency graph by cargo-about. CI rejects drift in that file. The
checked-in `Cargo.lock` is the source of dependency versions for Git installs
and wheel builds.

<!-- 🐈{#raw} -->
