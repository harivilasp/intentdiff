"""Console entry point for the intentdiff Rust CLI."""

from __future__ import annotations

import os
import shutil
import subprocess
import sys
from pathlib import Path


def _candidate_binary() -> Path:
    override = os.environ.get("INTENTDIFF_BINARY")
    if override:
        return Path(override)
    cargo_home = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo"))
    executable = "intentdiff.exe" if os.name == "nt" else "intentdiff"
    return cargo_home / "bin" / executable


def main() -> int:
    binary = _candidate_binary()
    if not binary.exists():
        cargo = shutil.which("cargo")
        if cargo is None:
            print(
                "intentdiff PyPI shim requires Rust/Cargo or INTENTDIFF_BINARY pointing at a native binary.",
                file=sys.stderr,
            )
            return 127
        install = subprocess.run([cargo, "install", "intentdiff", "--locked"], check=False)
        if install.returncode != 0:
            return install.returncode
    result = subprocess.run([str(binary), *sys.argv[1:]], check=False)
    return result.returncode
