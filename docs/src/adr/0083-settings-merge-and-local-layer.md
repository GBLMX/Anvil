# ADR-0083: Explicit Settings Merge and a User-Local Polish Layer

- Status: Accepted; implemented 2026-12-11: user-local settings layer and
  fixed merge policy landed.
- Version: 1.2.0
- Date: 2026-12-08
- Owner: @GBLMX
- Review after: 2027-06-06
- Related: [ADR-0038](0038-project-settings-trust.md),
  [ADR-0045](0045-settings-patch-layers.md),
  [ADR-0053](0053-settings-scopes-and-language-overlays.md),
  [ADR-0067](0067-settings-file-hot-reload.md),
  [ADR-0075](0075-settings-environment-compatibility-surface.md)
- Supersedes:
- Superseded by: environment layer by ADR-0075; remaining decision active

## Context

Anvil settings are typed and layered: built-in defaults, user
`settings.toml`, a trusted workspace `.anvil.toml`, and environment
overrides (ADR-0045, ADR-0053, ADR-0075). `languages.toml` adds
language-scoped overlays with user, trusted-project, and environment
precedence. An explicit `ANVIL_SETTINGS` file remains a complete override and
disables the project layer.

The current merge is implicit:

- `merge_table` recursively merges TOML tables;
- a scalar or array in an overlay replaces the inherited value;
- omission inherits;
- array replacement and empty-array clearing are implemented in the merge
  function, but the setting registry does not declare them, so an author
  cannot tell from the schema whether `[]` means "clear" or "no change".

The registry controls which keys a layer may set, but there is no declared
merge policy for list-valued settings. That is fine while no user-facing list
needs additive behavior. It becomes ambiguous the moment a list setting is
added: replace-by-default is safe, but there is no way to state that a
particular setting intentionally appends.

There is also no user-local patch file distinct from the user settings file.
Machine-local experiments currently require editing `settings.toml` or using
`ANVIL_SETTINGS` as a complete override. Both work, but neither is a small,
auditable "local polish" layer.

AstroNvim v7 demonstrates two related ideas:

- lazy.nvim specs use `opts_extend` for explicit list append and `optional`
  overrides, so an override can name the merge behavior instead of relying on
  a global convention;
- a user config may end with a local `polish.lua` for last-mile tweaks.

Anvil should take the explicit merge policy and the local patch concept, not
the imperative Lua file or a global append default.

Failure mode if deferred: the next list-valued setting silently replaces
values when callers expect append (or vice versa), and machine-local tweaks
force edits to the primary user file or a blunt complete override.

## Decision

### 1. Keep the current precedence and complete override

The order remains:

1. built-in defaults;
2. user `settings.toml`;
3. trusted workspace `.anvil.toml`.

`ANVIL_SETTINGS` remains a complete override. Per-setting environment overrides
are not a layer; ADR-0075 removed them. This ADR does not add a layer above the
trusted project file.

### 2. Add a user-local `settings.local.toml` patch

Introduce one optional user-local layer:

- path: `$XDG_CONFIG_HOME/anvil/settings.local.toml`, or
  `$HOME/.config/anvil/settings.local.toml` when `XDG_CONFIG_HOME` is unset;
- override path: `ANVIL_SETTINGS_LOCAL`;
- load order: after the user `settings.toml` and before the trusted project
  `.anvil.toml`;
- ownership: user-only. It is never read from the workspace, never selected by
  project settings, and never written by `:settings` (which continues to save
  the explicit user patch to `settings.toml`);
- path safety: `ANVIL_SETTINGS_LOCAL` must resolve outside the workspace; a
  path inside the workspace is rejected, not treated as a local layer;
- key permissions: the same as user settings. It is not a project layer and
  cannot grant project-only keys;
- provenance: `local` in `settings check`, `:settings`, and
  `:config-reload`;
- hot reload: participates in ADR-0067 last-good fallback and reports parse
  failures with the file path;
- `ANVIL_SETTINGS` disables both the user and local layers as a complete
  override.

This is a polish patch relative to the user file, not a final override over
trusted project settings or environment. A user who needs a complete
replacement uses `ANVIL_SETTINGS`.

`ANVIL_SETTINGS_LOCAL` is a bootstrap path variable like `ANVIL_SETTINGS`; it
is not a per-field environment override under ADR-0075.

### 3. Make the merge policy explicit

Default behavior remains:

- tables deep-merge;
- scalars replace;
- arrays replace;
- omission inherits;
- an explicit empty array clears the inherited array.

No setting appends implicitly. A registry setting may opt into `append` only
when it declares that policy together with:

- the element identity/duplicate rule;
- the source labels used in `settings check`;
- tests for one layer, two layers, an empty append, and a project layer that
  is not allowed to append.

No current setting uses `append`. A layer cannot choose a merge policy; the
setting registry owns it. This avoids `opts_extend`-style global append, where
the same value can be duplicated by an unrelated layer.

### 4. Keep trust and validation boundaries

- Project `.anvil.toml` and `languages.toml` remain trust-gated.
- Project settings still cannot define executable LSP profiles or commands
  (ADR-0038, ADR-0076).
- The local file is user-owned, but it cannot be placed in the workspace or
  referenced by project settings.
- `settings check` reports every candidate path, ignored reason, effective
  value, explicit value, source, and merge policy for list settings.

### 5. Documentation and schema

Update `docs/src/settings-sources.md` with:

- the local layer and its precedence;
- the merge table (deep table, replace scalar, replace array, empty clear,
  opt-in append);
- the `ANVIL_SETTINGS` interaction;
- the fact that `:settings` saves the user file, not the local patch.

The generated settings schema remains the validation source. No new key type
is added by this ADR.

## Consequences

Positive:

- List merge behavior is stated per setting instead of guessed.
- Machine-local tweaks get a small, auditable file with clear provenance.
- The primary user file stays stable across machines.
- Project settings and environment precedence do not change.
- The local patch is typed and hot-reloadable, not executable code.

Negative:

- One more settings path and provenance source to report and test.
- Users may mistake the local file for a complete override; documentation must
  state that `ANVIL_SETTINGS` is the override.
- Array replacement by default can surprise users coming from append-oriented
  editor configurations.
- Opt-in append adds registry metadata and tests when the first such setting
  is added.

## Alternatives considered

### Do not add a local layer; use `ANVIL_SETTINGS` (rejected)

`ANVIL_SETTINGS` is a complete override, not a patch. Using it for one
machine-local value would discard the user and project layers.

### Read `.anvil.local.toml` from the workspace (rejected)

A workspace-controlled file would be project data, not a user-local polish
layer. It would need trust gating and could silently change workspace behavior.

### Append by default for every array (rejected)

This creates duplicates, makes removal impossible without a separate clear
operation, and makes provenance ambiguous across layers.

### Add an imperative `polish.lua` equivalent (rejected)

Anvil does not execute user configuration as trusted code. The local layer is
typed TOML with the same validation and provenance as other settings.

## Verification

- Merge tests:
  - table deep merge;
  - scalar replace;
  - array replace;
  - omitted value inherits;
  - explicit empty array clears;
  - opt-in append rejects duplicate elements according to its declared rule.
- Layer tests:
  - local layer loads after user and before project;
  - `settings check` reports the local path and `local` source;
  - `:config-reload` reports a local-layer parse failure and keeps the last
    good value;
  - `:settings` saves the user file, not the local file;
  - `ANVIL_SETTINGS` disables both user and local layers;
  - an untrusted project cannot reference or enable the local layer.
- Trust tests:
  - project settings cannot add executable profiles or commands;
  - a local file placed in the workspace is not discovered.
- Documentation:
  - `docs/src/settings-sources.md` matches the implemented precedence and
    merge table;
  - `python3 scripts/docs-check.py` passes.

## References

- AstroNvim v7.0.0 AstroCore integration:
  `<https://github.com/AstroNvim/AstroNvim/blob/a6aca91632fb745fde46cf29e1a5c13ee4596146/lua/astronvim/plugins/_astrocore.lua>`
  — `priority`, `opts_extend`, and snapshot import patterns that separate a
  base spec from additive overrides.
- AstroNvim v7.0.0 plugin snapshot:
  `<https://github.com/AstroNvim/AstroNvim/blob/a6aca91632fb745fde46cf29e1a5c13ee4596146/lua/astronvim/lazy_snapshot.lua>`
  — pinned per-plugin versions/commits used by the distribution.
