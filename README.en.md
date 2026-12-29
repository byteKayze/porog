# POROG / APK-FIT

Read-only, offline Android package upgrade preflight for developers and tech reviewers. The executable is named `apkfit`. Russian output is default; `--lang en` enables English.

See [Russian README](README.md) for all usage, limitations, and verification details. In brief:

```bash
apkfit inspect local.apk --aapt2 /path/aapt2 --apksigner /path/apksigner --api 34 --abi arm64-v8a --lang en
apkfit compare old.apk new.apk --aapt2 /path/aapt2 --apksigner /path/apksigner --api 34 --abi arm64-v8a --lang en --strict --out report.md
apkfit demo --lang en
```

Official AAPT2 badging declarations and apksigner verified SHA-256 certificate fingerprints. The input file SHA-256 hash is calculated before and after probes; this is not an atomic snapshot. No installation, no downloads, no device access, no malware verdict, no signature bypass. Differences in signing keys require lineage/rotation review; permissions comparison is declaration names only. A successful scoped check does not guarantee installation or runtime compatibility.

[Windows x64 EXE](https://github.com/byteKayze/porog/releases/download/v0.1.0/porog-windows-x64.exe) · [Linux x64](https://github.com/byteKayze/porog/releases/download/v0.1.0/porog-linux-x64) · [ZIPs & SHA-256](https://github.com/byteKayze/porog/releases/tag/v0.1.0). Replace the apkfit command name in examples with the downloaded filename.

Windows: supply `--apksigner-jar PATH --java PATH`, rather than the SDK batch script. AAPT2 must be an executable. Java and JAR must resolve to unambiguous local disk paths shorter than 260 UTF-16 units; ordinary spelling is identity-checked, unsupported paths are refused. Trusted tools only, explicit paths. SDK not included. Reports contain package and certificate metadata; review before sharing. Strict exits: 0 no known scoped blocks/reviews, 2 invalid input/I/O, 3 concrete package/API mismatch, 4 review/unknown.

Build: `cargo fetch --locked && cargo build --release --locked --offline`. Run Rust unit tests and Linux Python CLI suite; `tests/real_sdk_test.py` accepts official AAPT2/apksigner paths, and synthetic signed fixture APKs are included. Actual platform results, scope and nonclaims in [docs/QA.md](docs/QA.md).

Native [CI 52522908633](https://github.com/byteKayze/porog/actions/runs/52522908633) passed: 23 Rust tests Linux/macOS, 26 Windows; Linux 34 CLI +10 official SDK fixture checks, Windows 10 official AAPT2/Java-JAR fixture checks. Exact downloaded Linux binary independently passed 34/34. No actual phone installation.
