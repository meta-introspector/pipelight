//! GitHub Actions backend.
//!
//! The backend uses the `gh` CLI for authentication, dispatch, log streaming
//! and status polling. It deliberately does not talk to the REST API directly:
//! `gh` handles token discovery, enterprise hosts and pagination.

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::backend::{Backend, DispatchOutcome, DispatchRequest};
use crate::error::RemoteError;

/// GitHub Actions backend.
#[derive(Debug, Clone, Copy, Default)]
pub struct GitHubActions;

impl Backend for GitHubActions {
    fn name(&self) -> &'static str {
        "github-actions"
    }

    fn dispatch(&self, request: &DispatchRequest) -> Result<DispatchOutcome, RemoteError> {
        let repo = repository()?;
        let workflow = workflow_name(&request.workflow)?;
        ensure_workflow(&repo, &workflow)?;

        let mut command = gh_command();
        command.args(["workflow", "run", workflow.as_str(), "-R", repo.as_str()]);
        command
            .arg("-f")
            .arg(format!("pipeline={}", request.pipeline));
        command
            .arg("-f")
            .arg(format!("manifest={}", request.manifest.display()));
        if let Some(runner) = request.config.runner.as_deref() {
            command.arg("-f").arg(format!("runner={runner}"));
        }
        if let Some(reference) = request.config.pipelight_ref.as_deref() {
            command.arg("-f").arg(format!("pipelight_ref={reference}"));
        }
        if let Some(source_repo) = request.config.repo.as_deref() {
            command
                .arg("-f")
                .arg(format!("pipelight_repo={source_repo}"));
        }

        let output = command.output().map_err(|error| RemoteError::Gh {
            message: format!("failed to run `gh workflow run`: {error}"),
        })?;

        if !output.status.success() {
            return Err(RemoteError::Gh {
                message: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            });
        }

        let stdout = String::from_utf8_lossy(&output.stdout);
        let (parsed_id, parsed_url) = parse_run_link(&stdout);
        let (run_id, url) = match (parsed_id, parsed_url) {
            (Some(run_id), url) => (Some(run_id), url),
            _ => run_list_latest(&repo, &workflow),
        };

        Ok(DispatchOutcome {
            run_id,
            url,
            conclusion: None,
            waited: false,
        })
    }

    fn wait(
        &self,
        _request: &DispatchRequest,
        outcome: &DispatchOutcome,
        timeout: Duration,
    ) -> Result<DispatchOutcome, RemoteError> {
        let run_id = outcome.run_id.clone().ok_or_else(|| RemoteError::Gh {
            message: "could not determine the remote run id".to_owned(),
        })?;

        let mut watch = gh_command()
            .args(["run", "watch", run_id.as_str()])
            .stdin(Stdio::inherit())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|error| RemoteError::Gh {
                message: format!("failed to run `gh run watch`: {error}"),
            })?;

        let started = Instant::now();
        loop {
            match watch.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) => {
                    if started.elapsed() >= timeout {
                        let _ = watch.kill();
                        let _ = watch.wait();
                        return Err(RemoteError::Timeout(format!(
                            "run {run_id} did not finish within {} seconds",
                            timeout.as_secs()
                        )));
                    }
                    std::thread::sleep(Duration::from_millis(500));
                }
                Err(error) => {
                    return Err(RemoteError::Gh {
                        message: format!("failed while watching run {run_id}: {error}"),
                    });
                }
            }
        }

        // `gh run watch` streams logs but its exit status is not a reliable
        // conclusion across versions, so ask the API for the final state.
        let view = gh_command()
            .args([
                "run",
                "view",
                run_id.as_str(),
                "--json",
                "conclusion,status,url",
            ])
            .output()
            .map_err(|error| RemoteError::Gh {
                message: format!("failed to query run {run_id}: {error}"),
            })?;

        if !view.status.success() {
            return Err(RemoteError::Gh {
                message: String::from_utf8_lossy(&view.stderr).trim().to_owned(),
            });
        }

        let value: serde_json::Value =
            serde_json::from_slice(&view.stdout).map_err(|error| RemoteError::Gh {
                message: format!("invalid `gh run view` output: {error}"),
            })?;

        let status = value
            .get("status")
            .and_then(|value| value.as_str())
            .unwrap_or_default();
        let conclusion = value
            .get("conclusion")
            .and_then(|value| value.as_str())
            .unwrap_or_default();
        let url = value
            .get("url")
            .and_then(|value| value.as_str())
            .map(ToOwned::to_owned)
            .or_else(|| outcome.url.clone());

        if status != "completed" || conclusion.is_empty() {
            return Err(RemoteError::NoConclusion);
        }

        Ok(DispatchOutcome {
            run_id: Some(run_id),
            url,
            conclusion: Some(conclusion.to_owned()),
            waited: true,
        })
    }
}

fn gh_command() -> Command {
    let mut command = Command::new("gh");
    command.env("NO_COLOR", "1");
    command
}

fn repository() -> Result<String, RemoteError> {
    if let Ok(repo) = std::env::var("GITHUB_REPOSITORY") {
        if !repo.trim().is_empty() {
            return Ok(repo.trim().to_owned());
        }
    }

    let output = gh_command()
        .args([
            "repo",
            "view",
            "--json",
            "nameWithOwner",
            "-q",
            ".nameWithOwner",
        ])
        .output()
        .map_err(|error| RemoteError::Gh {
            message: format!("failed to run `gh repo view`: {error}"),
        })?;

    if !output.status.success() {
        return Err(RemoteError::Gh {
            message: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        });
    }

    let repo = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if repo.is_empty() {
        return Err(RemoteError::MissingGh);
    }
    Ok(repo)
}

fn workflow_name(path: &Path) -> Result<String, RemoteError> {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(ToOwned::to_owned)
        .filter(|name| !name.is_empty())
        .ok_or_else(|| RemoteError::Gh {
            message: format!("invalid workflow path: {}", path.display()),
        })
}

fn ensure_workflow(repo: &str, workflow: &str) -> Result<(), RemoteError> {
    let output = gh_command()
        .args([
            "workflow",
            "list",
            "--workflow",
            workflow,
            "--json",
            "name,id",
            "-R",
            repo,
        ])
        .output()
        .map_err(|error| RemoteError::Gh {
            message: format!("failed to run `gh workflow list`: {error}"),
        })?;

    if !output.status.success() {
        return Err(RemoteError::Gh {
            message: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        });
    }

    let value: serde_json::Value =
        serde_json::from_slice(&output.stdout).map_err(|error| RemoteError::Gh {
            message: format!("invalid `gh workflow list` output: {error}"),
        })?;

    let found = value
        .as_array()
        .map(|workflows| !workflows.is_empty())
        .unwrap_or(false);

    if found {
        Ok(())
    } else {
        Err(RemoteError::WorkflowNotFound(workflow.to_owned()))
    }
}

fn run_list_latest(repo: &str, workflow: &str) -> (Option<String>, Option<String>) {
    let output = gh_command()
        .args([
            "run",
            "list",
            "--workflow",
            workflow,
            "--limit",
            "1",
            "--json",
            "databaseId,url",
            "-R",
            repo,
        ])
        .output();

    let Ok(output) = output else {
        return (None, None);
    };
    if !output.status.success() {
        return (None, None);
    }

    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&output.stdout) else {
        return (None, None);
    };
    let Some(run) = value.as_array().and_then(|runs| runs.first()) else {
        return (None, None);
    };

    let run_id = run
        .get("databaseId")
        .and_then(|value| value.as_u64())
        .map(|id| id.to_string());
    let url = run
        .get("url")
        .and_then(|value| value.as_str())
        .map(ToOwned::to_owned);
    (run_id, url)
}

/// Extract the run id and URL from `gh workflow run` output.
fn parse_run_link(output: &str) -> (Option<String>, Option<String>) {
    for line in output.lines() {
        let Some(index) = line.find("https://github.com/") else {
            continue;
        };
        let rest = &line[index..];
        let url: String = rest
            .chars()
            .take_while(|character| !character.is_whitespace() && *character != '"')
            .collect();
        let Some(run_tail) = url.split("/runs/").nth(1) else {
            continue;
        };
        let digits: String = run_tail
            .chars()
            .take_while(|character| character.is_ascii_digit())
            .collect();
        if !digits.is_empty() {
            return (Some(digits), Some(url));
        }
    }
    (None, None)
}

#[cfg(test)]
mod tests {
    use super::parse_run_link;

    #[test]
    fn parses_run_id_and_url() {
        let output =
            "Created workflow dispatch event: https://github.com/owner/repo/actions/runs/12345\n";
        let (id, url) = parse_run_link(output);
        assert_eq!(id.as_deref(), Some("12345"));
        assert_eq!(
            url.as_deref(),
            Some("https://github.com/owner/repo/actions/runs/12345")
        );
    }

    #[test]
    fn returns_none_without_run_link() {
        assert_eq!(parse_run_link("nothing useful"), (None, None));
    }
}
