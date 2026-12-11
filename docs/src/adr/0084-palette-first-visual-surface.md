# ADR-0084: Palette-First Visual Surface and UI Polish Discipline

- Status: Accepted; partially implemented 2026-12-11: visual profiles, 16-color
  quantization, NO_COLOR/Dumb surfaces, and the palette gate landed; polish
  batches remain.
- Version: 1.1.0
- Date: 2026-12-08
- Owner: @GBLMX
- Review after: 2027-06-06
- Related: [ADR-0024](0024-tui-state-and-domain-boundaries.md),
  [ADR-0068](0068-tui-visual-language-and-markers.md),
  [ADR-0071](0071-tui-terminal-capability-and-frame-delivery.md),
  [ADR-0073](0073-tui-motion-and-transition-boundary.md),
  [ADR-0074](0074-anvil-tui-state-decomposition-and-crate-boundary.md),
  [ADR-0075](0075-settings-environment-compatibility-surface.md)
- Supersedes:
- Superseded by:

## Context

`anvil-tui-theme` already owns semantic `Theme` fields and built-in palettes.
It validates WCAG-AA contrast for normal text, resolves light/dark auto themes,
supports high contrast, and quantizes truecolor palettes to the 256-color
indexed space when the terminal does not advertise truecolor. Raw RGB colors
in the TUI are currently limited to six test fixtures in `motion.rs`; widgets
read palette fields.

That is a good base, but the visual contract is not explicit:

- `NO_COLOR` currently disables motion only. It does not guarantee a
  monochrome surface; `anvil-tui-theme` does not read it.
- There is no nearest-16 ANSI fallback. A terminal that supports only the
  basic 16 colors receives the 256-color quantization or truecolor values.
- `TERM=dumb` handling is split between the terminal lifecycle and the motion
  gate rather than stated as one visual profile.
- Light/high-contrast tests exist, but the full token set (selection, status,
  border, diagnostic, syntax) is not held to the same contrast rule as normal
  text.
- UI polish is ad hoc. There is no written risk-batched plan, no single
  scrollbar source rule, and no required headless-plus-real-TUI acceptance.

A local AstroNvim v7 configuration demonstrates the alternative discipline:

- one palette is shared across KDE, kitty, fish, and Neovim, then mapped to
  semantic roles;
- global highlight groups are changed once instead of per plugin;
- one scrollbar source is chosen and the duplicate is disabled;
- a local UI polish log batches work by risk (palette-only, small layout,
  optional) and records headless plus tmux acceptance;
- a full-screen notification component was rejected because it blocked the
  native confirm prompt.

Anvil should adopt the discipline, not the Neovim highlight system or the
specific palette.

Failure mode if deferred: color values drift into widgets, 16-color and
`NO_COLOR` terminals get unreadable or unrequested color, and polish changes
introduce repeat regressions without a shared acceptance surface.

## Decision

### 1. The palette is the only color source

- `anvil-tui-theme` palette fields are the single source of color truth.
- Widgets and overlays read semantic `Theme` fields. They do not construct
  raw `Color::Rgb`, ANSI names, or ad-hoc hex values.
- Raw color literals are allowed only in the theme/palette implementation and
  in tests that assert rendering behavior.
- A static check with a small allowlist enforces this rule. The allowlist is
  by file, not by line, so a new raw color in a non-theme file fails review.

### 2. Define one capability matrix

The visual profile is explicit:

| Condition | Behavior |
|---|---|
| truecolor | exact palette values |
| 256-color | nearest indexed value (existing quantization) |
| 16-color | nearest basic ANSI value; add a nearest-16 quantizer and tests |
| `NO_COLOR` | monochrome output: no color escapes; keep layout, markers, and contrast |
| `TERM=dumb` | static surface: no motion, no color-dependent affordance |
| light background | light palette or auto resolution; WCAG-AA text and critical tokens |
| high contrast | strengthened text/muted/border/selection tokens; WCAG-AA |

Rules:

- The profile is resolved once at startup and exposed read-only to renderers.
- `NO_COLOR` does not disable layout, markers, selection, diagnostics, or
  focus indication. It removes color only.
- `TERM=dumb` does not silently fall back to a color profile; it uses the
  static/no-color surface.
- `doctor` reports the active color profile and the reason for degradation.
- A profile is not persisted to settings. It is terminal/environment state.
- Light and high-contrast themes apply the WCAG-AA rule to normal text,
  muted/dim text, selection foreground/background, status text, borders, and
  diagnostic colors, not only the primary text token.

### 3. UI polish follows a written, risk-batched plan

Before a visual polish slice starts, add or update a plan under
`docs/src/plans/active/` with:

- batches ordered by risk: palette/token-only, small layout, optional;
- the exact files and tokens affected;
- the acceptance checks for each batch;
- a rollback note.

Rules:

- Fix the global token or shared component first. Do not patch the same issue
  in several widgets.
- One scrollbar source and one notification surface per context. Disable the
  duplicate instead of stacking indicators.
- Do not add a full-screen component that blocks confirm, prompts, or
  overlays. If a component intercepts those surfaces, reject it.
- Every batch gets a headless snapshot check and a real TUI run in tmux.
- `scripts/tui-metrics.sh --check` must pass, or a deliberate baseline update
  must be part of the same change.
- A visual polish change does not alter settings precedence, trust, or
  performance gates.

### 4. Theme changes stay within existing boundaries

- Custom theme files and hot reload remain under ADR-0067.
- The settings schema and precedence do not change; the active theme choice
  remains a typed setting.
- The TUI state and rendering boundaries remain under ADR-0024 and ADR-0074.
- `NO_COLOR` and capability detection are environment inputs, not persisted
  settings.

### 5. No per-widget palettes

A widget may accept a semantic role or a `Theme` reference. It may not define
its own palette, its own named colors, or a local color fallback table. If a
new role is needed, add it to the palette/theme type and cover it in the
contrast and capability tests.

## Consequences

Positive:

- Color changes stay centralized and reviewable.
- 16-color and `NO_COLOR` terminals get deliberate, testable behavior.
- UI polish has a repeatable acceptance path instead of visual anecdotes.
- Light and high-contrast accessibility covers the full token set.
- Widget code cannot drift into local color tables.

Negative:

- Adding roles requires touching the theme type and tests.
- The 16-color quantizer and monochrome surface need implementation and
  snapshots.
- The risk-batched plan adds process overhead to small visual changes.
- A monochrome surface may need new markers for focus/selection where color
  previously carried the signal.
- `doctor` and the renderer must agree on the active profile.

## Alternatives considered

### Keep per-widget colors and rely on review (rejected)

The current six test-only raw colors show the rule is mostly followed, but
without a check it will drift. The cost of a file allowlist is small.

### Support truecolor only (rejected)

Anvil claims SSH/tmux and limited-terminal support. Truecolor-only would make
existing palettes unreadable or unrequested on 16-color terminals.

### Treat `NO_COLOR` as a motion toggle (rejected)

`NO_COLOR` is a color contract. Using it only to disable motion satisfies
neither users nor accessibility checks.

### Copy AstroNvim's palette and highlight groups (rejected)

Anvil has its own selection-first visual language and terminal renderer. The
transferable part is palette-first discipline and the capability matrix, not
the concrete colors.

### Skip the written polish plan (rejected)

The recurring issues in the local UI polish log are cross-component: duplicate
scrollbars, global float borders, confirm-blocking overlays. A plan with shared
acceptance prevents repeating them.

## Verification

- Color audit:
  - static check finds no raw `Color::Rgb`/ANSI/hex outside the theme/palette
    implementation and test allowlist.
- Capability tests:
  - truecolor snapshot equals the palette;
  - 256-color snapshot uses the existing indexed quantization;
  - 16-color snapshot uses the nearest basic ANSI value;
  - `NO_COLOR` emits no color escape and keeps layout/markers;
  - `TERM=dumb` selects the static surface;
  - light and high-contrast snapshots cover normal, muted, selection, status,
    border, and diagnostic tokens and pass WCAG-AA.
- UI polish:
  - the active plan lists batches, files, acceptance, and rollback;
  - each batch has a headless snapshot and a real TUI tmux check;
  - duplicate scrollbars/notification surfaces are absent;
  - confirm/prompt/overlay behavior is unchanged;
  - `scripts/tui-metrics.sh --check` passes.
- Documentation:
  - theme/capability behavior is recorded in the TUI design or theme docs;
  - `python3 scripts/docs-check.py` passes.

## References

- AstroNvim v7.0.0 theme integration:
  `<https://github.com/AstroNvim/AstroNvim/blob/a6aca91632fb745fde46cf29e1a5c13ee4596146/lua/astronvim/plugins/_astrotheme.lua>`
  — the distribution delegates colors to the AstroTheme palette instead of
  defining widget-local colors.
- AstroTheme dark palette at the local v7 lock:
  `<https://github.com/AstroNvim/astrotheme/blob/f57fdd3eaeaac5572e60325f2b78ee75676a11fd/colors/astrodark.lua>`
  — semantic palette roles that drive the rest of the UI.
- AstroUI at the local v7 lock:
  `<https://github.com/AstroNvim/astroui/blob/f3a7dd6b01d8394a5c0a5f285ba22911ec227b8f/lua/astroui/init.lua>`
  — shared status/highlight integration used instead of per-plugin color
  overrides.
