#!/usr/bin/env bash
# Palette-first gate: widgets read semantic theme fields, not raw colors.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

allowed="crates/anvil-tui/src/motion.rs"
violations="$(
  rg -n \
    'Color::(Rgb|Indexed|Ansi|Black|Red|Green|Yellow|Blue|Magenta|Cyan|Gray|DarkGray|LightRed|LightGreen|LightYellow|LightBlue|LightMagenta|LightCyan|White)' \
    crates/anvil-tui/src --glob '*.rs' \
    | grep -v "^${allowed}:" \
    || true
)"
if [ -n "$violations" ]; then
  printf 'palette: raw colors belong in anvil-tui-theme; use semantic fields\n' >&2
  printf '%s\n' "$violations" >&2
  exit 1
fi
printf 'palette: ok\n'
