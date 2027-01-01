//! Headless JCode adapter used by the compatibility prototype.
//!
//! JCode-specific command-line details stay here. Task tools are schemas only
//! and must be bridged to PLE by the caller, never executed locally.

use serde::{Deserialize, Serialize};
use std::{
    env,
    ffi::OsString,
    fmt,
    io::Read,
    path::PathBuf,
    process::{Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

static HOME_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone)]
pub struct JCodeConfig {
    pub executable: OsString,
    pub model: String,
    pub base_url: Option<String>,
    pub api_key: String,
    pub provider: String,
}

impl JCodeConfig {
    /// Read only runtime-injected settings. The key is never serialized or put in arguments.
    pub fn from_environment() -> Result<Self, ConfigError> {
        let executable = env::var_os("JCODE_BIN").unwrap_or_else(|| OsString::from("jcode"));
        let model = required_env("MODEL_NAME")?;
        let api_key = required_env("OPENAI_API_KEY")?;
        let base_url = env::var("OPENAI_BASE_URL")
            .ok()
            .filter(|v| !v.trim().is_empty());
        Ok(Self {
            executable,
            model,
            base_url,
            api_key,
            provider: "openai".into(),
        })
    }
}

fn required_env(name: &str) -> Result<String, ConfigError> {
    env::var(name)
        .ok()
        .filter(|v| !v.trim().is_empty())
        .ok_or_else(|| ConfigError::Missing(name.into()))
}

#[derive(Debug, Clone, Serialize)]
pub struct ToolSchema {
    pub name: String,
    pub description: String,
    pub input_schema: serde_json::Value,
}
#[derive(Debug, Clone)]
pub struct RunRequest {
    pub prompt: String,
    pub tools: Vec<ToolSchema>,
    pub timeout: Duration,
}
#[derive(Debug, Clone, Deserialize)]
pub struct RunResult {
    pub session_id: Option<String>,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub text: String,
    pub usage: Option<serde_json::Value>,
    pub run_usage: Option<serde_json::Value>,
}

#[derive(Debug)]
pub enum ConfigError {
    Missing(String),
}
impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing(name) => write!(f, "missing runtime variable {name}"),
        }
    }
}
impl std::error::Error for ConfigError {}

#[derive(Debug)]
pub enum RunError {
    Spawn(std::io::Error),
    Timeout(Duration),
    Exit { status: String, stderr: String },
    InvalidJson(serde_json::Error),
    EmptyText,
}
impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Spawn(e) => write!(f, "JCode process failed to start: {e}"),
            Self::Timeout(d) => write!(f, "JCode timed out after {d:?}"),
            Self::Exit { status, stderr } => {
                write!(f, "JCode exited with status {status}: {stderr}")
            }
            Self::InvalidJson(_) => write!(f, "JCode returned invalid JSON"),
            Self::EmptyText => write!(f, "JCode returned no final text"),
        }
    }
}
impl std::error::Error for RunError {}

pub struct JCodeRunner {
    config: JCodeConfig,
}
impl JCodeRunner {
    pub fn new(config: JCodeConfig) -> Self {
        Self { config }
    }
    pub async fn run(&self, request: RunRequest) -> Result<RunResult, RunError> {
        let config = self.config.clone();
        tokio::task::spawn_blocking(move || run_blocking(config, request))
            .await
            .map_err(|e| RunError::Exit {
                status: "join failure".into(),
                stderr: e.to_string(),
            })?
    }
}

fn run_blocking(config: JCodeConfig, request: RunRequest) -> Result<RunResult, RunError> {
    let home = fresh_home().map_err(RunError::Spawn)?;
    let prompt = if request.tools.is_empty() {
        request.prompt
    } else {
        format!(
            "{}\n\nAvailable PLE tools (invoke through the harness): {}",
            request.prompt,
            serde_json::to_string(&request.tools).unwrap_or_default()
        )
    };
    let mut command = Command::new(&config.executable);
    command.args([
        "--quiet",
        "--no-update",
        "--no-selfdev",
        "--provider",
        &config.provider,
        "--model",
        &config.model,
        "run",
        "--json",
        &prompt,
    ]);
    command
        .env("JCODE_HOME", &home)
        .env("OPENAI_API_KEY", &config.api_key);
    if let Some(url) = config.base_url {
        command.env("OPENAI_BASE_URL", url);
    }
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(RunError::Spawn)?;
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait().map_err(RunError::Spawn)? {
            let mut stdout = Vec::new();
            let mut stderr = Vec::new();
            if let Some(mut p) = child.stdout.take() {
                p.read_to_end(&mut stdout).map_err(RunError::Spawn)?;
            }
            if let Some(mut p) = child.stderr.take() {
                p.read_to_end(&mut stderr).map_err(RunError::Spawn)?;
            }
            let _ = std::fs::remove_dir_all(&home);
            if !status.success() {
                return Err(RunError::Exit {
                    status: status.to_string(),
                    stderr: String::from_utf8_lossy(&stderr).into_owned(),
                });
            }
            let result: RunResult =
                serde_json::from_slice(&stdout).map_err(RunError::InvalidJson)?;
            if result.text.trim().is_empty() {
                return Err(RunError::EmptyText);
            }
            return Ok(result);
        }
        if started.elapsed() >= request.timeout {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_dir_all(&home);
            return Err(RunError::Timeout(request.timeout));
        }
        thread::sleep(Duration::from_millis(10));
    }
}

fn fresh_home() -> std::io::Result<PathBuf> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let path = env::temp_dir().join(format!(
        "ple-jcode-{stamp}-{}-{}",
        std::process::id(),
        HOME_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&path)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fresh_homes_are_distinct() {
        let a = fresh_home().unwrap();
        let b = fresh_home().unwrap();
        assert_ne!(a, b);
        std::fs::remove_dir_all(a).unwrap();
        std::fs::remove_dir_all(b).unwrap();
    }
    #[test]
    fn config_requires_runtime_credentials() {
        assert!(required_env("__PLE_JCODE_TEST_MISSING__").is_err());
    }
}
