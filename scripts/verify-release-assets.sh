#!/usr/bin/env bash
# Verify offline-signed release assets against the CI build inputs.
set -euo pipefail

fail() {
  echo "verify-release-assets: $*" >&2
  exit 1
}

if [[ $# -ne 5 ]]; then
  echo "usage: $0 <build-inputs-dir> <signed-dir> <tag> <checksum-key-sha256> <plugin-key-sha256>" >&2
  exit 2
fi

inputs="$1"
signed="$2"
tag="$3"
checksum_key="$(printf '%s' "$4" | tr '[:upper:]' '[:lower:]')"
plugin_key="$(printf '%s' "$5" | tr '[:upper:]' '[:lower:]')"
checksum_key="${checksum_key#sha256:}"
plugin_key="${plugin_key#sha256:}"

[[ "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+([-+][0-9A-Za-z.-]+)?$ ]] || fail "invalid tag: $tag"
[[ "$checksum_key" =~ ^[0-9a-f]{64}$ ]] || fail "invalid checksum key id: $checksum_key"
[[ "$plugin_key" =~ ^[0-9a-f]{64}$ ]] || fail "invalid plugin key id: $plugin_key"
version="${tag#v}"

input_archive="$inputs/anvil-$version-linux-x86_64-inputs.tar.gz"
input_sums="$inputs/anvil-$version-inputs.sha256"
signed_archive="$signed/anvil-$version-linux-x86_64.tar.gz"
signed_sbom="$signed/anvil-$version.sbom.spdx.json"
signed_inputs="$signed/anvil-$version-inputs.sha256"
signed_sums="$signed/SHA256SUMS"
signed_sig="$signed/SHA256SUMS.sig"
signed_pub="$signed/release.pub.pem"

for file in \
  "$input_archive" "$input_sums" \
  "$signed_archive" "$signed_sbom" "$signed_inputs" \
  "$signed_sums" "$signed_sig" "$signed_pub"; do
  [[ -f "$file" ]] || fail "missing $file"
done

(cd "$inputs" && sha256sum -c "anvil-$version-inputs.sha256") >/dev/null ||
  fail "CI input checksum mismatch"
(cd "$signed" && sha256sum -c SHA256SUMS) >/dev/null ||
  fail "signed checksum mismatch"
openssl pkeyutl -verify -pubin -inkey "$signed_pub" -rawin \
  -in "$signed_sums" -sigfile "$signed_sig" >/dev/null ||
  fail "checksum signature invalid"

actual_checksum="$(openssl pkey -pubin -in "$signed_pub" -outform DER |
  tail -c 32 | sha256sum | awk '{print $1}')"
[[ "$actual_checksum" == "$checksum_key" ]] ||
  fail "checksum key id $actual_checksum != $checksum_key"
cmp -s "$signed_inputs" "$input_sums" ||
  fail "signed input checksum file differs from the CI build inputs"

tmp="$(mktemp -d)"
cleanup() {
  chmod -R u+rwX "$tmp" 2>/dev/null || true
  rm -rf "$tmp"
}
trap cleanup EXIT

mkdir -p "$tmp/inputs" "$tmp/signed"
tar -xzf "$input_archive" -C "$tmp/inputs"
tar -xzf "$signed_archive" -C "$tmp/signed"
diff -r --exclude=packages "$tmp/inputs" "$tmp/signed" >/dev/null ||
  fail "signed layout differs from the CI build inputs outside packages"

packages="$tmp/signed/share/anvil/packages"
key_set="$packages/official.keys.json"
[[ -f "$key_set" ]] || fail "missing official key set"
compgen -G "$packages/*.anvil-plugin" >/dev/null || fail "no signed packages"

plugin_raw="$(python3 - "$key_set" "$plugin_key" <<'PY'
import hashlib
import json
import sys

path, expected = sys.argv[1], sys.argv[2]
data = json.load(open(path, encoding="utf-8"))
if data.get("version") != 1:
    raise SystemExit("unsupported official key set version")
keys = {}
for key in data.get("keys", []):
    raw = bytes.fromhex(key["public_key"])
    if len(raw) != 32:
        raise SystemExit(f"key {key.get('name')}: public key is not 32 bytes")
    key_id = "sha256:" + hashlib.sha256(raw).hexdigest()
    if key["key_id"] != key_id:
        raise SystemExit(f"key {key.get('name')}: key_id does not match public key")
    if key_id in keys:
        raise SystemExit(f"duplicate key id {key_id}")
    keys[key_id] = raw
wanted = "sha256:" + expected
if wanted not in keys:
    raise SystemExit(f"expected plugin key {wanted} is not in the key set")
print(keys[wanted].hex())
PY
)" || fail "official key set validation failed"

python3 - "$plugin_raw" "$tmp/plugin.der" <<'PY'
import sys

raw = bytes.fromhex(sys.argv[1])
prefix = bytes.fromhex("302a300506032b6570032100")
open(sys.argv[2], "wb").write(prefix + raw)
PY

for archive in "$packages"/*.anvil-plugin; do
  sidecar="$archive.sig.key"
  [[ -f "$sidecar" ]] || fail "missing signing key id for $(basename "$archive")"
  actual="$(tr -d '[:space:]' < "$sidecar")"
  [[ "$actual" == "sha256:$plugin_key" ]] ||
    fail "$(basename "$archive") signed by $actual, expected sha256:$plugin_key"
  sha256sum "$archive" | awk '{print $1}' |
    python3 -c 'import binascii, sys; sys.stdout.buffer.write(binascii.unhexlify(sys.stdin.read().strip()))' \
      > "$tmp/digest.bin"
  openssl pkeyutl -verify -pubin -inkey "$tmp/plugin.der" -keyform DER \
    -rawin -in "$tmp/digest.bin" -sigfile "$archive.sig" >/dev/null ||
    fail "signature invalid for $(basename "$archive")"
done

python3 - "$signed_sbom" <<'PY'
import json
import sys

data = json.load(open(sys.argv[1], encoding="utf-8"))
if not data.get("spdxVersion"):
    raise SystemExit("invalid SBOM")
PY

echo "verify-release-assets: ok ($tag, plugin $plugin_key, checksum $checksum_key)"
