# Configuration

Load order:

1. `--config <PATH>`
2. project `.intentdiff.toml`, `.intentdiff.yaml`, `.intentdiff.yml`
3. built-in defaults

Canonical TOML:

```toml
version = 1

[display]
layout = "auto"
collapse_formatting = true
collapse_unchanged_moves = true
context = 3

[analysis]
ignore_comments = false
ignore_docs = false
generated_files = "summarize"
max_file_size = "2 MiB"

[moves]
cross_file = true
minimum_tokens = 8
minimum_similarity = 0.82
```
