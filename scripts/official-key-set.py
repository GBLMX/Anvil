#!/usr/bin/env python3
"""Write official.keys.json for a signed package directory.

Reads the signing key from official.pub and optionally adds a backup key from
ANVIL_OFFICIAL_BACKUP_PUB (32-byte hex). Key IDs are sha256 over the raw key.
"""

from __future__ import annotations

import hashlib
import json
import os
import sys
import tempfile


def read_key(path: str) -> bytes:
    try:
        with open(path, encoding="utf-8") as file:
            raw = bytes.fromhex(file.read().strip())
    except (OSError, ValueError) as error:
        raise SystemExit(f"{path}: {error}") from error
    if len(raw) != 32:
        raise SystemExit(f"{path}: public key must be 32 bytes")
    return raw


def entry(name: str, raw: bytes) -> dict[str, str]:
    return {
        "name": name,
        "key_id": "sha256:" + hashlib.sha256(raw).hexdigest(),
        "public_key": raw.hex(),
    }


def main() -> None:
    if len(sys.argv) != 2:
        raise SystemExit("usage: official-key-set.py <packages-dir>")
    directory = sys.argv[1]
    primary = read_key(os.path.join(directory, "official.pub"))
    keys = [entry("primary", primary)]
    backup_path = os.environ.get("ANVIL_OFFICIAL_BACKUP_PUB")
    if backup_path:
        backup = read_key(backup_path)
        if backup == primary:
            raise SystemExit("backup key must differ from the signing key")
        keys.append(entry("backup", backup))
    payload = {"version": 1, "keys": keys}
    target = os.path.join(directory, "official.keys.json")
    handle, temporary = tempfile.mkstemp(dir=directory, prefix=".official-keys-")
    try:
        with os.fdopen(handle, "w", encoding="utf-8") as file:
            json.dump(payload, file, indent=2)
            file.write("\n")
        os.chmod(temporary, 0o644)
        os.replace(temporary, target)
    finally:
        if os.path.exists(temporary):
            os.unlink(temporary)
    print(f"official key set: {target}")


if __name__ == "__main__":
    main()
