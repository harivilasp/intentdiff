# intentdiff

`intentdiff` is a structure-aware Git diff that separates formatting, movement, refactoring, and meaningful edits.

It is local-first: no network, no telemetry, no formatter execution, and no AI dependency by default.

## Example

```text
$ intentdiff main...HEAD

Summary
  5 files changed
  1 meaningful edits
  2 formatting-only changes
  1 unchanged code moves
  1 import reorders

Review first
  Medium  src/auth.rs:81
        numeric literal set changed

Files
  src/auth.rs
    ~ LiteralChanged (Medium, 0.70)
      numeric literal set changed
    ≈ remaining edits are formatting-only

  src/token.rs
    ↪ MovedUnchanged (High, 0.90)
      entity moved from src/auth.rs to src/token.rs
```

The tool intentionally says “No syntax-level change detected” rather than “no behavioral change”. Syntax-level equivalence does not prove runtime equivalence.

## Installation

From this repository:

```bash
cargo install --path crates/intentdiff-cli
```

For development:

```bash
cargo build --workspace
cargo test --workspace
```

## Five-minute quick start

```bash
intentdiff
intentdiff --staged
intentdiff main...HEAD
intentdiff HEAD~1 HEAD
intentdiff old.py new.py
intentdiff dir-a/ dir-b/
intentdiff --meaningful-only
intentdiff --show-noise
intentdiff --format json
intentdiff --format sarif
intentdiff --format html > report.html
```

## Supported languages

| Language | Text | Tokens | Entity extraction | Normalization | Refactor classification |
|---|---:|---:|---:|---:|---:|
| Rust | yes | yes | functions/structs/enums/impls | yes | heuristic |
| Python | yes | yes | functions/classes | yes | heuristic |
| JavaScript | yes | yes | functions/classes | yes | heuristic |
| TypeScript / TSX | yes | yes | functions/classes | yes | heuristic |
| JSON | yes | yes | value-level fallback | yes | limited |
| YAML | yes | yes | text-level | yes | limited |
| TOML | yes | yes | text-level | yes | limited |
| Markdown | yes | yes | headings | yes | limited |

Malformed and unsupported files fall back to token or normalized textual comparison. Changes are never silently omitted because parsing failed.

## Git integration

The CLI supports:

```bash
intentdiff
intentdiff --staged
intentdiff --cached
intentdiff <commit>
intentdiff <commit>..<commit>
intentdiff <commit>...<commit>
intentdiff --merge-base main HEAD
```

Example external diff configuration:

```ini
[diff]
    external = intentdiff
```

Use Git-native modes only where your workflow has been tested. v0.1 uses Git subprocesses with argv, not shell interpolation.

## Classifications

The report model includes formatting-only, comment-only, import reorder, moved unchanged, moved modified, probable rename, structural/review hints, textual change, binary change, generated-file change, and unknown.

Every classification carries confidence and evidence. Use `--explain-hidden` to inspect collapsed noise.

## Why use intentdiff instead of a normal diff?

Most diff tools optimize for displaying changed text. `intentdiff` optimizes for review intent: it tells you which changed text is likely noise, which code moved, which identifiers probably changed names, and which edits deserve attention first.

| Need | Git diff / whitespace flags | Delta / diff-so-fancy | Difftastic | intentdiff |
|---|---|---|---|---|
| Pretty terminal hunks | basic | excellent | good | good |
| Ignore whitespace | yes | display-focused | syntax-aware | yes, with evidence |
| Explicit `formatting_only` classification | no | no | not primary output | yes |
| Cross-file move events | limited | no | limited | yes, heuristic |
| Probable rename events | no | no | limited | yes, heuristic |
| Import-reorder classification | no | no | syntax-dependent | yes, conservative |
| Deterministic JSON for CI/tools | no | no | limited | yes |
| SARIF/HTML from same model | no | no | no | yes |
| “Review first” summary | no | no | no | yes |

The tradeoff: v0.1 is conservative and heuristic. It would rather say “behavioral significance unknown” than overclaim semantic equivalence.

## Configuration

Project config is loaded from `.intentdiff.toml`, `.intentdiff.yaml`, or `.intentdiff.yml` found in the current directory or parents.

```bash
intentdiff config init > .intentdiff.toml
intentdiff config validate .intentdiff.toml
intentdiff config show
```

Unknown fields are rejected by default.

## JSON and CI

```bash
intentdiff --format json
intentdiff --print-schema
intentdiff --check --meaningful-only
```

JSON ordering is deterministic. `--check` exits `1` when meaningful changes are found.

## Limitations

v0.1 is a complete deterministic vertical slice, not a proof engine. It does not claim runtime behavioral equivalence. Parser support is heuristic rather than full tree-sitter AST matching in this repository state. Formatter verification and AI explanation are architecture/documentation-only until explicitly implemented behind safe adapters.

## Comparison with existing tools

See [docs/competitive-analysis.md](docs/competitive-analysis.md). The intended differentiator is explicit review-oriented classification and deterministic machine-readable evidence, not syntax highlighting.

## Roadmap

1. Replace heuristic entity extraction with pinned tree-sitter grammars.
2. Add formatter verification adapters.
3. Expand move matching to statement/subtree granularity.
4. Add lockfile semantic summaries.
5. Publish release packaging after name conflict resolution.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

Licensed under either MIT or Apache-2.0, at your option.
