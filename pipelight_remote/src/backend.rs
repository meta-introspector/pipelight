//! Remote configuration and the backend abstraction.

use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::error::RemoteError;

/// The remote builder that should execute a pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RemoteProvider {
    /// GitHub Actions, dispatched through `gh`.
    #[default]
    #[serde(rename = "github-actions")]
    GitHubActions,
    /// Run the pipeline locally (useful as an explicit opt-out).
    Local,
}

impl RemoteProvider {
    /// Parse a provider name from a CLI flag or configuration value.
    pub fn parse(value: &str) -> Option<Self> {
        match value
            .trim()
            .to_ascii_lowercase()
            .replace(['-', '_'], "")
            .as_str()
        {
            "githubactions" | "github" | "gha" => Some(Self::GitHubActions),
            "local" => Some(Self::Local),
            _ => None,
        }
    }

    /// The canonical provider name.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::GitHubActions => "github-actions",
            Self::Local => "local",
        }
    }
}

/// Configuration for one pipeline or for a remote command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case", deny_unknown_fields)]
pub struct RemoteConfig {
    /// Remote builder to use.
    pub provider: RemoteProvider,
    /// GitHub Actions workflow file (relative to the repository root).
    pub workflow: Option<String>,
    /// Runner label. For GitHub Actions this is the value of the `runner`
    /// workflow input.
    pub runner: Option<String>,
    /// Runner labels for self-hosted runners.
    pub labels: Option<Vec<String>>,
    /// Git ref of the pipelight source to build/run.
    pub pipelight_ref: Option<String>,
    /// Repository containing the pipelight source.
    pub repo: Option<String>,
    /// Pipelight manifest used inside the workflow.
    pub manifest: Option<String>,
    /// Whether `pipelight run` should wait for the remote result.
    pub wait: Option<bool>,
    /// Remote wait timeout in seconds.
    pub timeout_secs: Option<u64>,
}

impl Default for RemoteConfig {
    fn default() -> Self {
        Self {
            provider: RemoteProvider::GitHubActions,
            workflow: None,
            runner: None,
            labels: None,
            pipelight_ref: None,
            repo: None,
            manifest: None,
            wait: Some(true),
            timeout_secs: Some(1800),
        }
    }
}

/// A request to hand a pipeline to a remote backend.
#[derive(Debug, Clone)]
pub struct DispatchRequest {
    /// Pipeline name (or `all` to run the whole manifest).
    pub pipeline: String,
    /// Resolved remote configuration.
    pub config: RemoteConfig,
    /// GitHub Actions workflow file, relative to the repository root.
    pub workflow: PathBuf,
    /// Pipelight manifest passed to the remote action.
    pub manifest: PathBuf,
}

/// Result of dispatching (and optionally waiting for) a remote run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatchOutcome {
    /// GitHub Actions run id, when the backend could determine it.
    pub run_id: Option<String>,
    /// Web URL for the remote run.
    pub url: Option<String>,
    /// Final conclusion, once known (`success`, `failure`, ...).
    pub conclusion: Option<String>,
    /// Whether the backend waited for completion.
    pub waited: bool,
}

impl DispatchOutcome {
    /// Print a human-readable summary for asynchronous dispatches.
    pub fn report(&self) {
        match (&self.url, &self.run_id) {
            (Some(url), _) => println!("Remote run: {url}"),
            (None, Some(run_id)) => println!("Remote run id: {run_id}"),
            (None, None) => println!("Remote run dispatched."),
        }
    }
}

/// A remote execution backend.
///
/// Implementations should make the handoff transparent: dispatch, stream or
/// expose logs, and report a conclusion that the CLI can turn into an exit
/// status. New providers only need to implement this trait and be selected by
/// [`RemoteProvider::parse`].
pub trait Backend: Send + Sync {
    /// Backend name used in errors and output.
    fn name(&self) -> &'static str;

    /// Dispatch a run without waiting for it.
    fn dispatch(&self, request: &DispatchRequest) -> Result<DispatchOutcome, RemoteError>;

    /// Wait for an already dispatched run and refresh its conclusion.
    fn wait(
        &self,
        request: &DispatchRequest,
        outcome: &DispatchOutcome,
        timeout: Duration,
    ) -> Result<DispatchOutcome, RemoteError>;
}

/// Default timeout used when a remote configuration does not specify one.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(1800);

/// Convert a configuration timeout into a `Duration`.
pub fn timeout(config: &RemoteConfig) -> Duration {
    config
        .timeout_secs
        .map(Duration::from_secs)
        .unwrap_or(DEFAULT_TIMEOUT)
}
