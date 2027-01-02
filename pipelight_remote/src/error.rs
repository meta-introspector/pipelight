//! Errors produced by remote execution.

use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum RemoteError {
    #[error("the `gh` CLI is required for GitHub Actions remote execution")]
    MissingGh,
    #[error("`gh` command failed: {message}")]
    Gh { message: String },
    #[error("workflow `{0}` was not found in the repository; run `pipelight remote install github-actions` first")]
    WorkflowNotFound(String),
    #[error("remote run timed out after {0}")]
    Timeout(String),
    #[error("remote workflow ended with conclusion `{conclusion}`")]
    Failed {
        conclusion: String,
        #[allow(dead_code)]
        url: Option<String>,
    },
    #[error("remote workflow did not finish reporting a conclusion")]
    NoConclusion,
    #[error("remote output file already exists: {0}")]
    Exists(String),
    #[error("invalid remote configuration: {0}")]
    Invalid(String),
    #[error("I/O error on {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
}

impl RemoteError {
    /// Build an I/O error that includes the path that failed.
    pub fn io(path: impl AsRef<Path>, source: std::io::Error) -> Self {
        Self::Io {
            path: path.as_ref().display().to_string(),
            source,
        }
    }
}

impl miette::Diagnostic for RemoteError {}
