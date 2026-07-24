# Contributing

Run before sending changes:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo doc --workspace --all-features --no-deps
```

Keep classifications conservative. Do not claim runtime behavioral equivalence unless a documented verification subsystem proves it under explicit assumptions.
