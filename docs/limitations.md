# Limitations

- v0.1 parser support is deterministic heuristic extraction, not full tree-sitter AST equivalence.
- Runtime behavioral equivalence is never claimed.
- Formatter verification is designed but disabled/not implemented.
- AI explanation architecture is documented but not shipped as a network feature.
- Non-UTF-8 paths are handled lossy in this vertical slice.
- Cross-file move detection is strongest for extracted entities with stable signatures.
