# intentdiff

`intentdiff` is a structure-aware Git diff for code review. It helps developers see what actually changed by separating formatting noise, moved code, probable renames, import reorders, comment/doc edits, and meaningful edits.

This PyPI package provides the `intentdiff` command for Python users and AI coding agents that install tools with `pip`.

## Install

```bash
python -m pip install intentdiff
intentdiff --help
```

This package is an installer shim. On first run it tries to download the matching native binary from the GitHub release, verifies `checksums.txt` when present, caches it under the user cache directory, and then runs it.

If no native archive is available for the current platform, it falls back to:

```bash
cargo install intentdiff --locked
```

Requirements:

- Python 3.8+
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
intentdiff old.py new.py

# machine-readable output
intentdiff --format json

# CI-style check
intentdiff --check --meaningful-only
```

## What it classifies

`intentdiff` produces explicit change events such as:

- `formatting_only`
- `comment_only`
- `documentation_only`
- `import_reorder`
- `moved_unchanged`
- `moved_modified`
- `probable_rename`
- `literal_changed`
- `operator_changed`
- `control_flow_changed`
- `textual_change`
- `binary_change`
- `unknown`

Every classification includes confidence and evidence in JSON output. The tool does not casually claim runtime equivalence.

## Language support

v0.1 supports a focused initial set:

- Rust
- Python
- JavaScript
- TypeScript / TSX
- JSON
- YAML
- TOML
- Markdown

Malformed and unsupported files fall back to token or normalized textual comparison, so visible changes are retained.

## Privacy and safety

By default, the Rust CLI:

- makes no network requests;
- collects no telemetry;
- does not execute project code;
- does not run formatters or external tools automatically.

The PyPI shim may make a one-time GitHub release download or invoke Cargo to install the Rust binary. The core CLI remains local-first and does not make network requests during analysis.

## More information

- GitHub: https://github.com/harivilasp/intentdiff
- crates.io: https://crates.io/crates/intentdiff
- PyPI: https://pypi.org/project/intentdiff/

## Current limitation

This PyPI package is a shim in v0.1, not a wheel with bundled per-platform Rust binaries. The shim caches prebuilt GitHub release binaries when available and falls back to Cargo.
