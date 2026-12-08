# ADR-0086: ADR Ownership and Review-After Metadata

- Status: Accepted; implemented 2026-12-08; legacy Owner/Review-after backfill continues opportunistically until 2027-01-31
- Version: 1.0.0
- Date: 2026-12-08
- Owner: @GBLMX
- Review after: 2027-06-06
- Related: [ADR-0080](0080-release-cadence-and-synchronization.md)
- Supersedes:
- Superseded by:

## Context

Anvil ADRs are immutable decision records: the decision text is not rewritten
after acceptance; status and supersession links change instead. The ADR index
tracks status, and `scripts/adr-status.py` now checks index/SUMMARY coverage,
decision class, implementation state, and supersession links.

That still leaves two questions unanswered for a reader:

- who owns the record and is responsible for keeping it current;
- when the record should be reviewed for changed context.

The repository already has one owner (`@GBLMX` in `MAINTAINERS.md` and
`CODEOWNERS`), 85 prior ADRs, and a 180-day review limit for active plans in
`scripts/docs-check.py`. Without an ADR-level owner/review field, stale
decisions can only be found by reading the whole log or relying on the
maintainer's memory.

Public ADR practice supports the same metadata:

- the AWS ADR process assigns an ADR owner and keeps accepted ADRs immutable;
- MADR carries optional `date` and `decision-makers` front matter;
- Nygard's original format keeps old records and only changes their status;
- the Cosmos SDK process separates consensus status from implementation
  status and keeps merged records.

Anvil should adopt owner and review-after metadata without turning the review
date into an expiry date or a second decision process.

Failure mode if deferred: the status table stays accurate but no one is
accountable for re-reading a decision when the context changes, and stale ADRs
are discovered only by accident.

## Decision

### 1. New ADRs carry Owner and Review after

Every ADR numbered 0086 or later includes, after `- Date:`:

```markdown
- Owner: @GBLMX
- Review after: YYYY-MM-DD
```

- `Owner` is a GitHub handle or team name from `CODEOWNERS`/`MAINTAINERS.md`.
  It is a pointer, not a second ownership registry.
- `Review after` is an ISO date. It is a review trigger, not an expiry date.
- The template carries both fields with placeholders.

### 2. Defaults and cadence

- Default owner: `@GBLMX`, matching `CODEOWNERS` for `docs/src/adr/`.
- Default review-after: `Date + 180 days`, matching the plan review limit in
  `scripts/docs-check.py`.
- A security, trust-boundary, or release-blocking ADR may use a shorter
  interval.
- A longer interval is allowed only when the ADR records the reason and the
  risk being accepted.
- Changing an owner follows `MAINTAINERS.md`/`CODEOWNERS`; the ADR field is
  updated in the same change.

### 3. Review is a trigger, not an expiry

A passed review-after date does not invalidate the decision. At review time:

- the owner re-reads the context and implementation state;
- if nothing changed, the owner may extend `Review after`;
- if the implementation changed, the status/implementation note is updated;
- if the decision changed, a new ADR is written and the old one is marked
  superseded.

The decision text is not rewritten. The ADR remains in force until superseded.

### 4. Enforcement stays advisory first

`scripts/adr-status.py` parses and reports owner/review-after:

- missing owner or review-after on ADR 0086+ is a warning;
- an invalid review-after date is an error;
- a review-after date before the ADR date is an error;
- an overdue review-after date is a warning;
- legacy ADRs 0001-0085 may omit both fields; they are reported as `-` in the
  status table and are backfilled opportunistically.

The script remains in the docs CI job. Warnings do not fail CI during the
legacy migration; date errors do. After the migration target (2027-01-31,
the 0.8.0-rc1 milestone), the missing-field warning can be promoted to an
error in a separate change.

### 5. Index and template are updated together

- `docs/src/templates/adr.md` carries both fields.
- `docs/src/adr/index.md` explains the fields and points to this ADR.
- The status table includes Owner and Review after columns.
- No separate owner database, dashboard, or review tracker is added.

## Consequences

Positive:

- Every new ADR has a named owner and a review trigger.
- Review dates are visible in the same table as status and implementation.
- The policy reuses `CODEOWNERS` rather than creating a parallel registry.
- Immutability and supersession remain unchanged.
- Legacy ADRs can migrate without blocking CI.

Negative:

- New ADRs have two more metadata lines.
- Owners must maintain the review date or accept an overdue warning.
- The legacy backfill is a manual/opportunistic task until 2027-01-31.
- A review date can create false urgency if treated as an expiry; the ADR
  explicitly says it is a trigger.

## Alternatives considered

### No owner/review metadata (rejected)

Status and implementation are trackable but accountability and review triggers
are not. The repository already has an owner and a 180-day plan cadence; the
ADR log should expose the same information.

### Use the CODEOWNERS file only (rejected)

CODEOWNERS routes review but does not say when an ADR should be re-read or who
owns a specific decision outside the path-level default.

### Treat Review after as an expiry date (rejected)

An ADR does not stop being the decision because a date passed. Expiry would
hide still-valid decisions and encourage rewriting history.

### Add a separate owner registry (rejected)

`MAINTAINERS.md`/`CODEOWNERS` already own that role. A second registry would
drift and add a review surface without a consumer.

### Require metadata on all legacy ADRs immediately (rejected)

A bulk edit of 85 records would mix metadata churn with decision history and
block unrelated work. Legacy records are reported and backfilled
opportunistically until the migration target.

## Verification

- Template:
  - `docs/src/templates/adr.md` contains `- Owner:` and `- Review after:`.
- ADR metadata:
  - ADR-0086 and later carry both fields;
  - ADR-0082-0085 carry both fields as the first new cohort;
  - legacy ADRs may omit them and show `-` in the status table.
- Script:
  - `scripts/adr-status.py` prints Owner and Review after columns;
  - `--json` includes both fields;
  - missing fields on 0086+ produce warnings;
  - invalid or pre-date review values produce errors;
  - an overdue review produces a warning;
  - `--check` exits 0 while only warnings remain.
- Docs:
  - `docs/src/adr/index.md` explains the fields and links this ADR;
  - `docs/src/SUMMARY.md` lists ADR-0086;
  - `python3 scripts/docs-check.py` passes.
- Full checks:
  - `python3 scripts/adr-status.py --check`
  - `python3 scripts/docs-check.py`
  - `git diff --check`

## References

- AWS Prescriptive Guidance, Architectural decision record process:
  `<https://docs.aws.amazon.com/prescriptive-guidance/latest/architectural-decision-records/adr-process.html>`
  — ADR ownership, Proposed/Accepted/Rejected/Superseded lifecycle, and the
  rule that accepted ADRs are immutable.
- Michael Nygard, Documenting Architecture Decisions:
  `<https://cognitect.com/blog/2011/11/15/documenting-architecture-decisions>`
  — status values, supersession, and keeping old records.
- MADR:
  `<https://adr.github.io/madr/>` — optional `status`, `date`, and
  `decision-makers` front matter.
- Cosmos SDK ADR process:
  `<https://docs.cosmos.network/sdk/v0.53/build/architecture/PROCESS>`
  — consensus status plus implementation status, merged records retained.
