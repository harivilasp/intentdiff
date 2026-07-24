# intentdiff

`intentdiff` is a structure-aware Git diff for code review. It helps you see what actually changed by separating formatting noise, moved code, probable renames, import reorders, comment/doc edits, and meaningful edits.

This npm package provides the `intentdiff` command for JavaScript/TypeScript developers who prefer npm-based installation.

## Install

```bash
npm install -g intentdiff
intentdiff --help
```

This package is an installer shim. On first run it tries to download the matching native binary from the GitHub release, verifies `checksums.txt` when present, caches it under the user cache directory, and then runs it.

If no native archive is available for the current platform, it falls back to:

```bash
cargo install intentdiff --locked
```

Requirements:

- Node.js 18+
- Rust/Cargo available on `PATH` only when a prebuilt release binary is unavailable
- Or `INTENTDIFF_BINARY` pointing to a preinstalled native binary

If you already installed the native binary:

```bash
INTENTDIFF_BINARY=/path/to/intentdiff intentdiff --help
```

## Quick start

```bash
# unstaged Git changes
intentdiff

# staged changes
intentdiff --staged

# compare revisions
intentdiff main...HEAD
intentdiff HEAD~1 HEAD

# direct file comparison
intentdiff old.ts new.ts

# machine-readable output
intentdiff --format json

# CI-style check
intentdiff --check --meaningful-only
```

## Why use it?

Normal diffs show changed text. `intentdiff` tries to classify review intent:

- `formatting_only`
- `comment_only`
- `import_reorder`
- `moved_unchanged`
- `moved_modified`
- `probable_rename`
- `literal_changed`
- `operator_changed`
- `textual_change`
- `binary_change`
- `unknown`

It intentionally avoids unsafe claims like “no behavioral change” unless a future verification subsystem proves that under explicit assumptions.

## Example

```text
No meaningful syntax-level changes detected.

Summary
  3 files changed
  0 meaningful edits
  2 formatting-only changes
  1 unchanged code moves

Run with --show-noise to inspect formatting changes.
```

## Language support

v0.1 focuses on a practical vertical slice:

- Rust
- Python
- JavaScript
- TypeScript / TSX
- JSON
- YAML
- TOML
- Markdown

Unsupported or malformed files fall back to token or normalized textual comparison. Changes are not silently dropped because parsing failed.

## Privacy and safety

By default, `intentdiff`:

- makes no network requests;
- collects no telemetry;
- does not execute project code;
- does not run formatters or external tools automatically.

The npm shim may make a one-time GitHub release download or invoke Cargo to install the Rust binary. The core CLI remains local-first and does not make network requests during analysis.

## More information

- GitHub: https://github.com/harivilasp/intentdiff
- crates.io: https://crates.io/crates/intentdiff
- npm: https://www.npmjs.com/package/intentdiff

## Current limitation

This npm package is a shim in v0.1, not a package with bundled per-platform binaries. The shim caches prebuilt GitHub release binaries when available and falls back to Cargo.
