# Settings sources

Anvil resolves typed settings from these sources, in order:

1. built-in defaults;
2. the user settings file (`ANVIL_SETTINGS`, or
   `$XDG_CONFIG_HOME/anvil/settings.toml` / `$HOME/.config/anvil/settings.toml`);
3. the user-local patch (`ANVIL_SETTINGS_LOCAL`, or
   `$XDG_CONFIG_HOME/anvil/settings.local.toml` /
   `$HOME/.config/anvil/settings.local.toml`);
4. a trusted workspace `.anvil.toml`.

The local patch is user-owned and loaded after the user file but before the
trusted project file. It is never discovered inside the workspace;
`ANVIL_SETTINGS_LOCAL` must resolve outside it. `ANVIL_SETTINGS` remains a
complete override and disables the user, local, and project layers.

The local patch has the same user-level key permissions as the user file,
including `[lsp.profiles]`, `[lsp.commands]`, and `[lsp.roots]` entries.

Editor, search, LSP, completion, watch, and buffer-limit behavior is file-only.
Per-setting environment overrides were removed by
[ADR-0075](adr/0075-settings-environment-compatibility-surface.md); the
[environment inventory](#environment-inventory) lists the retained bootstrap
and presentation variables.

This page documents the current implementation. Sparse user saves,
reset-to-inherited, the metadata registry, and the registry-driven overlay are
implemented; the generated schema and user-patch export default remain proposed
in [ADR-0045](adr/0045-settings-patch-layers.md).

CLI flags currently control process behavior (`--workspace`, `--editor`,
`--read-only`, `--truecolor`), not typed settings fields. They are therefore not
shown as a settings source. If a typed CLI override is added later, it must get
its own stable `cli` origin.

## Effective and ignored sources

`:settings` shows the source of the selected field:

- `default`
- `startup override` for `ANVIL_THEME`
- the user settings path
- the local settings path (`local` source)
- the trusted project settings path

The retained presentation overrides (`ANVIL_REDUCED_MOTION`,
`ANVIL_HIGH_CONTRAST`) are applied after file layers but are not per-setting
file origins. They are startup presentation inputs, not editor settings.

If a project `.anvil.toml` exists but cannot be used, the same line also shows
the ignored path and reason, for example:

```text
project file ignored: /repo/.anvil.toml (workspace root is untrusted)
```

An explicit `ANVIL_SETTINGS` file replaces the user, local, and project layers;
existing files are then reported as ignored with that reason.

`:config-reload` reports the settings files that actually loaded and appends
ignored project files with their reason. A parse failure is reported as an
error containing the file path and parser location; it does not silently
replace the failure with defaults.

## Merge policy

The file layers use one fixed policy:

| Value shape | Behavior |
|---|---|
| table | deep merge |
| scalar | replace |
| array | replace |
| omitted key | inherit |
| explicit empty array | clear the inherited array |

No current setting uses append. A future list-valued setting must declare an
opt-in append policy and its element identity/duplicate rule in the registry;
a layer cannot choose append for itself, and project layers cannot append.

## Saving and reset

The `:settings` overlay saves only explicit user overrides. Resetting a row
removes its user key and re-resolves the value from the local layer, then the
trusted project or built-in default. `ANVIL_*` values are never copied into
the user file by a save, and the user-local patch is never rewritten by
`:settings`. Comments and unknown keys in the existing user file are
preserved, while unknown keys remain load errors on the next reload.

## Export and import

`:settings-export <path>` writes the sparse user override patch to a portable
TOML file. Paths are resolved relative to the workspace unless absolute.
Untouched defaults and inherited project values are not exported.

`:settings-export --effective <path>` writes the resolved effective values,
including retained presentation overrides, for diagnostics or machine
migration.

`:settings-import <path>` validates the file, writes it to the user settings
path (`ANVIL_SETTINGS` or `$XDG_CONFIG_HOME/anvil/settings.toml`), and runs the
same reload as `:config-reload`. The imported file is normalized: comments and
unknown keys are preserved only when the target file already contains them,
matching `:settings` saves.

## Schema

`anvil settings schema` prints the JSON Schema generated from the settings
registry. Release layouts install it as
`share/anvil/settings.schema.json`; bind it to a settings file with:

```toml
#:schema /absolute/path/to/share/anvil/settings.schema.json
```

Taplo uses the schema for validation, completion, and descriptions.
The schema includes `[lsp.commands]`, explicit `[lsp.profiles]`, and per-root
`[lsp.roots]` profiles.

Language-scoped editor values live in `$XDG_CONFIG_HOME/anvil/languages.toml`
and, for trusted primary roots, `<root>/.anvil/languages.toml`:

```toml
[languages.rust]
soft_wrap = true
format_on_save = true
```

Executable LSP profiles belong in user `settings.toml` as
`[lsp.profiles.<language_id>]`; `languages.toml` remains limited to
non-executable language-scoped editor values.

`anvil settings languages-schema` prints the generated schema; release layouts
install it as `share/anvil/languages.schema.json`. Only registry entries marked
language-scoped are accepted. Global-only keys, unknown keys, and executable
settings are rejected. Language overrides apply to the active buffer only and
do not mutate process-wide settings.

The precedence is global resolved value, user language layer, then trusted
project language layer. `ANVIL_SETTINGS` remains a complete override and
ignores both language files.

`anvil settings check [--json]` is a read-only report of the global and
language layers. It lists each candidate path, whether it exists, why a layer
was ignored, every field's effective and explicit value with its source, and
language overlay values. JSON output carries `schema_version: 1`. It does not
apply settings or replace `anvil doctor`.

The `:settings` overlay supports `/` search over key, label, description, and
group. Query filters include `@modified`, `@explicit`, `@language`, and
`@source:<text>`. Rows mark explicit overrides and the footer reports the
selected field's source. Saving still writes only the user global layer.

## Environment inventory

Inventory date: 2026-12-11. ADR-0075 removed per-setting editor/search/LSP/
completion environment overrides. The remaining settings-related variables are
the complete-file override, the local patch path, and retained presentation
inputs.

`ANVIL_SETTINGS` is a complete-file override, not a per-field settings layer.
`ANVIL_SETTINGS_LOCAL` selects the optional user-local patch and must resolve
outside the workspace. Both are tracked and tested separately.

| Class | Count | Variables |
|---|---:|---|
| Per-field editor/search/LSP/completion behavior | 0 | removed by ADR-0075 |
| Complete-file override | 1 | `ANVIL_SETTINGS` |
| Local settings path | 1 | `ANVIL_SETTINGS_LOCAL` |
| Presentation/bootstrap | 3 | `ANVIL_THEME`, `ANVIL_HIGH_CONTRAST`, `ANVIL_REDUCED_MOTION` |
| LSP language command override | 0 | removed by ADR-0075; use `[lsp.commands]`, `[lsp.profiles]`, or `[lsp.roots]` |

Other operational `ANVIL_*` variables (gateway path, exec runner, keymap path,
terminal capability overrides, sandbox/signing/CI controls) remain owned by
their subsystems and are not settings fields. `ANVIL_KEYMAP_PRESET` was removed;
use `preset` in `keymap.toml`.

The historical ADR-0075 snapshot (87 raw tokens, 10 registry variables, 17 LSP
variables) is obsolete. Any further inventory must regenerate this table with
the same filters.
