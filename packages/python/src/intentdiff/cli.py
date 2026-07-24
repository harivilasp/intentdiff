"""Console entry point for the intentdiff Rust CLI."""

from __future__ import annotations

import hashlib
import os
import platform
import shutil
import subprocess
import sys
import tarfile
import tempfile
import urllib.error
import urllib.request
import zipfile
from pathlib import Path

NATIVE_VERSION = os.environ.get("INTENTDIFF_VERSION", "0.1.0")
EXECUTABLE = "intentdiff.exe" if os.name == "nt" else "intentdiff"
RELEASE_BASE = f"https://github.com/harivilasp/intentdiff/releases/download/v{NATIVE_VERSION}"


def _target_triple() -> str | None:
    system = platform.system().lower()
    machine = platform.machine().lower()
    if system == "darwin" and machine in {"arm64", "aarch64"}:
        return "aarch64-apple-darwin"
    if system == "darwin" and machine in {"x86_64", "amd64"}:
        return "x86_64-apple-darwin"
    if system == "linux" and machine in {"x86_64", "amd64"}:
        return "x86_64-unknown-linux-gnu"
    if system == "windows" and machine in {"x86_64", "amd64"}:
        return "x86_64-pc-windows-msvc"
    return None


def _cache_dir() -> Path:
    if os.environ.get("XDG_CACHE_HOME"):
        return Path(os.environ["XDG_CACHE_HOME"]) / "intentdiff"
    if os.name == "nt" and os.environ.get("LOCALAPPDATA"):
        return Path(os.environ["LOCALAPPDATA"]) / "intentdiff" / "Cache"
    return Path.home() / ".cache" / "intentdiff"


def _cached_binary(target: str) -> Path:
    return _cache_dir() / "bin" / NATIVE_VERSION / target / EXECUTABLE


def _cargo_binary() -> Path:
    cargo_home = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo"))
    return cargo_home / "bin" / EXECUTABLE


def _archive_name(target: str) -> str:
    extension = "zip" if os.name == "nt" else "tar.gz"
    return f"intentdiff-v{NATIVE_VERSION}-{target}.{extension}"


def _download(url: str) -> bytes:
    request = urllib.request.Request(url, headers={"User-Agent": "intentdiff-pypi-installer"})
    with urllib.request.urlopen(request, timeout=30) as response:
        return response.read()


def _checksum_for(archive: str) -> str | None:
    try:
        data = _download(f"{RELEASE_BASE}/checksums.txt").decode("utf-8")
    except (OSError, urllib.error.URLError):
        return None
    for line in data.splitlines():
        parts = line.strip().split()
        if len(parts) == 2 and parts[1] == archive and len(parts[0]) == 64:
            return parts[0].lower()
    return None


def _verify_checksum(data: bytes, expected: str | None, archive: str) -> None:
    if expected is None:
        return
    actual = hashlib.sha256(data).hexdigest()
    if actual != expected:
        raise RuntimeError(f"checksum mismatch for {archive}: expected {expected}, got {actual}")


def _install_release_binary(target: str, destination: Path) -> None:
    archive = _archive_name(target)
    data = _download(f"{RELEASE_BASE}/{archive}")
    _verify_checksum(data, _checksum_for(archive), archive)
    with tempfile.TemporaryDirectory(prefix="intentdiff-") as temp:
        temp_path = Path(temp)
        archive_path = temp_path / archive
        archive_path.write_bytes(data)
        if archive.endswith(".zip"):
            with zipfile.ZipFile(archive_path) as zip_file:
                zip_file.extractall(temp_path)
        else:
            with tarfile.open(archive_path, "r:gz") as tar_file:
                for member in tar_file.getmembers():
                    target = (temp_path / member.name).resolve()
                    if not str(target).startswith(str(temp_path.resolve())):
                        raise RuntimeError(f"unsafe archive path: {member.name}")
                tar_file.extractall(temp_path)
        source = temp_path / EXECUTABLE
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(source, destination)
        destination.chmod(0o755)


def _candidate_binary() -> Path:
    override = os.environ.get("INTENTDIFF_BINARY")
    if override:
        return Path(override)

    target = _target_triple()
    if target is not None:
        binary = _cached_binary(target)
        if binary.exists():
            return binary
        try:
            _install_release_binary(target, binary)
            return binary
        except (OSError, RuntimeError, urllib.error.URLError) as error:
            print(f"intentdiff: native release install failed ({error}); falling back to Cargo.", file=sys.stderr)

    return _cargo_binary()


def main() -> int:
    binary = _candidate_binary()
    if not binary.exists():
        cargo = shutil.which("cargo")
        if cargo is None:
            print(
                "intentdiff PyPI package requires a GitHub release binary, Rust/Cargo, or INTENTDIFF_BINARY.",
                file=sys.stderr,
            )
            return 127
        install = subprocess.run([cargo, "install", "intentdiff", "--locked"], check=False)
        if install.returncode != 0:
            return install.returncode
    result = subprocess.run([str(binary), *sys.argv[1:]], check=False)
    return result.returncode
