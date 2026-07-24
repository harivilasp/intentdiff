# Agent integration snippets

Copy one of these into project-level instruction files for AI coding agents.

## AGENTS.md / Codex

```md
## Change review

After making code changes, run:

```bash
intentdiff --meaningful-only
```

Use the result to summarize formatting-only edits, moved code, probable renames,
import reorders, and meaningful edits. If structured output is needed, run:

```bash
intentdiff --format json
```

Do not claim runtime behavioral equivalence from `formatting_only` or syntax-level
classifications.
```

## CLAUDE.md

```md
Before finalizing changes, use `intentdiff --meaningful-only` to separate
formatting noise from meaningful edits. Prefer `intentdiff --format json` for
structured summaries. Do not say "no behavioral change" unless separately
verified.
```

## Cursor rules

```md
When summarizing a coding change, run `intentdiff --meaningful-only` if available.
Use its classifications to distinguish:

- formatting-only changes
- moved code
- probable renames
- import reorders
- meaningful edits
- unknown changes

Never treat formatting-only as proof of runtime equivalence.
```

## CI

```yaml
- name: Install intentdiff
  run: cargo install intentdiff --locked

- name: Check meaningful diff
  run: intentdiff --check --meaningful-only
```
