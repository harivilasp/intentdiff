#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_dir="$(cd "$script_dir/.." && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

git init "$tmp" >/dev/null
git -C "$tmp" config user.email demo@example.com
git -C "$tmp" config user.name Demo

mkdir -p "$tmp/src"
cat > "$tmp/src/auth.rs" <<'RS'
use crate::token::Token;
use std::time::Duration;

pub fn validate_token(token: &str) -> bool {
    let timeout = 5;
    token.len() > timeout
}

pub fn untouched() -> bool {
    true
}
RS

git -C "$tmp" add .
git -C "$tmp" commit -m init >/dev/null

cat > "$tmp/src/auth.rs" <<'RS'
use std::time::Duration;
use crate::token::Token;

pub fn untouched(
) -> bool {
    true
}
RS

cat > "$tmp/src/token.rs" <<'RS'
pub fn validate_token(
    result: &str,
) -> bool {
    let timeout = 10;
    result.len() > timeout
}
RS

(
  cd "$tmp"
  cargo run --quiet --manifest-path "$repo_dir/Cargo.toml" -- --meaningful-only
)
