//! `pipelight remote install`

use crate::types::remote::Install;
use miette::{Error, Result};
use pipelight_remote::{install_github_actions, InstallOptions};

pub fn execute(options: &Install) -> Result<()> {
    let provider = pipelight_remote::RemoteProvider::parse(&options.provider).ok_or_else(|| {
        miette::Error::msg(format!(
            "unknown remote provider: {} (expected github-actions or local)",
            options.provider
        ))
    })?;
    if provider == pipelight_remote::RemoteProvider::Local {
        miette::bail!(
            "`remote install local` is not supported; install the GitHub Actions workflow with \
             `pipelight remote install github-actions`"
        );
    }

    let options = InstallOptions {
        workflow: options.workflow.clone(),
        action: options.action.clone(),
        manifest: options.manifest.clone(),
        runner: options.runner.clone(),
        labels: options.labels.clone(),
        self_hosted: options.self_hosted,
        schedule: options.schedule.clone(),
        branches: if options.branches.is_empty() {
            vec!["main".to_owned()]
        } else {
            options.branches.clone()
        },
        pipelight_repo: options.pipelight_repo.clone(),
        pipelight_ref: options.pipelight_ref.clone(),
        action_ref: options.action_ref.clone(),
        timeout_minutes: options.timeout_minutes,
        dry_run: options.dry_run,
        force: options.force,
    };

    let files = install_github_actions(&options).map_err(|error| Error::msg(error.to_string()))?;

    if options.dry_run {
        return Ok(());
    }

    println!("Installed GitHub Actions remote:");
    println!("  workflow: {}", files.workflow.display());
    println!("  action:   {}", files.action.display());
    println!();
    println!("Commit the workflow and action, then run a pipeline with:");
    println!("  pipelight remote run --pipeline <name>");
    println!();
    println!("Or set `options.remote` on a pipeline to hand it off automatically.");
    Ok(())
}
