#!/usr/bin/env python3
"""Print the workspace version and verify internal dependency pins."""

from __future__ import annotations

import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def main() -> int:
    with (ROOT / "Cargo.toml").open("rb") as file:
        workspace = tomllib.load(file)["workspace"]
    version = workspace["package"]["version"]
    mismatches = [
        f"{name}: {spec.get('version')!r} != {version!r}"
        for name, spec in workspace.get("dependencies", {}).items()
        if isinstance(spec, dict)
        and "path" in spec
        and spec.get("version") != version
    ]
    if mismatches:
        print(
            "workspace dependency version pins do not match "
            f"workspace version {version!r}:",
            file=sys.stderr,
        )
        for mismatch in mismatches:
            print(f"  {mismatch}", file=sys.stderr)
        return 1
    print(version)
    return 0


if __name__ == "__main__":
    sys.exit(main())
