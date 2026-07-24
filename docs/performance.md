# Performance

Initial targets:

- `intentdiff --help` startup under 75 ms on a modern laptop.
- Formatting-only 1,000-line file diff under 150 ms.
- 100 medium source files under 2 seconds.
- Memory under 250 MB for normal repository comparisons.

Run benchmarks:

```bash
cargo bench -p intentdiff-core
```

Do not quote benchmark numbers until measured in the target environment.
