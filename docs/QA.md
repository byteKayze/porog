# Проверка POROG 0.1.0

Среда: Linux x86-64, официальный Rust 1.85.1, SDK Build Tools 36.0.0, Android platform 36. Архивы SDK проверены по опубликованным метаданным репозитория Google. Java локально. SHA-256 — RustCrypto sha2 0.10.9 с lockfile. Не использовались пользовательские APK или подключённый Android.

| Проверка | Реальный результат |
|---|---|
| Rust unit | 23/23 |
| Native Linux CLI subprocesses | 34/34 на финальном бинарнике |
| Official SDK AAPT2 + apksigner synthetic fixtures | 10/10 на финальном бинарнике |
| Official SDK AAPT2 + Java apksigner.jar (Linux) | 10/10 на финальном бинарнике |
| Linux/Windows builds with warnings denied | PASS / cross-build PASS |
| Windows PE inspection | PE32+ x86-64; system DLL imports only, no VC runtime external dependency |
| Inkscape SVG render visually checked | PASS |

Five tiny APK files: old/new with same signer (minSdk 23→35 / CAMERA added), different signer (review lineage), different application ID (block for update), deliberately modified test fixture (cannot verify). All were authored from minimal no-code manifests using AAPT2 and ephemeral, newly generated RSA **test-only** keys; exact APK fixture SHA-256 in `tests/fixtures/SHA256SUMS`. Test credentials/private key files were deleted after generating fixtures; never install fixture APKs. Reproducer `tests/generate_fixtures.sh` creates a fresh set with new certs, non-identical hashes and equivalent semantics, and requires a **new output directory**. No real APKs modified.

Fake SDK tests cover shell-free absolute paths including Cyrillic, spaces, ampersand, fixed argv, duplicate/malformed fields, non-UTF8, stdout/stderr caps, timeout, inherited pipes, signature errors, redacted raw stderr, no overwrite, nonregular input, invalid profile/timeout, input SHA-256, same-size mutation preserving mtime detected by pre/post hash.

Native Windows execution, macOS execution, GitHub CI, actual install/real device compatibility NOT tested here. Windows binary cross-compiled under official Rust GNU target, inspected structurally only. Native GitHub CI workflow is provided as source; after publication check its actual status.

Source proof:
```bash
cargo fetch --locked
cargo test --locked --offline
cargo build --release --locked --offline
python3 tests/cli_test.py target/release/apkfit
python3 tests/real_sdk_test.py target/release/apkfit /sdk/build-tools/36.0.0/aapt2 /sdk/build-tools/36.0.0/apksigner
```

## Native release 0.1.0

Historical candidate results above are superseded by [CI 52522908633](https://github.com/byteKayze/porog/actions/runs/52522908633) at exact tag commit `be2e0a37e4070402139332799269a79dd7e95724`. Linux/macOS 23 Rust tests, Windows 26; actual official Android SDK 36.0.0 fixture checks 10/10 both Linux and Windows; Linux subprocess CLI 34/34, independently rechecked on exact downloaded release binary. Windows path issue reproduced against actual Java: verbatim executable/JAR paths failed, ordinary paths verified both original synthetic APK signatures; fixed canonical-identity-checked path adaptation. APK path unchanged. Windows SHA-256 `a8500649abe914e5c0c31e41399a39a37238a929a61f2f7b7c2fa07d3ec0ff9d`, Linux SHA-256 `88e7bbecebede2bfb8ace64c26133d741840da54800d30a00766ae5a5b328c28`; all four public payloads verified anonymously. No physical phone or install test.
