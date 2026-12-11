# UI Polish Risk-Batched Plan

Status: Active; visual profile, 16-color quantization, `NO_COLOR`, and the
palette-only gate landed 2026-12-11. The remaining polish batches are pending.

Last reviewed: 2026-12-11

This plan implements the discipline required by
[ADR-0084](../../adr/0084-palette-first-visual-surface.md). It is a list of
bounded visual changes, not a redesign.

## Rules

- Widgets read semantic `Theme` fields; raw RGB/ANSI colors live only in
  `anvil-tui-theme` and the documented test fixture in
  `crates/anvil-tui/src/motion.rs`.
- The active `ColorProfile` is resolved once at terminal startup:
  `truecolor`, `256-color`, `16-color`, `no-color`, or `dumb`.
- `NO_COLOR` removes color escapes but keeps layout, markers, selection,
  diagnostics, prompts, and focus behavior. It does not disable motion.
- `TERM=dumb` uses the static no-color surface and disables motion.
- A batch never changes key handling, confirmation, prompts, overlays, save
  semantics, or control behavior.
- Each batch lists its palette tokens, files, snapshot change, and rollback.

## Risk batches

| Batch | Risk | Scope | Acceptance |
|---|---|---|---|
| 1 | Low | Semantic token cleanup; status bar and scrollbar consume one palette source | headless snapshot + tmux run in truecolor, 256, 16, and `NO_COLOR` |
| 2 | Medium | Inline markers, diagnostic underlines, selection/focus emphasis | headless snapshot + real TUI focus and prompt walkthrough |
| 3 | Medium | Overlay and panel spacing/background consistency | headless snapshot + real TUI escape/cancel paths |
| 4 | Low | Theme previews and palette documentation | snapshot + `:theme` and `:theme-auto` smoke |

Stop a batch if it intercepts confirmation, prompts, overlays, or changes focus
ownership. Revert the batch; do not stack a second visual fix on an unverified
one.

## Required links

- [ADR-0084](../../adr/0084-palette-first-visual-surface.md)
- [TUI Design System](../../tui-design.md)
- [TUI Maintainability Budget](../../tui-maintainability.md)
- [Tool catalog](../../tool-catalog.md)

## Verification

```sh
cargo test -p anvil-tui-theme
cargo test -p anvil-tui --no-default-features
scripts/palette-check.sh
scripts/tui-metrics.sh --check
scripts/lsp-real-smoke.sh
```

The real TUI acceptance is one tmux session per active color profile; a batch
that cannot be exercised there is not complete.
