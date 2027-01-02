//! Installer for the GitHub Actions workflow and composite action.
//!
//! The generated action builds pipelight from source (or reuses a cached
//! binary) and runs a pipelight command, so the workflow itself is a thin
//! dispatcher. The installer deliberately writes repository-relative paths.

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::RemoteError;

pub const DEFAULT_WORKFLOW: &str = ".github/workflows/pipelight-remote.yml";
pub const DEFAULT_ACTION: &str = ".github/actions/pipelight/action.yml";
pub const DEFAULT_PIPELIGHT_REPO: &str = "https://github.com/meta-introspector/pipelight.git";
pub const DEFAULT_PIPELIGHT_REF: &str = "master";
pub const DEFAULT_ACTION_REF: &str = "master";
pub const DEFAULT_MANIFEST: &str = "pipelight.yml";

/// Options controlling [`install_github_actions`].
#[derive(Debug, Clone)]
pub struct InstallOptions {
    /// Workflow file to write, relative to the repository root.
    pub workflow: PathBuf,
    /// Composite action file to write. Must be named `action.yml` or
    /// `action.yaml`.
    pub action: PathBuf,
    /// Pipelight manifest consumed by the generated workflow.
    pub manifest: PathBuf,
    /// Default runner label used when the workflow is dispatched without a
    /// runner override.
    pub runner: String,
    /// Additional runner labels. When non-empty the job targets a runner
    /// described by `runner` (or `self-hosted` when
    /// [`SelfHosted`](Self::self_hosted) is true).
    pub labels: Vec<String>,
    /// Whether labels imply a self-hosted runner.
    pub self_hosted: bool,
    /// Optional cron schedule (UTC, five fields).
    pub schedule: Option<String>,
    /// Branches that trigger the workflow.
    pub branches: Vec<String>,
    /// Repository containing the pipelight source.
    pub pipelight_repo: String,
    /// Ref of the pipelight source to build.
    pub pipelight_ref: String,
    /// Ref of the `pipelight-action` workflow action to use.
    pub action_ref: String,
    /// Job timeout in minutes.
    pub timeout_minutes: u64,
    /// Print generated files instead of writing them.
    pub dry_run: bool,
    /// Overwrite existing files.
    pub force: bool,
}

impl Default for InstallOptions {
    fn default() -> Self {
        Self {
            workflow: PathBuf::from(DEFAULT_WORKFLOW),
            action: PathBuf::from(DEFAULT_ACTION),
            manifest: PathBuf::from(DEFAULT_MANIFEST),
            runner: "ubuntu-latest".to_owned(),
            labels: Vec::new(),
            self_hosted: false,
            schedule: None,
            branches: vec!["main".to_owned()],
            pipelight_repo: DEFAULT_PIPELIGHT_REPO.to_owned(),
            pipelight_ref: DEFAULT_PIPELIGHT_REF.to_owned(),
            action_ref: DEFAULT_ACTION_REF.to_owned(),
            timeout_minutes: 120,
            dry_run: false,
            force: false,
        }
    }
}

/// Files written (or printed) by [`install_github_actions`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledFiles {
    pub workflow: PathBuf,
    pub action: PathBuf,
}

/// Install the GitHub Actions workflow and composite action.
pub fn install_github_actions(options: &InstallOptions) -> Result<InstalledFiles, RemoteError> {
    validate(options)?;

    let workflow = render_workflow(options)?;
    let action = render_action(options)?;

    if options.dry_run {
        println!("# {}", options.workflow.display());
        print!("{workflow}");
        println!("# {}", options.action.display());
        print!("{action}");
        return Ok(InstalledFiles {
            workflow: options.workflow.clone(),
            action: options.action.clone(),
        });
    }

    write_file(&options.workflow, &workflow, options.force)?;
    write_file(&options.action, &action, options.force)?;

    Ok(InstalledFiles {
        workflow: options.workflow.clone(),
        action: options.action.clone(),
    })
}

fn validate(options: &InstallOptions) -> Result<(), RemoteError> {
    if options.workflow.as_os_str().is_empty() {
        return Err(RemoteError::Invalid(
            "workflow path must not be empty".to_owned(),
        ));
    }
    if options.manifest.is_absolute() {
        return Err(RemoteError::Invalid(
            "manifest must be a repository-relative path (the workflow runs in the CI workspace)"
                .to_owned(),
        ));
    }
    if options.workflow.is_absolute() || options.action.is_absolute() {
        return Err(RemoteError::Invalid(
            "workflow and action paths must be repository-relative".to_owned(),
        ));
    }

    let action_name = options
        .action
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| RemoteError::Invalid("invalid action path".to_owned()))?;
    if action_name != "action.yml" && action_name != "action.yaml" {
        return Err(RemoteError::Invalid(
            "the generated composite action must be named action.yml or action.yaml".to_owned(),
        ));
    }
    if options
        .action
        .parent()
        .map(|parent| parent.as_os_str().is_empty())
        .unwrap_or(true)
    {
        return Err(RemoteError::Invalid(
            "the generated action must live in a subdirectory (for example .github/actions/pipelight/action.yml)"
                .to_owned(),
        ));
    }

    if options.branches.is_empty() {
        return Err(RemoteError::Invalid(
            "at least one branch must be configured".to_owned(),
        ));
    }
    if options
        .branches
        .iter()
        .any(|branch| branch.is_empty() || branch.contains([' ', '\t', ':', ',', '#']))
    {
        return Err(RemoteError::Invalid(
            "branches must be non-empty and contain no spaces, colons, commas or '#'".to_owned(),
        ));
    }

    if let Some(schedule) = options.schedule.as_deref() {
        validate_cron(schedule)?;
    }
    if options.timeout_minutes == 0 {
        return Err(RemoteError::Invalid(
            "timeout-minutes must be greater than zero".to_owned(),
        ));
    }
    if options.pipelight_repo.trim().is_empty() || options.pipelight_ref.trim().is_empty() {
        return Err(RemoteError::Invalid(
            "pipelight repo and ref must not be empty".to_owned(),
        ));
    }
    validate_expression_scalar(&options.action_ref, "action ref")?;
    validate_expression_scalar(&options.runner, "runner")?;
    validate_expression_scalar(&options.pipelight_ref, "pipelight ref")?;
    validate_expression_scalar(&options.pipelight_repo, "pipelight repo")?;
    Ok(())
}

fn validate_cron(cron: &str) -> Result<(), RemoteError> {
    if cron.trim().starts_with('@') {
        return Ok(());
    }
    let fields: Vec<&str> = cron.split_whitespace().collect();
    if fields.len() != 5 || fields.iter().any(|field| field.is_empty()) {
        return Err(RemoteError::Invalid(format!(
            "schedule cron must have five fields (minute hour day month weekday), got `{cron}`"
        )));
    }
    Ok(())
}

/// Reject values that would break the generated GitHub expressions or YAML.
fn validate_expression_scalar(value: &str, name: &str) -> Result<(), RemoteError> {
    let value = value.trim();
    if value.is_empty()
        || value.chars().any(|character| {
            character.is_whitespace() || matches!(character, '\'' | '"' | '$' | '\n' | '\r' | '\t')
        })
    {
        return Err(RemoteError::Invalid(format!(
            "{name} must be a single non-empty scalar without whitespace, quotes or `$`"
        )));
    }
    Ok(())
}

fn render_workflow(options: &InstallOptions) -> Result<String, RemoteError> {
    let action_path = local_action_path(options)?;
    let manifest = yaml_string(&options.manifest.to_string_lossy());
    let runner = options.runner.clone();
    let repo = options.pipelight_repo.clone();
    let pipelight_ref = options.pipelight_ref.clone();
    let branches = render_branches(options)?;
    let schedule = match options.schedule.as_deref() {
        Some(cron) => format!("  schedule:\n    - cron: {}\n", yaml_string(cron)),
        None => String::new(),
    };

    let runs_on = if options.labels.is_empty() {
        format!("{} inputs.runner || '{}' {}", "${{", runner, "}}")
    } else {
        let first = if options.self_hosted {
            "self-hosted"
        } else {
            options.runner.as_str()
        };
        let mut labels = Vec::with_capacity(options.labels.len() + 1);
        labels.push(first.to_owned());
        labels.extend(options.labels.iter().cloned());
        let items = labels
            .iter()
            .map(|label| yaml_string(label))
            .collect::<Vec<_>>()
            .join(", ");
        format!("[{items}]")
    };

    let template = r#"name: pipelight

on:
  push:
    branches: @@BRANCHES@@
  pull_request:
@@SCHEDULE@@  workflow_dispatch:
    inputs:
      pipeline:
        description: Pipeline name, or "all"
        required: false
        default: all
      manifest:
        description: Pipelight manifest
        required: false
        default: pipelight.yml
      runner:
        description: Runner label
        required: false
        default: @@RUNNER_QUOTED@@
      pipelight_ref:
        description: Pipelight ref to build
        required: false
        default: @@PIPELIGHT_REF_QUOTED@@
      pipelight_repo:
        description: Pipelight source repository
        required: false
        default: @@REPO_QUOTED@@

permissions:
  contents: read

concurrency:
  group: pipelight-${{ github.ref }}
  cancel-in-progress: true

jobs:
  pipelight:
    name: pipelight
    runs-on: @@RUNS_ON@@
    timeout-minutes: @@TIMEOUT@@
    steps:
      - name: Checkout
        uses: actions/checkout@v4

      - name: Run all pipelines
        if: github.event_name != 'workflow_dispatch' || inputs.pipeline == 'all' || inputs.pipeline == ''
        uses: @@ACTION_PATH@@
        with:
          command: trigger
          manifest: ${{ inputs.manifest || 'pipelight.yml' }}
          ref: ${{ inputs.pipelight_ref || '@@PIPELIGHT_REF@@' }}
          repo: ${{ inputs.pipelight_repo || '@@REPO@@' }}

      - name: Run pipeline
        if: github.event_name == 'workflow_dispatch' && inputs.pipeline != 'all' && inputs.pipeline != ''
        uses: @@ACTION_PATH@@
        with:
          command: run ${{ inputs.pipeline }}
          manifest: ${{ inputs.manifest || 'pipelight.yml' }}
          ref: ${{ inputs.pipelight_ref || '@@PIPELIGHT_REF@@' }}
          repo: ${{ inputs.pipelight_repo || '@@REPO@@' }}
"#;

    Ok(template
        .replace("@@BRANCHES@@", &branches)
        .replace("@@SCHEDULE@@", &schedule)
        .replace("@@RUNS_ON@@", &runs_on)
        .replace("@@TIMEOUT@@", &options.timeout_minutes.to_string())
        .replace("@@ACTION_PATH@@", &action_path)
        .replace("@@MANIFEST@@", &manifest)
        .replace("@@RUNNER_QUOTED@@", &yaml_string(&runner))
        .replace("@@PIPELIGHT_REF_QUOTED@@", &yaml_string(&pipelight_ref))
        .replace("@@REPO_QUOTED@@", &yaml_string(&repo))
        .replace("@@PIPELIGHT_REF@@", &pipelight_ref)
        .replace("@@REPO@@", &repo))
}

fn render_branches(options: &InstallOptions) -> Result<String, RemoteError> {
    let branches = options
        .branches
        .iter()
        .map(|branch| yaml_string(branch))
        .collect::<Vec<_>>()
        .join(", ");
    Ok(format!("[{branches}]"))
}

fn local_action_path(options: &InstallOptions) -> Result<String, RemoteError> {
    let parent = options
        .action
        .parent()
        .ok_or_else(|| RemoteError::Invalid("invalid action path".to_owned()))?;
    let parent = parent
        .to_str()
        .ok_or_else(|| RemoteError::Invalid("action path must be UTF-8".to_owned()))?;
    if parent.is_empty() || parent == "." {
        return Err(RemoteError::Invalid(
            "the generated action must live in a subdirectory".to_owned(),
        ));
    }
    Ok(format!("./{parent}"))
}

fn render_action(options: &InstallOptions) -> Result<String, RemoteError> {
    let action_ref = options.action_ref.clone();
    let repo = yaml_string(&options.pipelight_repo);
    let manifest = yaml_string(&options.manifest.to_string_lossy());
    let pipelight_ref = yaml_string(&options.pipelight_ref);

    let template = r#"name: pipelight
description: Build pipelight and run a pipelight command on GitHub Actions.

inputs:
  command:
    description: Pipelight command to run (for example trigger or run <pipeline>).
    required: false
    default: trigger
  manifest:
    description: Pipelight manifest passed with --config.
    required: false
    default: @@MANIFEST@@
  ref:
    description: Pipelight source ref to build when pipelight-path is empty.
    required: false
    default: @@PIPELIGHT_REF@@
  repo:
    description: Pipelight source repository.
    required: false
    default: @@REPO@@
  pipelight-path:
    description: Existing pipelight binary. When empty, the CLI is built from source.
    required: false
    default: ""
  cache-dir:
    description: Directory used to cache the pipelight source and binary.
    required: false
    default: "~/.cache/pipelight-action"
  extra-args:
    description: Extra arguments appended to the pipelight command.
    required: false
    default: ""

runs:
  using: composite
  steps:
    - uses: meta-introspector/pipelight/.github/actions/pipelight-action@@@ACTION_REF@@
      with:
        command: ${{ inputs.command }}
        manifest: ${{ inputs.manifest }}
        ref: ${{ inputs.ref }}
        repo: ${{ inputs.repo }}
        pipelight-path: ${{ inputs.pipelight-path }}
        cache-dir: ${{ inputs.cache-dir }}
        extra-args: ${{ inputs.extra-args }}
"#;

    Ok(template
        .replace("@@MANIFEST@@", &manifest)
        .replace("@@PIPELIGHT_REF@@", &pipelight_ref)
        .replace("@@REPO@@", &repo)
        .replace("@@ACTION_REF@@", &action_ref))
}

fn write_file(path: &Path, content: &str, force: bool) -> Result<(), RemoteError> {
    if path.exists() && !force {
        return Err(RemoteError::Exists(path.display().to_string()));
    }
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|error| RemoteError::io(parent, error))?;
        }
    }
    fs::write(path, content).map_err(|error| RemoteError::io(path, error))
}

/// Quote a scalar as a double-quoted YAML string.
fn yaml_string(value: &str) -> String {
    let mut quoted = String::with_capacity(value.len() + 2);
    quoted.push('"');
    for character in value.chars() {
        match character {
            '\\' => quoted.push_str("\\\\"),
            '"' => quoted.push_str("\\\""),
            '\n' => quoted.push_str("\\n"),
            '\r' => quoted.push_str("\\r"),
            '\t' => quoted.push_str("\\t"),
            character if (character as u32) < 0x20 || character == '\u{7f}' => {
                use std::fmt::Write as _;
                write!(quoted, "\\u{:04x}", character as u32)
                    .expect("writing to a string cannot fail");
            }
            character => quoted.push(character),
        }
    }
    quoted.push('"');
    quoted
}
