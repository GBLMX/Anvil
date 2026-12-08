# YubiKey Backup Provisioning — 2026-12-08

Status: backup device provisioned; PIN, PUK, and management key are rotated. The
management key is stored on the device and protected by PIN, so the device can
be stored offline. The official key set and signing key IDs are implemented, and
the local two-key offline signing ceremony passed 2026-12-08; CI-input handoff
and verified publish remain pending. This record does not authorize a public
release.

## Device

- Primary: YubiKey 5C NFC, serial `40159573`; slot keys match ADR-0069 (read
  2026-12-08).
- Backup: YubiKey 5C NFC, serial `40159465`, firmware 5.8.0.
- Role: offline backup for continuity and rotation
  ([ADR-0034](../../adr/0034-release-signing-authority.md)); not used for
  routine signing.
- The 0.7.0 single-device exception
  ([ADR-0069](../../adr/0069-single-yubikey-0-7-0-exception.md)) is historical;
  the two-device rule now applies.

## Credentials

- PIN and PUK: rotated 2026-12-08; values are held by the maintainer and are
  not recorded here.
- PUK retries: 2/3 remaining as observed 2026-12-08.
- Management key: rotated 2026-12-08; stored on the YubiKey, protected by PIN
  (AES192, no external key to store).

## Keys

Both keys were generated on the device; no private key was exported or written
to disk. The key ID is `sha256:` plus the SHA-256 of the raw 32-byte Ed25519
public key (ADR-0034 §4).

| Slot | Purpose | Algorithm | PIN policy | Touch policy | Key ID |
|---|---|---|---|---|---|
| `9c` | Official plugin signing (backup) | Ed25519 | always | always | `sha256:757ee3c73d1fe5125619f15b85f2018a2501a3e7c48cbe8ddfbdeda93804e15c` |
| `9d` | Release checksum signing (backup) | Ed25519 | always | always | `sha256:04521e8a04a34d550c2b1235eb2183b1f7e692325691abd616ee912210a3a779` |

Both keys are distinct from each other and from the provisioned primary:

| Purpose | Primary (ADR-0034 key ID) | Backup (this record) |
|---|---|---|
| Plugin `9c` | `sha256:83db5252c79e87f8381372bc1630ae86b4cd3f1153165c2b4a5ade3506e44d67` | `sha256:757ee3c73d1fe5125619f15b85f2018a2501a3e7c48cbe8ddfbdeda93804e15c` |
| Checksum `9d` | `sha256:6e69831a5f6842fb4518e3f31a68760185241d58ad3e480fdfec3d96fc00ea1c` | `sha256:04521e8a04a34d550c2b1235eb2183b1f7e692325691abd616ee912210a3a779` |

ADR-0069 records the primary's raw public keys (`f941…` plugin, `3055…`
checksum) with a `sha256:` label; the IDs above are the SHA-256 of those raw
keys.

## Verification

- `ykman piv keys info 9c` / `9d`: `Origin: GENERATED`, `Algorithm: ED25519`,
  `PIN required for use: ALWAYS`, `Touch required for use: ALWAYS`.
- `yubico-piv-tool -a read-public-key` output for both slots is byte-identical
  to the public keys returned by `ykman piv keys generate`.
- `ykman piv info` reports the management key algorithm as AES192 and states
  that it is stored on the YubiKey, protected by PIN.
- Primary `40159573` was read live on 2026-12-08: its raw slot keys equal
  ADR-0069's `f941…`/`3055…` values and `dist/anvil-0.7.0/release.pub.pem`.

Provisioning commands, with the then-default management key omitted:

```sh
ykman piv keys generate -m <management-key> -a ed25519 \
  --pin-policy always --touch-policy always 9c /tmp/anvil-backup-plugin.pub.pem
ykman piv keys generate -m <management-key> -a ed25519 \
  --pin-policy always --touch-policy always 9d /tmp/anvil-backup-checksum.pub.pem
```

## Remaining release work

- Wire the CI build → offline sign → verified publish handoff and verify build
  provenance (ADR-0034).
- Rehearse the continuity/rotation path; the backup key is not a routine signing
  key.
