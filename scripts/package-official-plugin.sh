#!/usr/bin/env bash
set -euo pipefail
piv_args=()
if [[ -n "${ANVIL_PIV_READER:-}" ]]; then
  piv_args=(-r "$ANVIL_PIV_READER")
fi

if [[ $# -ne 3 ]]; then
  echo "usage: $0 <plugin-dir> <ed25519-private-key.pem|piv:SLOT> <output-dir>" >&2
  exit 2
fi

plugin_dir="$1"
signing_key="$2"
out_dir="$3"
manifest="$plugin_dir/plugin.json"

[[ -f "$manifest" ]] || {
  echo "missing manifest: $manifest" >&2
  exit 2
}
if [[ "$signing_key" == piv:* ]]; then
  piv_slot="${signing_key#piv:}"
  [[ "$piv_slot" =~ ^[0-9a-fA-F]{2}$ ]] || {
    echo "invalid PIV slot: $piv_slot" >&2
    exit 2
  }
  piv_tool="${YUBICO_PIV_TOOL:-yubico-piv-tool}"
  command -v "$piv_tool" >/dev/null 2>&1 || {
    echo "missing YubiKey PIV tool: $piv_tool" >&2
    exit 2
  }
else
  [[ -f "$signing_key" ]] || {
    echo "missing signing key: $signing_key" >&2
    exit 2
  }
fi

id="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["id"])' "$manifest")"
version="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["version"])' "$manifest")"
[[ -n "$id" && -n "$version" ]] || {
  echo "manifest must declare id and version" >&2
  exit 2
}

mkdir -p "$out_dir"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

archive="$out_dir/$id-$version.anvil-plugin"
signature="$archive.sig"
public_key="$out_dir/official.pub"

tar \
  --sort=name \
  --mtime='@0' \
  --owner=0 \
  --group=0 \
  --numeric-owner \
  -czf "$archive" \
  -C "$plugin_dir" .

digest_hex="$(sha256sum "$archive" | awk '{print $1}')"
printf '%s\n' "$digest_hex" > "$archive.sha256"
python3 -c 'import binascii,sys; sys.stdout.buffer.write(binascii.unhexlify(sys.argv[1]))' \
  "$digest_hex" > "$tmp/digest.bin"

if [[ "$signing_key" == piv:* ]]; then
  "$piv_tool" "${piv_args[@]}" -a verify-pin --sign -s "$piv_slot" -A ED25519 \
    -i "$tmp/digest.bin" -o "$signature"
  "$piv_tool" "${piv_args[@]}" -a read-public-key -s "$piv_slot" -o "$tmp/public.pem"
  openssl pkey -pubin -in "$tmp/public.pem" -pubout -outform DER -out "$tmp/public.der"
else
  openssl pkeyutl -sign -inkey "$signing_key" -rawin -in "$tmp/digest.bin" -out "$signature"
  openssl pkey -in "$signing_key" -pubout -outform DER -out "$tmp/public.der"
fi
tail -c 32 "$tmp/public.der" | od -An -v -tx1 | tr -d ' \n' > "$public_key"
printf '\n' >> "$public_key"

key_id="$(python3 - "$public_key" <<'PY'
import hashlib, sys
raw = bytes.fromhex(open(sys.argv[1], encoding="utf-8").read().strip())
print(hashlib.sha256(raw).hexdigest())
PY
)"
printf 'sha256:%s\n' "$key_id" > "$signature.key"

printf 'archive=%s\nsignature=%s\nsigning_key_id=sha256:%s\npublic_key=%s\n' \
  "$archive" "$signature" "$key_id" "$public_key"
