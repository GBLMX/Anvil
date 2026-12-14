# Roadmap

This is a directional roadmap, not a release commitment. The detailed gates stay
in `PROJECT_CHARTER.md`, `docs/src/history/plans/phase-0-7-plan.md`, and the ADRs.
Canonical documentation map: [Documentation index](index.md).

## 0.8.0 release

The workspace version is **0.8.0**; `v0.8.0` was published on 2026-12-08 with a
hardware-backed checksum signature and GitHub build provenance.

- Post-release work goes under `[Unreleased]`; the `0.8.0` changelog section is
  the release record.
- Follow [the release process](RELEASE.md) for later releases.
- `scripts/check-frozen-version.sh` fails CI on an accidental release-version
  mismatch.
- Cycles, freezes, and synchronization follow
  [ADR-0080](adr/0080-release-cadence-and-synchronization.md) and the
  [release cycle plan](plans/active/release-cycle-plan.md).


## Current

- `0.8.0` is released (2026-12-08); the workspace version remains 0.8.0 while
  the `0.9.x` cycle is active.
- The 0.9.x editor and tooling cycle runs through 2027-02-02; see
  [the 0.9.x plan](plans/active/0.9.x-plan.md).
- The latest hardening pass closed the open editor, plugin-host, gateway,
  TUI, theme, and icon issues; the workspace gates pass and explicit
  ignored/manual tests remain tracked.
- The full release layout installs and passes `anvil doctor --profile
  installed`; the 0.8.0 exit gates are closed.
- Architecture modernization is active: page/domain state ownership comes
  before `anvil-view`/`anvil-term` extraction; see
  [the modernization plan](plans/active/architecture-modernization-plan.md).

## Remaining release gates

P0/P1 items are complete. The 0.8.0 signing and publish gates are closed: the
local two-key ceremony and the CI-input handoff/verified publish completed on
2026-12-08, and the release is published. ADR-0082, ADR-0083, and ADR-0085 are
implemented; ADR-0084 polish batches and ADR-0074 page/domain extraction remain
active in the 0.9.x cycle. Deferred ADR-0078 remains tracked in the
[ADR index](adr/index.md).

Persistent undo is deferred by
[ADR-0026](adr/0026-persistent-undo-decision.md); revisiting it requires
a new ADR that supersedes that decision.

Completion snippet mirrors/ranking and code lens are landed. Marketplace and
signed-index work stay deferred until the release candidate exits.

## Later

- IDE platform after the `0.8.0` release gates: project model, workspace index,
  declarative integration descriptors, debugger depth, and remote workspace;
  see [docs/src/plans/active/ide-platform-plan.md](plans/active/ide-platform-plan.md) and
  [ADR-0070](adr/0070-ide-extension-contributions-and-execution-trust.md).
- [0.7.x] Official optional Rust modules: source-level only, feature-gated,
  trusted in-process code; see [docs/src/history/plans/0.7.x-plan.md](history/plans/0.7.x-plan.md).
  Composition and two-consumer gate are landed (ADR-0027); the module contract
  and registry are landed (ADR-0028); Git extension points are defined
  (ADR-0029); pure Git helpers and `FileWorker` service injection now live in
  `anvil-mod-git`; TUI startup selection and the `official-git` Cargo feature
  are landed; `:git-*` dispatch and completion are gated without the service.
  `official.git` is registered through `ModuleRegistry` and the installed-binary
  Git parity smoke passes. Workspace index extension points are defined
  (ADR-0030); the bounded index, gateway-backed build/search, cancellation/stale
  handling, module registration, quick-open adapter, opt-in feature
  composition, and installed-binary workspace-index smoke are landed. The
  minimal second consumer, module boundary check, compatibility matrix,
  deprecation policy, and contract v1 freeze close 0.7.3. The 0.7.4 slices for
  opt-in `official.desktop`, `official.language-latex`, and
  `official.language-typst` are landed; optional grammars are feature-gated.
  The remaining candidate pool is optional and unscoped.
- Optional TachyonFX-style UI effects: `anvil-tui` only, non-default feature,
  ADR and performance gate required; see the deferred section in
  [docs/src/history/plans/0.5.x-plan.md](history/plans/0.5.x-plan.md). Not before the `0.5.10` baseline.
- Broader language/tooling support after the kernel boundary is stable.
- Release signing, SBOM, and provenance after release automation exists.
- Signed plugin packages, a bounded download manager, installed-plugin
  management, and a marketplace index/UI; see
  [docs/src/history/plans/0.6.x-plan.md](history/plans/0.6.x-plan.md). Blocked on plugin lifecycle, the
  plugin API v1 freeze, release signing/provenance, and the `0.5.x` feedback UI.
- Optional PGO/BOLT for the official binary only after representative workload
  measurements.
- Windows/macOS remain out of scope for v1.

## Explicit non-goals

- A stable Rust ABI or dynamic Rust plugin loading.
- Vimscript compatibility.
- A plugin runtime inside the editor process.
- A global gateway shared by multiple workspaces.
- Claiming production support before a stable release exists.
