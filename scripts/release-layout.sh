#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
out="${1:-"$root/dist/anvil"}"
go_toolchain="${GOTOOLCHAIN:-go1.27.5}"

cd "$root"

target_dir="${CARGO_TARGET_DIR:-"$root/target"}"
if [[ "$target_dir" != /* ]]; then
  target_dir="$root/$target_dir"
fi

install -d "$out/bin" "$out/share/anvil/official/plugins"

# Release layouts include every documented language pack and official module.
cargo build --release -p anvil-distro-standard --features full \
  -p anvil-ctl -p anvil-mcp -p anvil-plugin-host
GOTOOLCHAIN="$go_toolchain" go build -trimpath -buildvcs=false -ldflags='-s -w' -o "$out/bin/anvil-gateway" ./go/cmd/anvil-gateway
GOTOOLCHAIN="$go_toolchain" go build -trimpath -buildvcs=false -ldflags='-s -w' -o "$out/bin/anvil-exec-runner" ./go/cmd/anvil-exec-runner

install -m 0755 \
  "$target_dir/release/anvil" \
  "$target_dir/release/anvil-ctl" \
  "$target_dir/release/anvil-mcp" \
  "$target_dir/release/anvil-plugin-host" \
  "$out/bin/"
"$out/bin/anvil" settings schema >"$out/share/anvil/settings.schema.json"
"$out/bin/anvil" settings languages-schema >"$out/share/anvil/languages.schema.json"
cp -R plugins/official/. "$out/share/anvil/official/plugins/"
install -d \
  "$out/share/applications" \
  "$out/share/icons/hicolor/scalable/apps" \
  "$out/share/icons/hicolor/256x256/apps"
install -m 0644 \
  resources/desktop/com.github.GBLMX.Anvil.desktop \
  "$out/share/applications/"
install -m 0644 \
  resources/icons/com.github.GBLMX.Anvil.svg \
  "$out/share/icons/hicolor/scalable/apps/"
install -m 0644 \
  resources/icons/com.github.GBLMX.Anvil.png \
  "$out/share/icons/hicolor/256x256/apps/"
install -m 0755 scripts/install-layout.sh "$out/install.sh"
install -m 0755 scripts/uninstall-layout.sh "$out/uninstall.sh"

if [[ -n "${ANVIL_PLUGIN_SIGNING_KEY:-}" ]]; then
  for plugin in "$root"/plugins/official/*; do
    [[ -d "$plugin" ]] || continue
    scripts/package-official-plugin.sh \
      "$plugin" \
      "$ANVIL_PLUGIN_SIGNING_KEY" \
      "$out/share/anvil/packages"
  done
  python3 scripts/official-key-set.py "$out/share/anvil/packages"
fi

printf 'release layout: %s\n' "$out"
