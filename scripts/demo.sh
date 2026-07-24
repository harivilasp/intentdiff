#!/usr/bin/env bash
set -euo pipefail

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

git init "$tmp" >/dev/null
git -C "$tmp" config user.email demo@example.com
git -C "$tmp" config user.name Demo
mkdir -p "$tmp/src"
cat > "$tmp/src/auth.rs" <<'EOF'
pub fn validate_token(token: &str) -> bool {
    let timeout = 5;
    token.len() > timeout
}
EOF
git -C "$tmp" add .
git -C "$tmp" commit -m init >/dev/null
cat > "$tmp/src/auth.rs" <<'EOF'

EOF
cat > "$tmp/src/token.rs" <<'EOF'
pub fn validate_token(
    result: &str,
) -> bool {
    let timeout = 10;
    result.len() > timeout
}
EOF
cargo run --quiet --manifest-path "$(dirname "$0")/../Cargo.toml" -- "$tmp/src/auth.rs" "$tmp/src/token.rs"
