//! Per-session gateway process and client ownership.

use std::{
    env,
    ffi::OsStr,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use anvil_ipc::{ClientError, GatewayClient};
use sha2::{Digest, Sha256};

/// A running gateway child plus its socket path.
pub struct GatewaySession {
    child: Child,
    socket: Option<PathBuf>,
    worker_token: [u8; 32],
    lsp_token: [u8; 32],
    initial_worker: Option<GatewayClient>,
    stopped: bool,
}

impl GatewaySession {
    /// Start `anvil-gateway` for `workspace` and return a handshaken client.
    pub fn start(workspace: &Path) -> Result<(Self, GatewayClient), String> {
        let workspace = workspace
            .canonicalize()
            .map_err(|error| format!("workspace {}: {error}", workspace.display()))?;
        if !workspace.is_dir() {
            return Err(format!(
                "workspace is not a directory: {}",
                workspace.display()
            ));
        }
        let binary = gateway_binary();
        let token = random_token()?;
        let worker_token = random_token()?;
        let lsp_token = random_token()?;
        let hash = hex(&Sha256::digest(token));
        let worker_hash = hex(&Sha256::digest(worker_token));
        let lsp_hash = hex(&Sha256::digest(lsp_token));
        let socket = socket_path()?;
        let socket_arg = socket.to_string_lossy().into_owned();
        let workspace_arg = workspace.to_string_lossy().into_owned();
        let gateway_stderr = env::var_os("ANVIL_GATEWAY_LOG")
            .and_then(|path| File::create(path).ok())
            .map(Stdio::from)
            .unwrap_or_else(Stdio::null);
        let mut command = Command::new(&binary);
        command
            .arg("-socket")
            .arg(&socket_arg)
            .arg("-workspace")
            .arg(&workspace_arg)
            .arg("-plugin-id")
            .arg("anvil-tui")
            .arg("-token-sha256")
            .arg(&hash)
            // -lsp-token-sha256 remains the file-worker token for
            // compatibility; LSP workers use the restricted control token.
            .arg("-lsp-token-sha256")
            .arg(&worker_hash)
            .env("ANVIL_LSP_CONTROL_TOKEN_SHA256", &lsp_hash)
            .arg("-allow-read")
            .arg("-allow-write")
            .arg("-no-sandbox-lsp")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(gateway_stderr);
        if let Some(runner) = gateway_runner(&binary) {
            command.arg("-allow-exec").arg("-exec-runner").arg(runner);
        }
        let child = command
            .spawn()
            .map_err(|error| format!("start {}: {error}", binary.display()))?;
        let mut session = Self {
            child,
            socket: Some(socket),
            worker_token,
            lsp_token,
            initial_worker: None,
            stopped: false,
        };
        let result = (|| {
            let client = session.connect(&token)?;
            let worker_client = session.connect(&worker_token)?;
            session.initial_worker = Some(worker_client);
            Ok(client)
        })();
        match result {
            Ok(client) => Ok((session, client)),
            Err(error) => {
                session.stop();
                Err(error)
            }
        }
    }

    /// Start the fetch-only installer role for one allowed host.
    pub fn start_installer(workspace: &Path, host: &str) -> Result<(Self, GatewayClient), String> {
        if host.is_empty() || host.chars().any(char::is_whitespace) {
            return Err("installer host is required".to_owned());
        }
        Self::start_installer_mode(workspace, Some(host))
    }

    /// Start an installer role for local package files only.
    pub fn start_local_installer(workspace: &Path) -> Result<(Self, GatewayClient), String> {
        Self::start_installer_mode(workspace, None)
    }

    fn start_installer_mode(
        workspace: &Path,
        host: Option<&str>,
    ) -> Result<(Self, GatewayClient), String> {
        let workspace = workspace
            .canonicalize()
            .map_err(|error| format!("workspace {}: {error}", workspace.display()))?;
        let binary = gateway_binary();
        let token = random_token()?;
        let hash = hex(&Sha256::digest(token));
        let socket = socket_path()?;
        let gateway_stderr = env::var_os("ANVIL_GATEWAY_LOG")
            .and_then(|path| File::create(path).ok())
            .map(Stdio::from)
            .unwrap_or_else(Stdio::null);
        let mut command = Command::new(&binary);
        command
            .arg("-socket")
            .arg(socket.to_string_lossy().as_ref())
            .arg("-workspace")
            .arg(workspace.to_string_lossy().as_ref())
            .arg("-plugin-id")
            .arg("anvil-installer")
            .arg("-role")
            .arg("installer")
            .arg("-token-sha256")
            .arg(&hash);
        if let Some(host) = host {
            command.arg("-allow-fetch").arg("-fetch-allow").arg(host);
        }
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(gateway_stderr);
        let child = command
            .spawn()
            .map_err(|error| format!("start {}: {error}", binary.display()))?;
        let mut session = Self {
            child,
            socket: Some(socket),
            worker_token: [0; 32],
            lsp_token: [0; 32],
            initial_worker: None,
            stopped: false,
        };
        let client = match session.connect(&token) {
            Ok(client) => client,
            Err(error) => {
                session.stop();
                return Err(error);
            }
        };
        Ok((session, client))
    }

    /// Open a fresh authenticated file-worker connection.
    pub fn connect_worker(&mut self) -> Result<GatewayClient, String> {
        if let Some(client) = self.initial_worker.take() {
            return Ok(client);
        }
        let token = self.worker_token;
        self.connect(&token)
    }

    /// Open a fresh authenticated LSP connection.
    pub fn connect_lsp(&mut self) -> Result<GatewayClient, String> {
        let control = self.lsp_token;
        match self.connect(&control) {
            Ok(client) => Ok(client),
            Err(control_error) => {
                // Older gateways only know the worker token. A new gateway
                // rejects lsp.start for that token when a control token is
                // configured, so this fallback cannot elevate.
                let worker = self.worker_token;
                self.connect(&worker).map_err(|_| control_error)
            }
        }
    }

    fn connect(&mut self, token: &[u8; 32]) -> Result<GatewayClient, String> {
        let socket = self
            .socket
            .clone()
            .ok_or_else(|| "gateway stopped".to_owned())?;
        let mut last_error = String::new();
        for _ in 0..100 {
            if let Some(status) = self
                .child
                .try_wait()
                .map_err(|error| format!("gateway status: {error}"))?
            {
                self.stopped = true;
                self.remove_socket();
                return Err(format!("gateway exited with {status}"));
            }
            match GatewayClient::connect(&socket, token) {
                Ok(client) => return Ok(client),
                Err(error) => {
                    if !connect_error_is_retryable(&error) {
                        return Err(error.to_string());
                    }
                    last_error = error.to_string();
                }
            }
            thread::sleep(Duration::from_millis(20));
        }
        Err(format!("gateway did not become ready: {last_error}"))
    }

    /// Ask the gateway to exit, then kill it after `timeout`.
    pub fn shutdown_gracefully(&mut self, timeout: Duration) -> bool {
        if self.stopped {
            return true;
        }
        #[cfg(unix)]
        {
            use nix::{
                sys::signal::{Signal, kill},
                unistd::Pid,
            };
            let Ok(pid) = i32::try_from(self.child.id()) else {
                self.stop();
                return false;
            };
            if kill(Pid::from_raw(pid), Signal::SIGTERM).is_err() {
                self.stop();
                return false;
            }
        }
        #[cfg(not(unix))]
        {
            self.stop();
            return false;
        }
        let deadline = Instant::now() + timeout;
        loop {
            match self.child.try_wait() {
                Ok(Some(_)) => {
                    self.stopped = true;
                    self.remove_socket();
                    return true;
                }
                Ok(None) => {}
                Err(_) => break,
            }
            if Instant::now() >= deadline {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        self.stop();
        false
    }

    fn stop(&mut self) {
        if self.stopped {
            return;
        }
        self.stopped = true;
        let _ = self.child.kill();
        let _ = self.child.wait();
        self.remove_socket();
    }

    fn remove_socket(&mut self) {
        if let Some(socket) = self.socket.take() {
            let _ = std::fs::remove_file(socket);
        }
    }
}

impl Drop for GatewaySession {
    fn drop(&mut self) {
        self.stop();
    }
}

fn gateway_binary() -> PathBuf {
    let explicit = env::var_os("ANVIL_GATEWAY").map(PathBuf::from);
    let binary_dir = env::current_exe()
        .ok()
        .and_then(|executable| executable.parent().map(Path::to_path_buf));
    gateway_binary_from(
        explicit.as_deref(),
        binary_dir.as_deref(),
        env::var_os("PATH").as_deref(),
    )
}

fn gateway_binary_from(
    explicit: Option<&Path>,
    binary_dir: Option<&Path>,
    path: Option<&OsStr>,
) -> PathBuf {
    if let Some(explicit) = explicit {
        return explicit.to_path_buf();
    }
    anvil_process::find_executable_with_path("anvil-gateway", None, binary_dir, path)
        .unwrap_or_else(|| PathBuf::from("anvil-gateway"))
}

fn gateway_runner(binary: &Path) -> Option<PathBuf> {
    let explicit = env::var_os("ANVIL_EXEC_RUNNER").map(PathBuf::from);
    gateway_runner_from(binary, explicit.as_deref(), env::var_os("PATH").as_deref())
}

fn gateway_runner_from(
    binary: &Path,
    explicit: Option<&Path>,
    path: Option<&OsStr>,
) -> Option<PathBuf> {
    anvil_process::find_executable_with_path("anvil-exec-runner", explicit, binary.parent(), path)
}

fn random_token() -> Result<[u8; 32], String> {
    let mut token = [0u8; 32];
    File::open("/dev/urandom")
        .and_then(|mut file| file.read_exact(&mut token))
        .map_err(|error| format!("read /dev/urandom: {error}"))?;
    Ok(token)
}

fn socket_path() -> Result<PathBuf, String> {
    let suffix = random_token()?;
    Ok(env::temp_dir().join(format!(
        "anvil-tui-{}-{}.sock",
        std::process::id(),
        hex(&suffix[..8])
    )))
}

fn hex(bytes: &[u8]) -> String {
    let mut result = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        let _ = write!(result, "{byte:02x}");
    }
    result
}

fn connect_error_is_retryable(error: &ClientError) -> bool {
    matches!(error, ClientError::Io(_) | ClientError::Frame(_))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn write_executable(path: &Path) {
        use std::os::unix::fs::PermissionsExt;

        std::fs::write(path, b"").expect("write executable");
        let mut permissions = std::fs::metadata(path).expect("metadata").permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(path, permissions).expect("mode");
    }

    #[test]
    fn rpc_rejections_are_not_retried() {
        assert!(!connect_error_is_retryable(&ClientError::Rpc {
            code: -32001,
            message: "unauthorized".to_owned(),
        }));
        assert!(connect_error_is_retryable(&ClientError::Io(
            std::io::ErrorKind::ConnectionRefused
        )));
    }

    #[test]
    fn control_token_failure_falls_back_to_worker_without_retry_delay() {
        let directory = tempfile::tempdir().expect("tempdir");
        let socket = directory.path().join("gateway.sock");
        let listener = anvil_ipc::Listener::bind(&socket).expect("bind fake gateway");
        let server = std::thread::spawn(move || {
            const WORKER_TOKEN: &str = "AgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgI";
            for _ in 0..101 {
                let mut connection = listener.accept().expect("accept");
                let frame = connection.recv().expect("recv").expect("frame");
                let request: serde_json::Value = serde_json::from_slice(&frame).expect("request");
                let worker = request["params"]["token"] == WORKER_TOKEN;
                let response = if worker {
                    serde_json::json!({
                        "jsonrpc": "2.0",
                        "id": request["id"],
                        "result": {"ok": true},
                    })
                } else {
                    serde_json::json!({
                        "jsonrpc": "2.0",
                        "id": request["id"],
                        "error": {"code": -32001, "message": "unauthorized"},
                    })
                };
                connection
                    .send(&serde_json::to_vec(&response).expect("response"))
                    .expect("send");
                if worker {
                    return;
                }
            }
            panic!("worker token never observed");
        });
        let child = Command::new("sh")
            .args(["-c", "sleep 5"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("test child");
        let mut session = GatewaySession {
            child,
            socket: Some(socket),
            worker_token: [2; 32],
            lsp_token: [1; 32],
            initial_worker: None,
            stopped: false,
        };
        let started = Instant::now();
        let _client = session.connect_lsp().expect("worker fallback");
        let elapsed = started.elapsed();
        server.join().expect("fake gateway");
        drop(session);
        assert!(
            elapsed < Duration::from_millis(500),
            "worker fallback took {elapsed:?}"
        );
    }

    #[test]
    fn path_resolved_gateway_finds_runner_beside_it() {
        let directory = tempfile::tempdir().expect("tempdir");
        let gateway = directory.path().join("anvil-gateway");
        let runner = directory.path().join("anvil-exec-runner");
        write_executable(&gateway);
        write_executable(&runner);
        let path = directory.path().as_os_str();

        let binary = gateway_binary_from(None, None, Some(path));
        assert_eq!(binary, gateway);
        assert_eq!(gateway_runner_from(&binary, None, Some(path)), Some(runner));
    }

    #[test]
    fn gateway_without_runner_does_not_report_exec() {
        let directory = tempfile::tempdir().expect("tempdir");
        let gateway = directory.path().join("anvil-gateway");
        write_executable(&gateway);
        let binary = gateway_binary_from(None, Some(directory.path()), None);
        assert_eq!(binary, gateway);
        assert_eq!(gateway_runner_from(&binary, None, None), None);
    }

    fn wait_for(path: &Path) {
        let deadline = Instant::now() + Duration::from_secs(1);
        while !path.exists() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
        }
        assert!(path.exists(), "child did not become ready");
    }

    fn test_session(shell: &str, marker: &Path) -> (GatewaySession, PathBuf) {
        let socket = marker.with_extension("sock");
        std::fs::write(&socket, b"stale").expect("socket marker");
        let child = Command::new("sh")
            .args(["-c", shell, "sh"])
            .arg(marker)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("test child");
        wait_for(marker);
        (
            GatewaySession {
                child,
                socket: Some(socket.clone()),
                worker_token: [0; 32],
                lsp_token: [0; 32],
                initial_worker: None,
                stopped: false,
            },
            socket,
        )
    }

    #[test]
    fn graceful_shutdown_waits_and_removes_socket_once() {
        let directory = tempfile::tempdir().expect("tempdir");
        let marker = directory.path().join("ready");
        let graceful = marker.with_extension("graceful");
        let (mut session, socket) = test_session(
            "trap 'echo graceful > \"$1.graceful\"; exit 0' TERM; echo ready > \"$1\"; while :; do sleep 0.01; done",
            &marker,
        );
        assert!(session.shutdown_gracefully(Duration::from_secs(1)));
        assert!(graceful.exists());
        assert!(session.shutdown_gracefully(Duration::from_secs(1)));
        assert!(!socket.exists());
        session.stop();
        session.stop();
    }

    #[test]
    fn timeout_falls_back_to_kill_and_wait() {
        let directory = tempfile::tempdir().expect("tempdir");
        let marker = directory.path().join("ready");
        let (mut session, socket) =
            test_session("trap '' TERM; echo ready > \"$1\"; sleep 5", &marker);
        let started = Instant::now();
        assert!(!session.shutdown_gracefully(Duration::from_millis(30)));
        assert!(started.elapsed() < Duration::from_secs(1));
        assert!(!socket.exists());
        session.stop();
    }
}
