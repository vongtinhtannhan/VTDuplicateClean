# VT Duplicate Clean

A Rust desktop application for scanning and reviewing duplicate files.

## Build and run

Install the Rust toolchain, then run:

```powershell
cargo run --release
```

To build an optimized executable:

```powershell
cargo build --release
```

## Windows installer

Build the release executable, install Inno Setup 6, then compile
[`installer/vt_duplicate_clean.iss`](installer/vt_duplicate_clean.iss). The installer output is written to `dist/`.
