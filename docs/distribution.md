# Distribution

Primary install path:

```bash
cargo install intentdiff --locked
```

Secondary package-manager shims:

```bash
npm install -g intentdiff
python -m pip install intentdiff
```

The npm and PyPI packages are intentionally thin shims for v0.1. They install or delegate to the native Cargo binary. Native prebuilt binary packages should be added after GitHub release archives are automated.

Native GitHub release archives are built by `.github/workflows/release-binaries.yml` for:

- `x86_64-unknown-linux-gnu`
- `aarch64-apple-darwin`
- `x86_64-apple-darwin`
- `x86_64-pc-windows-msvc`

The v0.1 npm/PyPI shims still use Cargo by default. The next packaging step is to teach those shims to download and verify these release archives by platform.

Release order:

1. Publish Rust library crates.
2. Publish Rust CLI crate `intentdiff`.
3. Create GitHub release from the pushed tag.
4. Publish npm shim.
5. Publish PyPI shim.
6. Submit Homebrew/Scoop formulas after checksums exist.
