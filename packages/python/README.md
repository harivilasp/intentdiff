# intentdiff PyPI package

This package provides the `intentdiff` command for Python users.

It is a lightweight shim. On first run it uses Cargo to install the native Rust CLI:

```bash
python -m pip install intentdiff
intentdiff --help
```

Set `INTENTDIFF_BINARY=/path/to/intentdiff` to use a preinstalled binary.
