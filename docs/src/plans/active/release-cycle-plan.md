# Release Cycle Plan

Status: Active; slices 1-7 landed.
Owner: maintainers (BDFL).
Last reviewed: 2026-12-08

## Scope

Adopt the milestone and train model in
[ADR-0080](../../adr/0080-release-cadence-and-synchronization.md) and make each
synchronization rail executable in CI. The plan covers process and tooling only;
it does not define feature content for any release.

## Non-goals

- No public release date before ADR-0060 signing and provenance gates pass.
- No long-lived feature branches, release trains per crate, or LTS commitment.
- No changelog automation that invents user-facing wording from commit titles.
- No scheduled job that auto-upgrades dependencies; drift is reported, upgrades
  are deliberate.

## Slices

| Slice | Deliverable | Status |
|---|---|---|
| 1 | ADR-0080 accepted with cadence, freeze, support, and sync rails | Landed |
| 2 | Weekly scheduled checks for `cargo deny`, `govulncheck`, and dependency drift | Landed |
| 3 | Pull-request changelog gate with label/body escape | Landed |
| 4 | `scripts/release-checklist.sh` wired into the tag build | Landed |
| 5 | `Last reviewed` freshness for active and proposed plans in `docs-check` | Landed |
| 6 | Run the first 0.x milestone under the 8-week timebox and record the outcome | Landed 2026-12-08 |
| 7 | CI build → offline sign → verified publish handoff | Landed; v0.8.0 published 2026-12-08 |

## 0.8.0 milestone outcome

- Window: 2026-11-22 (`0.7.0`) to 2026-12-08 (`0.8.0`), 16 days inside the
  8-week timebox; no extension used.
- Shipped: the 0.8.0 changelog section plus the signing and release gates:
  two-key custody, multi-key official key set, offline ceremony, CI-input
  handoff, verified publish, and the published `v0.8.0` release.
- Process findings: no dedicated `0.8.x` plan tracked the timebox; tracking
  lived in `ROADMAP.md`, `RELEASE.md`, and ADR-0034. The publish job's
  `--cleanup-tag` bug was found after the release and fixed in `132cfbd`.
- Follow-up: the [0.9.x plan](0.9.x-plan.md) is active; exercise the publish
  workflow end to end with the cleanup fix on a later release.

## Gates

- Decision ADR: ADR-0080.
- Contract/spec: `docs/src/RELEASE.md`, `docs/src/ROADMAP.md`, and
  `CONTRIBUTING.md` link the cycle and the checklist script.
- Migration or compatibility: the 0.8.0 release shipped; later cycles set their
  own gates.
- Security/trust: no new trust boundary; the scheduled jobs run with
  `contents: read`.
- Performance: the PR benchmark gate is unchanged.

## Verification

- Focused tests: `python3 scripts/docs-check.py`,
  `scripts/release-checklist.sh`, `scripts/check-changelog.sh` with a synthetic
  changed-file list.
- Workspace tests: not applicable; no Rust or Go code changes.
- Clippy/fmt/architecture: not applicable.
- Real surface smoke: `actionlint .github/workflows`, `shellcheck scripts/*.sh`,
  and one workflow-dispatch run of the scheduled checks.

## Links

- ADR: [ADR-0080](../../adr/0080-release-cadence-and-synchronization.md)
- SPEC: [Release process](../../RELEASE.md)
- Related plans: [0.9.x plan](0.9.x-plan.md), [Roadmap](../../ROADMAP.md)
