#!/usr/bin/env bash
# Gets a fresh working copy ready. aaw runs it each time a copy is made; running it again is safe.
set -euo pipefail
cd "$(dirname "$0")/.."

if ! command -v cargo >/dev/null 2>&1; then
  if [ "$(uname -s)" != Linux ]; then
    echo "Rust is missing. Ask the owner to install it: this script only installs it in a sandbox." >&2
    exit 1
  fi
  if [ ! -x "$HOME/.cargo/bin/cargo" ]; then
    installer="$(mktemp -d)/rustup-init"
    curl -sSf --retry 3 "https://static.rust-lang.org/rustup/dist/$(uname -m)-unknown-linux-gnu/rustup-init" -o "$installer"
    chmod +x "$installer"
    "$installer" -y -q --no-modify-path --profile minimal -c clippy -c rustfmt
    rm -rf "$(dirname "$installer")"
  fi
  # ~/.local/bin is already on the path in aaw's sandboxes.
  mkdir -p "$HOME/.local/bin"
  ln -sf "$HOME/.cargo/bin/"* "$HOME/.local/bin/"
fi
npm ci --prefix app --ignore-scripts --no-audit --no-fund --loglevel=error
echo "Ready: $("$(command -v cargo || echo "$HOME/.local/bin/cargo")" --version)"
