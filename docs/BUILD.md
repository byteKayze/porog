# Builds
Rust 1.85.1 exact local toolchain; lockfile from crates.io with checksums.

Linux x64: `RUSTFLAGS="-D warnings" cargo build --release --locked --offline` after `cargo fetch --locked`.

Linux cross-build to Windows x64 GNU target with matching official Rust std/rust-mingw component:
```sh
ROOT=$(rustc --print sysroot)
CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="$ROOT/lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld" \
RUSTFLAGS="-D warnings -C linker-flavor=ld.lld -C link-self-contained=yes" \
cargo build --release --target x86_64-pc-windows-gnu --locked --offline
```

Native Windows builds use standard Rust MSVC and optionally `RUSTFLAGS="-C target-feature=+crt-static"`. This archive's Windows GNU EXE has not been run on native Windows. SDK/Java must be installed separately, and no SDK tools are redistributed. Linux ELF is dynamically linked to glibc.
