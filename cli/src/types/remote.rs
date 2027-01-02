// Clap - command line lib
use clap::{Parser, Subcommand};
// Paths
use std::path::PathBuf;

/// Remote execution subcommands.
#[derive(Debug, Clone, Subcommand, PartialEq, Eq)]
pub enum RemoteCommands {
    /// Install a GitHub Actions workflow and composite action
    Install(Install),
    /// Run a pipeline on a remote builder
    Run(Run),
    /// Generate a pipelight manifest from a Nix githubActions matrix
    Generate(Generate),
}

/// `pipelight remote ...`
#[derive(Debug, Clone, Parser, PartialEq, Eq)]
pub struct Remote {
    #[command(subcommand)]
    pub commands: RemoteCommands,
}

/// Install the GitHub Actions workflow and composite action.
#[derive(Debug, Clone, Parser, PartialEq, Eq)]
pub struct Install {
    /// Remote provider to install
    #[arg(default_value = "github-actions")]
    pub provider: String,
    /// Workflow file to write
    #[arg(short, long, default_value = ".github/workflows/pipelight-remote.yml")]
    pub workflow: PathBuf,
    /// Composite action file to write
    #[arg(long, default_value = ".github/actions/pipelight/action.yml")]
    pub action: PathBuf,
    /// Pipelight manifest consumed by the workflow
    #[arg(long, default_value = "pipelight.yml")]
    pub manifest: PathBuf,
    /// Default runner label
    #[arg(long, default_value = "ubuntu-latest")]
    pub runner: String,
    /// Additional runner labels (comma separated)
    #[arg(long, value_delimiter = ',')]
    pub labels: Vec<String>,
    /// Treat labels as a self-hosted runner
    #[arg(long)]
    pub self_hosted: bool,
    /// Cron schedule (UTC, five fields), e.g. "0 3 * * *"
    #[arg(long)]
    pub schedule: Option<String>,
    /// Branches that trigger the workflow
    #[arg(long, value_delimiter = ',')]
    pub branches: Vec<String>,
    /// Pipelight source repository
    #[arg(
        long,
        default_value = "https://github.com/meta-introspector/pipelight.git"
    )]
    pub pipelight_repo: String,
    /// Pipelight source ref built by the action
    #[arg(long = "ref", default_value = "master")]
    pub pipelight_ref: String,
    /// Ref of the pipelight action to use
    #[arg(long = "action-ref", default_value = "master")]
    pub action_ref: String,
    /// Job timeout in minutes
    #[arg(long, default_value_t = 120)]
    pub timeout_minutes: u64,
    /// Print generated files instead of writing them
    #[arg(long)]
    pub dry_run: bool,
    /// Overwrite existing files
    #[arg(long)]
    pub force: bool,
}

/// Run a pipeline on a remote builder.
#[derive(Debug, Clone, Parser, PartialEq, Eq)]
pub struct Run {
    /// Pipeline name, or `all`
    #[arg(short, long, default_value = "all")]
    pub pipeline: String,
    /// Remote provider
    #[arg(long, default_value = "github-actions")]
    pub provider: String,
    /// GitHub Actions workflow file
    #[arg(long, default_value = ".github/workflows/pipelight-remote.yml")]
    pub workflow: PathBuf,
    /// Pipelight manifest
    #[arg(long, default_value = "pipelight.yml")]
    pub manifest: PathBuf,
    /// Runner label override
    #[arg(long)]
    pub runner: Option<String>,
    /// Pipelight source ref
    #[arg(long = "ref", default_value = "master")]
    pub pipelight_ref: String,
    /// Pipelight source repository
    #[arg(
        long,
        default_value = "https://github.com/meta-introspector/pipelight.git"
    )]
    pub repo: String,
    /// Wait for the remote run to finish
    #[arg(long, default_value_t = true)]
    pub wait: bool,
    /// Do not wait for the remote run to finish
    #[arg(long)]
    pub no_wait: bool,
    /// Timeout in seconds
    #[arg(long, default_value_t = 1800)]
    pub timeout: u64,
}

/// Generate a pipelight manifest from a Nix githubActions matrix.
#[derive(Debug, Clone, Parser, PartialEq, Eq)]
pub struct Generate {
    /// Matrix JSON file, or `-` for stdin
    #[arg(long)]
    pub matrix: String,
    /// Output path (default: stdout)
    #[arg(short, long)]
    pub output: Option<PathBuf>,
    /// Keep only these systems (comma separated)
    #[arg(long, value_delimiter = ',')]
    pub systems: Vec<String>,
    /// Override the build command
    #[arg(long)]
    pub build_command: Option<String>,
    /// Override the devShell command
    #[arg(long)]
    pub devshell_command: Option<String>,
    /// Override the test/lint command
    #[arg(long)]
    pub test_command: Option<String>,
    /// Override the artifact upload command
    #[arg(long)]
    pub artifact_command: Option<String>,
    /// Prefix gokujo commands with `cd <dir> &&`
    #[arg(long)]
    pub gokujo_working_directory: Option<String>,
    /// Omit the gokujo gate step
    #[arg(long)]
    pub no_gokujo: bool,
    /// Omit the Nix devShell step
    #[arg(long)]
    pub no_dev_shell: bool,
}
