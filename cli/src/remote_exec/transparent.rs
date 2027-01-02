//! Transparent remote handoff from `pipelight run`.

use std::path::PathBuf;
use std::time::Duration;

use miette::{Error, Result};
use pipelight_remote::{DispatchRequest, RemoteConfig, RemoteProvider};
use workflow::Pipeline;

use crate::types::Cli;

/// Run `pipeline` on a remote backend when one is configured.
///
/// A remote target is configured either per pipeline through
/// `options.remote` or globally with `PIPELIGHT_REMOTE=github-actions`.
/// `PIPELIGHT_REMOTE=local` (or an explicit `provider: local`) opts out and
/// keeps the pipeline on this machine.
pub fn maybe_run(pipeline: &Pipeline, args: &Cli) -> Result<Option<()>> {
    let Some(config) = resolve(pipeline, args)? else {
        return Ok(None);
    };

    if config.provider == RemoteProvider::Local {
        return Ok(None);
    }

    // Select the backend for the resolved provider. Only GitHub Actions is
    // built in; `Local` was handled above.
    let Some(backend) = pipelight_remote::backend_for(config.provider) else {
        return Ok(None);
    };

    let manifest = std::env::var("PIPELIGHT_REMOTE_MANIFEST")
        .ok()
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| config.manifest.as_ref().map(PathBuf::from))
        .unwrap_or_else(|| manifest_path(args));

    let workflow = config
        .workflow
        .as_ref()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(".github/workflows/pipelight-remote.yml"));

    let request = DispatchRequest {
        pipeline: pipeline.name.clone(),
        config: config.clone(),
        workflow,
        manifest,
    };

    let outcome = backend.dispatch(&request)?;

    let wait = config.wait.unwrap_or(true) && args.attach.as_deref() != Some("false");
    if !wait {
        outcome.report();
        return Ok(Some(()));
    }

    let outcome = backend.wait(
        &request,
        &outcome,
        Duration::from_secs(config.timeout_secs.unwrap_or(1800)),
    )?;

    match outcome.conclusion.as_deref() {
        Some("success") => Ok(Some(())),
        Some(conclusion) => {
            let suffix = outcome
                .url
                .as_deref()
                .map(|url| format!(": {url}"))
                .unwrap_or_default();
            Err(Error::msg(format!(
                "Remote workflow ended with `{conclusion}`{suffix}"
            )))
        }
        None => Err(Error::msg("Remote workflow did not report a conclusion")),
    }
}

fn resolve(pipeline: &Pipeline, _args: &Cli) -> Result<Option<RemoteConfig>> {
    let pipeline_remote = pipeline
        .options
        .as_ref()
        .and_then(|options| options.remote.clone());

    let env_provider = std::env::var("PIPELIGHT_REMOTE")
        .ok()
        .filter(|value| !value.is_empty());

    let Some(env_provider) = env_provider else {
        // Without a provider in the environment, a per-pipeline remote
        // configuration still works; environment overrides still apply.
        let Some(mut config) = pipeline_remote else {
            return Ok(None);
        };
        apply_env_overrides(&mut config);
        return Ok(Some(config));
    };

    if env_provider.eq_ignore_ascii_case("local") {
        return Ok(None);
    }

    let provider = RemoteProvider::parse(&env_provider).ok_or_else(|| {
        Error::msg(format!(
            "unknown PIPELIGHT_REMOTE provider: `{env_provider}` (expected github-actions or local)"
        ))
    })?;

    let mut config = pipeline_remote.unwrap_or_default();
    config.provider = provider;
    apply_env_overrides(&mut config);

    Ok(Some(config))
}

/// Apply `PIPELIGHT_REMOTE_*` overrides to a resolved configuration.
fn apply_env_overrides(config: &mut RemoteConfig) {
    if let Ok(value) = std::env::var("PIPELIGHT_REMOTE_RUNNER") {
        if !value.is_empty() {
            config.runner = Some(value);
        }
    }
    if let Ok(value) = std::env::var("PIPELIGHT_REMOTE_LABELS") {
        if !value.is_empty() {
            config.labels = Some(
                value
                    .split(',')
                    .map(|label| label.trim().to_owned())
                    .filter(|label| !label.is_empty())
                    .collect(),
            );
        }
    }
    if let Ok(value) = std::env::var("PIPELIGHT_REMOTE_WORKFLOW") {
        if !value.is_empty() {
            config.workflow = Some(value);
        }
    }
    if let Ok(value) = std::env::var("PIPELIGHT_REMOTE_REF") {
        if !value.is_empty() {
            config.pipelight_ref = Some(value);
        }
    }
    if let Ok(value) = std::env::var("PIPELIGHT_REMOTE_REPO") {
        if !value.is_empty() {
            config.repo = Some(value);
        }
    }
    if let Ok(value) = std::env::var("PIPELIGHT_REMOTE_TIMEOUT") {
        if let Ok(timeout) = value.parse::<u64>() {
            config.timeout_secs = Some(timeout);
        }
    }
    if matches!(
        std::env::var("PIPELIGHT_REMOTE_WAIT").as_deref(),
        Ok("0") | Ok("false")
    ) {
        config.wait = Some(false);
    }
}

fn manifest_path(args: &Cli) -> PathBuf {
    if let Some(config) = &args.config {
        return PathBuf::from(config);
    }

    crate::switch::globals::PORTAL
        .lock()
        .unwrap()
        .target
        .file_path
        .clone()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("pipelight.yml"))
}
