#!/usr/bin/env bash
set -euo pipefail

expected="0.8.0"
actual="$(python3 scripts/workspace-version.py)"

if [[ "$actual" != "$expected" ]]; then
  echo "workspace version is $actual; expected release version is $expected" >&2
  echo "update scripts/check-frozen-version.sh and release docs" >&2
  echo "in the same commit as the intentional version bump" >&2
  exit 1
fi
