//! Shared executable discovery and version probes for setup/doctor.

use std::{
    io::{self, Read},
    os::fd::AsRawFd,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

use anvil_lsp_client::find_tool_path;

const VERSION_TIMEOUT: Duration = Duration::from_secs(2);
const VERSION_OUTPUT_LIMIT: usize = 8 * 1024;

pub(super) fn resolve_tool(tool: &str) -> Option<PathBuf> {
    find_tool_path(&[tool])
}

fn version_args(tool: &str) -> Option<&'static [&'static str]> {
    let name = Path::new(tool).file_name()?.to_str()?;
    match name {
        // gofmt has no version flag; its version is tied to the Go toolchain.
        "gofmt" => None,
        "go" => Some(&["version"]),
        "gopls" => Some(&["version"]),
        _ => Some(&["--version"]),
    }
}

pub(super) fn probe_version(tool: &str, executable: &Path) -> Option<String> {
    probe_version_with_timeout(tool, executable, VERSION_TIMEOUT)
}

fn probe_version_with_timeout(tool: &str, executable: &Path, timeout: Duration) -> Option<String> {
    let args = version_args(tool)?;
    let mut child = Command::new(executable)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take().expect("piped stdout");
    let mut stderr = child.stderr.take().expect("piped stderr");
    if set_nonblocking(&stdout).is_err() || set_nonblocking(&stderr).is_err() {
        terminate(&mut child);
        return None;
    }
    let mut output = Vec::new();
    let mut error_output = Vec::new();
    let mut stdout_open = true;
    let mut stderr_open = true;
    let deadline = Instant::now() + timeout;
    let status = loop {
        drain(&mut stdout, &mut output, &mut stdout_open);
        drain(&mut stderr, &mut error_output, &mut stderr_open);
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(_) => {
                terminate(&mut child);
                return None;
            }
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            terminate(&mut child);
            return None;
        }
        let mut pollfds = Vec::with_capacity(2);
        if stdout_open {
            pollfds.push(libc::pollfd {
                fd: stdout.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            });
        }
        if stderr_open {
            pollfds.push(libc::pollfd {
                fd: stderr.as_raw_fd(),
                events: libc::POLLIN,
                revents: 0,
            });
        }
        if pollfds.is_empty() {
            std::thread::sleep(Duration::from_millis(10));
            continue;
        }
        let timeout_ms = remaining.as_millis().clamp(1, 50) as libc::c_int;
        let result = unsafe {
            libc::poll(
                pollfds.as_mut_ptr(),
                pollfds.len() as libc::nfds_t,
                timeout_ms,
            )
        };
        if result < 0 && io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
            terminate(&mut child);
            return None;
        }
    };
    drain(&mut stdout, &mut output, &mut stdout_open);
    drain(&mut stderr, &mut error_output, &mut stderr_open);
    if !status.success() {
        return None;
    }
    let text = if output.iter().any(|byte| !byte.is_ascii_whitespace()) {
        String::from_utf8_lossy(&output)
    } else {
        String::from_utf8_lossy(&error_output)
    };
    parse_version_output(&text)
}

fn set_nonblocking(stream: &impl AsRawFd) -> io::Result<()> {
    let fd = stream.as_raw_fd();
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
    if flags < 0 {
        return Err(io::Error::last_os_error());
    }
    if unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn drain(stream: &mut impl Read, output: &mut Vec<u8>, open: &mut bool) {
    if !*open {
        return;
    }
    let mut buffer = [0u8; 4096];
    loop {
        match stream.read(&mut buffer) {
            Ok(0) => {
                *open = false;
                break;
            }
            Ok(read) => {
                if output.len() < VERSION_OUTPUT_LIMIT {
                    let remaining = VERSION_OUTPUT_LIMIT - output.len();
                    output.extend_from_slice(&buffer[..read.min(remaining)]);
                }
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
            Err(_) => {
                *open = false;
                break;
            }
        }
    }
}

fn terminate(child: &mut Child) {
    let _ = child.kill();
    let _ = child.wait();
}

fn parse_version_output(text: &str) -> Option<String> {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    let version = line.chars().take(160).collect::<String>();
    (!version.is_empty()).then_some(version)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::PermissionsExt};

    #[test]
    fn version_output_uses_the_first_nonempty_line() {
        assert_eq!(
            parse_version_output("\n  rust-analyzer 1.2.3\nsecond line\n"),
            Some("rust-analyzer 1.2.3".to_owned())
        );
        assert_eq!(parse_version_output(" \n\t"), None);
    }

    #[test]
    fn probe_version_reads_stdout_or_stderr() {
        let directory = tempfile::tempdir().expect("tempdir");
        let script = directory.path().join("fake-lsp");
        fs::write(&script, "#!/bin/sh\necho 'fake-lsp 9.8.7'\n").expect("script");
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("chmod");
        assert_eq!(
            probe_version("fake-lsp", &script),
            Some("fake-lsp 9.8.7".to_owned())
        );

        let stderr = directory.path().join("stderr-lsp");
        fs::write(&stderr, "#!/bin/sh\necho 'stderr-lsp 1.0' >&2\n").expect("script");
        fs::set_permissions(&stderr, fs::Permissions::from_mode(0o755)).expect("chmod");
        assert_eq!(
            probe_version("stderr-lsp", &stderr),
            Some("stderr-lsp 1.0".to_owned())
        );
        assert_eq!(probe_version("gofmt", &script), None);

        let failing = directory.path().join("failing-lsp");
        fs::write(
            &failing,
            "#!/bin/sh\necho 'usage: unsupported --version' >&2\nexit 1\n",
        )
        .expect("script");
        fs::set_permissions(&failing, fs::Permissions::from_mode(0o755)).expect("chmod");
        assert_eq!(probe_version("failing-lsp", &failing), None);
    }

    #[test]
    fn resolve_tool_requires_an_executable_file() {
        let directory = tempfile::tempdir().expect("tempdir");
        let path = directory.path().join("non-executable-tool");
        fs::write(&path, "#!/bin/sh\n").expect("file");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).expect("chmod");
        let tool = path.to_string_lossy().into_owned();
        assert_eq!(resolve_tool(&tool), None);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("chmod");
        assert_eq!(resolve_tool(&tool), Some(path));
    }

    #[test]
    fn probe_version_drains_large_output_without_deadlock() {
        let directory = tempfile::tempdir().expect("tempdir");
        let script = directory.path().join("noisy-lsp");
        fs::write(
            &script,
            "#!/bin/sh\ndd if=/dev/zero bs=1024 count=128 2>/dev/null | tr '\\0' x\nprintf '\\nnoisy-lsp 2.0\\n'\n",
        )
        .expect("script");
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("chmod");
        let version = probe_version("noisy-lsp", &script).expect("version");
        assert_eq!(version.chars().count(), 160);
    }

    #[test]
    fn probe_version_times_out_hung_commands() {
        let directory = tempfile::tempdir().expect("tempdir");
        let script = directory.path().join("hung-lsp");
        fs::write(&script, "#!/bin/sh\nexec sleep 5\n").expect("script");
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).expect("chmod");
        let started = Instant::now();
        assert_eq!(
            probe_version_with_timeout("hung-lsp", &script, Duration::from_millis(100)),
            None
        );
        assert!(started.elapsed() < Duration::from_secs(1));
    }
}
