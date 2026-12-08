# YubiKey Offline Signing Ceremony — 2026-12-08

Status: local two-key offline signing ceremony for the `0.8.0` candidate passed.
This is not a public release; the CI-input handoff and verified publish remain
pending.

## Environment

- Source: isolated checkout at commit `d3e1a7c`, tag `v0.8.0`; the main worktree
  was not committed or tagged.
- Primary: YubiKey 5C NFC, serial `40159573`; plugin slot `9c`, checksum slot
  `9d`; PIN and touch policies are always.
- Backup: YubiKey 5C NFC, serial `40159465`, offline; only its public key was
  published in the key set.
- Reader: `Yubico YubiKey OTP+FIDO+CCID 00 00` with the primary attached alone.
  Reader names change with enumeration; always check
  `yubico-piv-tool -a list-readers`.
- The primary PIN was rotated during the ceremony; the final signing run did
  not consume a PIN retry.

## Keys

- Plugin signing key: `sha256:83db5252c79e87f8381372bc1630ae86b4cd3f1153165c2b4a5ade3506e44d67`
  (primary slot `9c`).
- Backup plugin key: `sha256:757ee3c73d1fe5125619f15b85f2018a2501a3e7c48cbe8ddfbdeda93804e15c`
  (backup slot `9c`, offline).
- Checksum signing key: `sha256:6e69831a5f6842fb4518e3f31a68760185241d58ad3e480fdfec3d96fc00ea1c`
  (primary slot `9d`).
- `official.keys.json` contains both plugin keys; every package `.sig.key`
  names the primary key.

## Artifacts

```text
package digest      e35224eb729a5e439861db2b06ea7116fc74bd20c02fa77c401e77df48d38f54
tarball             0c014fca78aa490c85313a2ea617f39681fe05c8654266268ea49ae0a9df51e4
SBOM                6350c49a495565656971553c5635af7c2203f51c595b611e38ef16e493fc5755
release.pub.pem     8dd26f932b6c23a946038db5c3f6f548197ded42c74554af838782856b39af24
SHA256SUMS          b4b37cbbeb24e0d8d0ba0f64646876d83ec4a44d15df7276f927187b3aaf423a
SHA256SUMS.sig      5e5b36ed04336910b3bb9a09bc5fc4a93230f14ed59587178e783d17ea048ffa
```

## Verification

- `sha256sum -c SHA256SUMS`: OK for the tarball, SBOM, and checksum key.
- `openssl pkeyutl -verify` on `SHA256SUMS.sig` with `release.pub.pem`:
  Signature Verified Successfully.
- The plugin package signature verified with the primary plugin key; its
  `.sig.key` sidecar names `sha256:83db…`.
- `official.keys.json` IDs match the SHA-256 of each raw public key.
- A fresh `anvil-gateway -install-bundled` installed the official package with
  `publisher_key_id` `sha256:83db…`; the trust store held both official keys.
- `scripts/release-yubikey.sh --verify-only dist/anvil-0.8.0
  --expected-checksum-key-sha256 6e69831a…`: passed with plugin key `83db…` and
  checksum key `6e69…`.

## Handoff outcome

The tag build (`48075217443`) produced the CI inputs; the offline signer
consumed them, and `Release publish` verified provenance and the signed assets
before publishing [v0.8.0](https://github.com/GBLMX/Anvil/releases/tag/v0.8.0)
on 2026-12-08. The publish job's final cleanup step failed on `--cleanup-tag`
for the untagged offline draft; the release was already published and the draft
was deleted. The cleanup is fixed in `132cfbd`.

## Remaining

- Later releases still require the continuity/rotation rehearsal before the
  backup key is used for continuity.
