# How it works

Pipeline:

```text
Git/file acquisition
  -> binary and size checks
  -> language detection
  -> raw textual diff metrics
  -> lexical normalization
  -> tokenization and parser recovery checks
  -> entity extraction
  -> move and rename matching
  -> classification
  -> terminal/JSON/SARIF/HTML rendering
```

All renderers consume the same `DiffReport`. ANSI formatting never appears in core models.

The v0.1 engine includes deterministic heuristics for:

- stable JSON object-key normalization;
- normalized-line movement detection;
- cross-file moved entity detection;
- probable rename scoring;
- numeric and string literal change hints.
