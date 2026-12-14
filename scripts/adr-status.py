#!/usr/bin/env python3
"""Report and check ADR status against the canonical index.

Default output is a Markdown table. `--json` emits one machine-readable
object. `--check` verifies index/SUMMARY coverage, decision-class agreement,
supersession links, and owner/review metadata; implementation drift is an
error unless listed in IMPLEMENTATION_DRIFT_ALLOWLIST, and overdue reviews are
warnings.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from datetime import date
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ADR_DIR = ROOT / "docs/src/adr"
INDEX = ADR_DIR / "index.md"
SUMMARY = ROOT / "docs/src/SUMMARY.md"

ADR_FILE = re.compile(r"^(\d{4})-.+\.md$")
INDEX_ROW = re.compile(
    r"^\|\s*\[(\d{4})\]\(([^)]+)\)\s*\|\s*(.*?)\s*\|\s*(.*?)\s*\|$",
    re.MULTILINE,
)
SUMMARY_ROW = re.compile(r"^\s*[-*]\s+\[ADR-(\d{4}):[^\]]*\]\(([^)]+)\)", re.MULTILINE)
TITLE = re.compile(r"^# ADR-(\d{4}):\s*(.*)$", re.MULTILINE)
ADR_REF = re.compile(r"ADR-(\d{4})")

DECISION_MAP = {
    "proposed": "proposed",
    "planned": "proposed",
    "future": "proposed",
    "accepted": "accepted",
    "partially": "accepted",
    "implemented": "accepted",
    "landed": "accepted",
    "active": "accepted",
    "current": "accepted",
    "in progress": "accepted",
    "closed": "accepted",
    "complete": "accepted",
    "done": "accepted",
    "deferred": "accepted",
    "superseded": "superseded",
    "deprecated": "deprecated",
    "withdrawn": "withdrawn",
    "rejected": "rejected",
    "historical": "historical",
}
DECISION_PHRASES = tuple(sorted(DECISION_MAP, key=len, reverse=True))
IMPLEMENTATION_WORDS = ("implemented", "landed", "complete", "done", "closed")
PENDING_WORDS = ("pending", "not implemented")
REQUIRED_METADATA_FROM = 86
IMPLEMENTATION_DRIFT_ALLOWLIST: frozenset[str] = frozenset()


def read(path: Path) -> str:
    return path.read_text(encoding="utf-8")


def field(lines: list[str], name: str) -> str:
    prefix = f"- {name}:"
    for index, line in enumerate(lines):
        if line.startswith("## "):
            break
        if not line.startswith(prefix):
            continue
        value = [line.split(":", 1)[1].strip()]
        for continuation in lines[index + 1 :]:
            if (
                continuation.startswith(("## ", "- "))
                or not continuation.strip()
            ):
                break
            value.append(continuation.strip())
        return " ".join(" ".join(value).split())
    return ""


def decision_class(status: str) -> tuple[str, bool]:
    """Return the primary decision class and whether supersession is partial."""
    text = status.strip().lower()
    if text.startswith("superseded"):
        if text.startswith("superseded for"):
            return "accepted", True
        return "superseded", False
    for phrase in DECISION_PHRASES:
        if text.startswith(phrase):
            return DECISION_MAP[phrase], False
    for phrase in DECISION_PHRASES:
        if re.search(rf"\b{re.escape(phrase)}\b", text):
            return DECISION_MAP[phrase], False
    return "unknown", False


def implementation_class(status: str) -> str:
    text = status.strip().lower()
    implemented = any(word in text for word in IMPLEMENTATION_WORDS)
    pending = any(word in text for word in PENDING_WORDS)
    deferred = "deferred" in text
    partial = "partially" in text or re.search(r"\bpartial\b", text)
    for_implementation = "for implementation" in text
    if partial or (implemented and (pending or deferred)):
        return "partial"
    if pending:
        return "pending"
    if deferred:
        return "deferred"
    if for_implementation and not implemented:
        return "pending"
    if "planned" in text:
        return "planned"
    if implemented:
        return "implemented"
    return "unspecified"


def refs(text: str) -> list[str]:
    return sorted(set(ADR_REF.findall(text)))


def parse() -> tuple[dict[str, dict], dict[str, dict], dict[str, str], list[str]]:
    adrs: dict[str, dict] = {}
    errors: list[str] = []
    for path in sorted(ADR_DIR.glob("[0-9][0-9][0-9][0-9]-*.md")):
        match = ADR_FILE.match(path.name)
        if not match:
            errors.append(f"{path.relative_to(ROOT)}: invalid ADR file name")
            continue
        number = match.group(1)
        text = read(path)
        lines = text.splitlines()
        title_match = TITLE.search(text)
        title = title_match.group(2).strip() if title_match else ""
        status = field(lines, "Status")
        if not status:
            errors.append(f"{path.relative_to(ROOT)}: missing Status")
        if not field(lines, "Date"):
            errors.append(f"{path.relative_to(ROOT)}: missing Date")
        decision, partial_supersession = decision_class(status)
        implementation = implementation_class(status)
        adrs[number] = {
            "number": number,
            "file": path.name,
            "title": title,
            "status": status,
            "decision": decision,
            "partial_supersession": partial_supersession,
            "implementation": implementation,
            "version": field(lines, "Version"),
            "date": field(lines, "Date"),
            "supersedes": field(lines, "Supersedes"),
            "superseded_by": field(lines, "Superseded by"),
            "owner": field(lines, "Owner"),
            "review_after": field(lines, "Review after"),
        }

    index: dict[str, dict] = {}
    for row in INDEX_ROW.finditer(read(INDEX)):
        number, target, decision, status = row.groups()
        index[number] = {
            "file": target,
            "decision": decision,
            "status": status,
            "decision_class": decision_class(status)[0],
            "implementation": implementation_class(status),
        }

    summary: dict[str, str] = {}
    for match in SUMMARY_ROW.finditer(read(SUMMARY)):
        summary[match.group(1)] = match.group(2)

    return adrs, index, summary, errors


def check(
    adrs: dict[str, dict],
    index: dict[str, dict],
    summary: dict[str, str],
    errors: list[str],
) -> tuple[list[str], list[str]]:
    warnings: list[str] = []
    errors = list(errors)

    for number in sorted(set(adrs) - set(index)):
        errors.append(f"ADR-{number}: missing from docs/src/adr/index.md")
    for number in sorted(set(index) - set(adrs)):
        errors.append(f"ADR-{number}: index row has no ADR file")
    for number in sorted(set(adrs) - set(summary)):
        errors.append(f"ADR-{number}: missing from docs/src/SUMMARY.md")
    for number in sorted(set(summary) - set(adrs)):
        errors.append(f"ADR-{number}: SUMMARY entry has no ADR file")

    for number, adr in adrs.items():
        if adr["decision"] == "unknown" and adr["status"]:
            warnings.append(f"ADR-{number}: unrecognized Status {adr['status']!r}")
        owner = adr["owner"]
        review = adr["review_after"]
        missing = [
            name
            for name, value in (("Owner", owner), ("Review after", review))
            if not value
        ]
        if missing and (int(number) >= REQUIRED_METADATA_FROM or owner or review):
            warnings.append(f"ADR-{number}: missing {' and '.join(missing)}")
        if review:
            try:
                review_date = date.fromisoformat(review)
            except ValueError:
                errors.append(f"ADR-{number}: invalid Review after {review!r}")
            else:
                if adr["date"]:
                    try:
                        adr_date = date.fromisoformat(adr["date"])
                    except ValueError:
                        errors.append(f"ADR-{number}: invalid Date {adr['date']!r}")
                    else:
                        if review_date < adr_date:
                            errors.append(
                                f"ADR-{number}: Review after {review} precedes "
                                f"Date {adr['date']}"
                            )
                if review_date < date.today():
                    warnings.append(f"ADR-{number}: review due {review}")
        row = index.get(number)
        if row is None:
            continue
        if row["file"] != adr["file"]:
            errors.append(
                f"ADR-{number}: index links {row['file']}, expected {adr['file']}"
            )
        if row["decision_class"] != adr["decision"]:
            errors.append(
                f"ADR-{number}: decision mismatch: "
                f"file={adr['decision']!r} index={row['decision_class']!r}"
            )
        if (
            adr["implementation"] != row["implementation"]
            and "unspecified" not in {adr["implementation"], row["implementation"]}
        ):
            message = (
                f"ADR-{number}: implementation drift: "
                f"file={adr['implementation']} index={row['implementation']}"
            )
            if number in IMPLEMENTATION_DRIFT_ALLOWLIST:
                warnings.append(message)
            else:
                errors.append(message)

        field_refs = refs(adr["superseded_by"])
        mentions_superseded_by = "superseded by" in adr["status"].lower()
        index_mentions_superseded_by = "superseded by" in row["status"].lower()
        if (mentions_superseded_by or index_mentions_superseded_by) and not field_refs:
            errors.append(
                f"ADR-{number}: status/index names a superseding ADR but "
                f"- Superseded by: is empty"
            )
        for target in field_refs:
            if target not in adrs:
                errors.append(f"ADR-{number}: Superseded by ADR-{target} does not exist")

    return errors, warnings


def table(adrs: dict[str, dict], index: dict[str, dict], summary: dict[str, str]) -> str:
    lines = [
        "| ADR | Decision | File status | Index status | Implementation | Owner | Review after | Supersession | Drift |",
        "|---|---|---|---|---|---|---|---|---|",
    ]
    for number in sorted(adrs):
        adr = adrs[number]
        row = index.get(number, {})
        drift: list[str] = []
        if row and row["decision_class"] != adr["decision"]:
            drift.append("decision")
        if (
            row
            and adr["implementation"] != row["implementation"]
            and "unspecified" not in {adr["implementation"], row["implementation"]}
        ):
            drift.append("implementation")
        if "superseded by" in adr["status"].lower() and not refs(adr["superseded_by"]):
            drift.append("superseded-by")
        if number not in summary:
            drift.append("summary")
        if int(number) >= REQUIRED_METADATA_FROM and (
            not adr["owner"] or not adr["review_after"]
        ):
            drift.append("metadata")
        supersession = adr["superseded_by"] or (
            "partial" if adr["partial_supersession"] else ""
        )
        if not supersession:
            supersession = "-"
        status = adr["status"].replace("|", "\\|")
        index_status = row.get("status", "").replace("|", "\\|")
        supersession = supersession.replace("|", "\\|")
        lines.append(
            f"| {number} | {adr['decision']} | {status} | {index_status} | "
            f"{adr['implementation']} | {adr['owner'] or '-'} | "
            f"{adr['review_after'] or '-'} | {supersession} | "
            f"{', '.join(drift) or '-'} |"
        )
    return "\n".join(lines)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--json", action="store_true", help="emit JSON instead of a table")
    parser.add_argument("--check", action="store_true", help="fail on status/index/metadata errors")
    args = parser.parse_args()

    adrs, index, summary, errors = parse()
    errors, warnings = check(adrs, index, summary, errors)

    if args.json:
        payload = {
            "schema_version": 1,
            "adrs": [
                {**adrs[number], "index": index.get(number), "summary": summary.get(number)}
                for number in sorted(adrs)
            ],
        }
        print(json.dumps(payload, indent=2, ensure_ascii=False))
    elif not args.check:
        print(table(adrs, index, summary))

    for warning in warnings:
        print(f"adr-status: warning: {warning}", file=sys.stderr)
    for error in errors:
        print(f"adr-status: error: {error}", file=sys.stderr)
    if errors:
        return 1
    if args.check:
        print(f"adr-status: ok ({len(adrs)} ADRs; {len(warnings)} warnings)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
