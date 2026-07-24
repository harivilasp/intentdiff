# Threat model

Default trusted boundary: local repository contents are untrusted input.

Controls:

- no network access;
- no telemetry;
- no arbitrary project command execution;
- Git invoked without a shell;
- binary and large files summarized;
- HTML output escapes content;
- terminal renderer does not emit raw file content in v0.1 summaries.

Future formatter and AI adapters must require explicit configuration and record provenance.
