#!/usr/bin/env bash
# Gets a fresh working copy ready. aaw runs it each time a copy is made; running it again is safe.
set -euo pipefail
cd "$(dirname "$0")/.."

links="$HOME/.local/bin"
is_stand_in() { [ ! -L "$1" ] && grep -qs "^# A stand-in for Rust" "$1"; }

# Rust takes over 500 MB, and many who open a copy never use it. So in a sandbox it's installed the first time it's
# called. .aaw/rust-on-first-use does that. ~/.local/bin is already on the path there.
cargo="$(command -v cargo || echo "$links/cargo")"
if [ ! -x "$cargo" ] || is_stand_in "$cargo"; then
  if [ "$(uname -s)" != Linux ]; then
    echo "Rust is missing. Ask the owner to install it: this script only installs it in a sandbox." >&2
    exit 1
  fi
  mkdir -p "$links"
  # If the lock is taken, Rust is being installed right now, and the stand-ins are already there.
  exec 9>>"$HOME/.rust-install.lock"
  if flock -n 9 && { [ ! -x "$links/cargo" ] || is_stand_in "$links/cargo"; }; then
    for program in cargo-clippy cargo-fmt cargo-miri clippy-driver rls rust-analyzer rust-gdb rust-gdbgui rust-lldb rustc rustdoc rustfmt rustup cargo; do
      rm -f "$links/.new-$$" # one left by a call that was cut off may lead to the real cargo
      cp .aaw/rust-on-first-use "$links/.new-$$"
      chmod +x "$links/.new-$$"
      mv -fT "$links/.new-$$" "$links/$program"
    done
  fi
  exec 9>&-
  ready="Ready. Rust installs itself the first time it's used."
fi
npm ci --prefix app --ignore-scripts --no-audit --no-fund --loglevel=error
echo "${ready:-Ready.}"
