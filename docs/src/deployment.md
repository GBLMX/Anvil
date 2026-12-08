# Deployment Model

Status: Phase 0.6. This document records the process and cgroup boundaries that
the editor package must provide.

## Gateway lifecycle

The gateway is **per editor session**, not a daemon and not systemd
socket-activated.

- The editor creates `$XDG_RUNTIME_DIR/anvil/<session-id>/` with mode `0700`.
- The editor starts one `anvil-gateway` process for that session.
- The gateway binds one Unix socket in that directory with mode `0600`.
- The editor owns the gateway process and its socket lifecycle.
- `Server.Close` removes the socket; a crash leaves only a stale socket and no
  usable authority.
- Starting a second plugin session starts a second gateway process. The cold
  start is one Go process; it is paid once per session before plugin handshake.

This follows ADR-0002: a global daemon would share authority across workspaces.
Systemd socket activation is not used because it would create a shared
cross-session endpoint.

## cgroup v2

`anvil-gateway -cgroup-root <dir>` enables a per-session cgroup:

1. Gateway calls `execrunner.CleanupStaleCgroups` for stale empty children.
2. Gateway creates a unique child under `<dir>`.
3. `sys.exec` passes `ANVIL_CGROUP_PATH` to `anvil-exec-runner`.
4. Runner writes `pids.max` and moves itself into the cgroup before exec.
5. Gateway removes the child on normal close; a failed removal is left for the
   next startup sweep.

The configured root must be writable by the gateway's user and have the `pids`
controller available. Choose one of these deployment options:

### Delegated systemd session

Run the editor/session under a systemd unit with pids delegation, then pass a
writable delegated subdirectory as `-cgroup-root`:

```ini
[Service]
Type=simple
ExecStart=/usr/bin/anvil
Delegate=pids
```

The editor must derive the delegated cgroup path from its own environment and
pass it explicitly. Do not point the gateway at a shared root unless the
workspace/session ownership model accepts that sharing.

### Root-created delegated root

For a fixed per-user root:

```bash
sudo mkdir -p /sys/fs/cgroup/anvil-exec
sudo chown "$USER" /sys/fs/cgroup/anvil-exec
```

Then start the gateway with:

```bash
anvil-gateway -cgroup-root /sys/fs/cgroup/anvil-exec ...
```

The parent cgroup must expose the `pids` controller; enabling
`cgroup.subtree_control` is a host setup responsibility. Do not run the
gateway as root merely to manage cgroups.

If `-cgroup-root` is omitted, `sys.exec` continues to work with the runner's
`RLIMIT_NPROC` fallback. That fallback is per-UID, not per-session, and can
interfere with other user processes.

## Token and permission bootstrap

Phase 0.6 still uses `-token-sha256` as a one-shot bootstrap verifier. The raw
token is sent only in `session.hello`; the first successful handshake consumes
it. Production deployment must replace this with editor control-socket
registration and inherited-fd token delivery before untrusted plugin hosts are
enabled.

`-allow-exec` and `-allow-fetch` are per-gateway grants. Because the gateway is
per-session, this is equivalent to a per-session grant in the current model.
Per-session permission negotiation remains a follow-up.

## Official plugin installation

The official-only release layout is:

```text
bin/anvil
bin/anvil-ctl
bin/anvil-mcp
bin/anvil-gateway
bin/anvil-exec-runner
bin/anvil-plugin-host
install.sh
share/anvil/official/plugins/
share/anvil/packages/        # signed releases
share/applications/com.github.GBLMX.Anvil.desktop
share/icons/hicolor/scalable/apps/com.github.GBLMX.Anvil.svg
share/icons/hicolor/256x256/apps/com.github.GBLMX.Anvil.png
```

`install.sh [prefix]` copies the binaries, bundled sources, desktop entry, and
hicolor icons, replaces the bundled package set, and runs
`anvil-gateway -install-bundled` when signed packages are present. The
bootstrap is idempotent; rerunning it after an
upgrade activates new package digests while preserving enable/disable state
when permissions are unchanged.

Managed packages live under `$XDG_DATA_HOME/anvil/plugins/store/<digest>/`;
bundled sources under `share/anvil/official/plugins` are a read-only fallback.
Managed packages with the same plugin ID take precedence.

Release verification uses the signed `SHA256SUMS`, SPDX SBOM, and GitHub
build-provenance attestation described in [RELEASE.md](RELEASE.md). The
package signature is checked against the key named by its `.sig.key` sidecar in
`share/anvil/packages/official.keys.json` before a package enters the store. A
legacy layout without a key set falls back to `official.pub`.


## Portable deployment builds

Binaries built with `target-cpu=native` are not portable to older CPUs. When
building a release layout for another host, ensure the effective Rust flags use
a generic `target-cpu` such as `x86-64`, and verify the result on the target.
A native build can abort at startup with `CPU ISA level is lower than required`.

## TUI startup ordering

The TUI must not block on gateway startup. The required ordering is:

1. The editor process creates the runtime directory and starts rendering.
2. The gateway is started asynchronously, either immediately in the background
   or on the first operation that needs `sys.*` / a plugin handshake.
3. A plugin host that needs the gateway waits for that gateway's readiness
   notification; the TUI does not wait.
4. If gateway startup fails, the TUI remains usable and `sys.*` is disabled
   until the gateway is restarted.

The cold-start cost belongs to the first plugin/sys operation, not to the editor
launch path. A future runnable editor must keep the gateway health state
separate from the editor render loop.
