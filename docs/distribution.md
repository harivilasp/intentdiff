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

Release order:

1. Publish Rust library crates.
2. Publish Rust CLI crate `intentdiff`.
3. Create GitHub release from the pushed tag.
4. Publish npm shim.
5. Publish PyPI shim.
6. Submit Homebrew/Scoop formulas after checksums exist.
