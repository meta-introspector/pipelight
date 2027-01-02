//! `pipelight remote run`

use std::time::Duration;

use crate::types::remote::Run;
use miette::{Error, Result};
use pipelight_remote::{DispatchRequest, RemoteConfig, RemoteProvider};

pub fn execute(options: &Run) -> Result<()> {
    let provider = RemoteProvider::parse(&options.provider)
        .ok_or_else(|| Error::msg(format!("unknown remote provider: {}", options.provider)))?;

    if provider == RemoteProvider::Local {
        return Err(Error::msg(
            "`local` is not a remote target; run the pipeline with `pipelight run`",
        ));
    }

    let Some(backend) = pipelight_remote::backend_for(provider) else {
        miette::bail!(
            "no backend implemented for remote provider: {}",
            options.provider
        );
    };

    let wait = options.wait && !options.no_wait;
    let config = RemoteConfig {
        provider,
        runner: options.runner.clone(),
        pipelight_ref: Some(options.pipelight_ref.clone()),
        repo: Some(options.repo.clone()),
        wait: Some(wait),
        timeout_secs: Some(options.timeout),
        ..Default::default()
    };

    let request = DispatchRequest {
        pipeline: options.pipeline.clone(),
        config,
        workflow: options.workflow.clone(),
        manifest: options.manifest.clone(),
    };

    let outcome = backend.dispatch(&request)?;

    if !wait {
        outcome.report();
        return Ok(());
    }

    let outcome = backend.wait(&request, &outcome, Duration::from_secs(options.timeout))?;

    match outcome.conclusion.as_deref() {
        Some("success") => Ok(()),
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
