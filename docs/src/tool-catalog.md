# Tool Catalog and Runtime Guarantees

Status: catalog and doctor environment row landed 2026-12-11. The read-only
catalog is the shared source for setup, doctor, language readiness, and this
page. Runtime execution still uses the existing provider/gateway trust classes.
Visual profiles (truecolor, 256-color, 16-color, `NO_COLOR`, and `TERM=dumb`)
landed 2026-12-11; `anvil doctor` reports the active profile.

## Contract

`anvil-module::tool::ToolSpec` is metadata only. It does not install a tool,
spawn a process, grant a capability, or change a provider's execution class.

Every entry carries:

- a stable id and display name;
- kind (`lsp`, `formatter`, `dap`, or `test`);
- language ids and extensions;
- executable, provider, and source precedence;
- required/optional status;
- execution class (`search-path` or `absolute-path`);
- trigger (`startup`, `save`, `manual`, or `background`);
- remediation text.

The catalog is defined once in
[`crates/anvil-module/src/tool.rs`](https://github.com/GBLMX/Anvil/blob/main/crates/anvil-module/src/tool.rs).

LSP entries are parity-tested against the `anvil-lsp-client` built-in resolver
(`tool_catalog_parity_matches_builtin_lsp_metadata`); a primary executable,
language id, or extension change must update both sides together.

## LSP entries

All LSP entries are optional and use search-path discovery during setup/doctor.
Only Rust, Go, Python, TypeScript/JavaScript, and C/C++ are in the default
built-in catalog. Every other row, including Haskell, is explicit-only:
configure `[lsp.profiles]` or select it with `anvil setup --profile`.
`:languages` reports unconfigured moved profiles as "not configured".
Resolution keeps the ADR-0076 order: module provider, explicit user profile,
then the core built-in catalog.

| Language | Extensions | Executable |
|---|---|---|
| Rust | `rs` | `rust-analyzer` |
| Haskell | `hs`, `lhs` | `haskell-language-server-wrapper` |
| Go | `go` | `gopls` |
| Python | `py`, `pyi` | `pyright-langserver` |
| TypeScript | `ts`, `mts`, `cts` | `typescript-language-server` |
| TSX | `tsx` | `typescript-language-server` |
| JavaScript | `js`, `mjs`, `cjs` | `typescript-language-server` |
| JSX | `jsx` | `typescript-language-server` |
| C | `c`, `h` | `clangd` |
| C++ | `cc`, `cpp`, `cxx`, `hpp`, `hh`, `hxx` | `clangd` |
| Java | `java` | `jdtls` |
| Lua | `lua` | `lua-language-server` |
| JSON | `json`, `jsonc` | `vscode-json-language-server` |
| YAML | `yaml`, `yml` | `yaml-language-server` |
| Shell | `sh`, `bash`, `zsh` | `bash-language-server` |
| Markdown | `md`, `markdown` | `marksman` |
| TOML | `toml` | `taplo` |
| HTML | `html`, `htm` | `vscode-html-language-server` |
| CSS | `css` | `vscode-css-language-server` |
| SCSS | `scss` | `vscode-css-language-server` |
| LESS | `less` | `vscode-css-language-server` |
| Zig | `zig` | `zls` |
| LaTeX | `tex`, `ltx`, `sty`, `cls` | `texlab` |
| Typst | `typ` | `tinymist` |

## Formatter, DAP, and test entries

| Id | Kind | Languages | Executable | Execution |
|---|---|---|---|---|
| `formatter-rustfmt` | formatter | Rust | `rustfmt` | search-path |
| `formatter-gofmt` | formatter | Go | `gofmt` | search-path |
| `dap-rust` | DAP | Rust | `lldb-dap` | absolute-path |
| `test-cargo` | test | Rust | `cargo` | search-path |
| `test-go` | test | Go | `go` | search-path |

Formatters and DAP/test tools keep their existing execution providers:
formatters use the external-format request path with LSP fallback; the Rust DAP
provider validates an absolute adapter executable; test tools run through the
task/workspace path. A PATH hit may be recorded as an absolute path by
`setup`/`doctor`, but it is not a runtime fallback inside an execution provider.

## Startup and notification guarantees

- Plugin commands and keys remain discoverable before host activation; invoking
  one activates exactly one host and dispatches the command through ADR-0017.
- The existing `NotificationQueue` remains the single startup surface. It keeps
  severity/source/message deduplication, the 50-entry cap, and severity TTLs.
- Startup notices are buffered until the first frame and flushed in generation
  order; `doctor` and `:lsp-status` do not add a second notification channel.

## Degradation matrix

| Surface | Threshold | Behavior |
|---|---|---|
| Syntax highlighting | 256 KiB | plain text, no partial spans |
| Bracket scan | 256 KiB | disabled for the buffer |
| File open | 256 MiB | reject with a clear error |
| External format payload | 4 MiB | reject; LSP fallback may still apply |
| Terminal/task output | 256 KiB | truncate with an explicit marker |
| DAP message/event buffer | 8 MiB / 256 events | close or drop oldest per the existing bound |

Each threshold has a focused test in its owning crate. Changing a threshold
requires the corresponding test and an ADR-0081 reference-machine measurement.
Expensive lint/format providers do not run on every keystroke; the catalog
records `save`, `manual`, or `background` triggers.

## Environment matrix

The supported/degraded rows are:

| Row | Support |
|---|---|
| Linux with Landlock and seccomp | supported |
| Linux without Landlock, seccomp fallback | degraded where required |
| SSH/tmux, including missing `COLORTERM` | supported with warnings |
| `TERM=dumb` | degraded terminal capabilities |
| truecolor / 256-color / 16-color | supported capability profiles |
| `NO_COLOR` | supported monochrome profile; motion remains enabled |
| `XDG_RUNTIME_DIR` unset | state-directory fallback |

`anvil doctor` reports the active `environment-matrix` row with terminal,
color, remote, sandbox, and runtime-dir facts, and warns when the row is
degraded. A row not exercised by release or manual smoke is not claimed as
supported.

## Installed tool state

`$XDG_DATA_HOME/anvil/tools/state.json` records the provider, command, absolute
path when resolved, and an optional `version` field. The current schema version
is `2`. `anvil setup apply` probes the installed executable with a bounded
version command and records the first output line; tools without a version
probe (such as `gofmt`) or failed probes write `null`.

`anvil doctor` errors when a catalog entry marked `required` is unavailable and
reports probed versions for required tools. Optional missing tools are not
global doctor errors.

The release layout still records its own composition. LSP servers remain
external; the catalog is a report of resolved tools, not a bundle or daemon.
