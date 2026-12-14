//! Shared executable discovery and bounded version probes for setup/doctor.

use std::{
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use anvil_lsp_client::find_tool_path;

const VERSION_TIMEOUT: Duration = Duration::from_secs(2);
const VERSION_OUTPUT_LIMIT: usize = 8 * 1024;

pub(super) fn resolve_tool(tool: &str) -> Option<PathBuf> {
    find_tool_path(&[tool])
}
fn read_bounded<R: Read>(mut reader: R) -> Vec<u8> {
    let mut output = Vec::new();
    let mut buffer = [0u8; 4096];
    loop {
        match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => {
                if output.len() < VERSION_OUTPUT_LIMIT {
                    let remaining = VERSION_OUTPUT_LIMIT - output.len();
                    output.extend_from_slice(&buffer[..read.min(remaining)]);
                }
            }
            Err(_) => break,
        }
    }
    output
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
    let args = version_args(tool)?;
    let mut child = Command::new(executable)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    let stdout = child.stdout.take().expect("piped stdout");
    let stderr = child.stderr.take().expect("piped stderr");
    let stdout_reader = thread::spawn(move || read_bounded(stdout));
    let stderr_reader = thread::spawn(move || read_bounded(stderr));
    let deadline = Instant::now() + VERSION_TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    let stdout = stdout_reader.join().unwrap_or_default();
    let stderr = stderr_reader.join().unwrap_or_default();
    if !status?.success() {
        return None;
    }
    let text = if stdout.iter().any(|byte| !byte.is_ascii_whitespace()) {
        String::from_utf8_lossy(&stdout)
    } else {
        String::from_utf8_lossy(&stderr)
    };
    parse_version_output(&text)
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
}
