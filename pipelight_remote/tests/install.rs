use std::fs;
use std::path::PathBuf;

use pipelight_remote::{install_github_actions, InstallOptions, RemoteError};
use serial_test::serial;

struct CwdGuard {
    previous: std::path::PathBuf,
}

impl CwdGuard {
    fn new(path: &std::path::Path) -> Self {
        let previous = std::env::current_dir().unwrap();
        std::env::set_current_dir(path).unwrap();
        Self { previous }
    }
}

impl Drop for CwdGuard {
    fn drop(&mut self) {
        let _ = std::env::set_current_dir(&self.previous);
    }
}

fn default_options() -> InstallOptions {
    InstallOptions::default()
}

#[test]
#[serial]
fn install_writes_workflow_and_action() {
    let dir = tempfile::tempdir().unwrap();
    let _guard = CwdGuard::new(dir.path());

    let files = install_github_actions(&default_options()).unwrap();

    assert_eq!(
        files.workflow,
        PathBuf::from(".github/workflows/pipelight-remote.yml")
    );
    assert_eq!(
        files.action,
        PathBuf::from(".github/actions/pipelight/action.yml")
    );

    let workflow = fs::read_to_string(&files.workflow).unwrap();
    assert!(
        workflow.contains("runs-on: ${{ inputs.runner || 'ubuntu-latest' }}"),
        "workflow: {workflow}"
    );
    assert!(workflow.contains("uses: ./.github/actions/pipelight"));
    assert!(workflow.contains("command: trigger"));
    assert!(workflow.contains("manifest: ${{ inputs.manifest || 'pipelight.yml' }}"));
    assert!(!workflow.contains("pipelight-action@master"));

    let action = fs::read_to_string(&files.action).unwrap();
    assert!(action.contains("using: composite"));
    assert!(action.contains("pipelight-action@master"));
    assert!(action.contains("pipelight-path: ${{ inputs.pipelight-path }}"));
}

#[test]
#[serial]
fn install_supports_schedule_self_hosted_labels_and_branches() {
    let dir = tempfile::tempdir().unwrap();
    let _guard = CwdGuard::new(dir.path());

    let mut options = default_options();
    options.schedule = Some("0 3 * * *".to_owned());
    options.runner = "self-hosted".to_owned();
    options.labels = vec!["linux".to_owned(), "x64".to_owned()];
    options.self_hosted = true;
    options.branches = vec!["main".to_owned(), "master".to_owned()];

    let files = install_github_actions(&options).unwrap();
    let workflow = fs::read_to_string(files.workflow).unwrap();

    assert!(workflow.contains("schedule:"));
    assert!(workflow.contains("cron: \"0 3 * * *\""));
    assert!(workflow.contains(r#"runs-on: ["self-hosted", "linux", "x64"]"#));
    assert!(workflow.contains(r#"branches: ["main", "master"]"#));
}

#[test]
#[serial]
fn dry_run_does_not_write_files() {
    let dir = tempfile::tempdir().unwrap();
    let _guard = CwdGuard::new(dir.path());

    let mut options = default_options();
    options.dry_run = true;

    let files = install_github_actions(&options).unwrap();
    assert!(!files.workflow.exists());
    assert!(!files.action.exists());
}

#[test]
#[serial]
fn existing_files_require_force() {
    let dir = tempfile::tempdir().unwrap();
    let _guard = CwdGuard::new(dir.path());

    let options = default_options();
    let workflow_path = options.workflow.clone();
    let action_path = options.action.clone();
    std::fs::create_dir_all(options.workflow.parent().unwrap()).unwrap();
    std::fs::write(&options.workflow, "old").unwrap();
    std::fs::create_dir_all(options.action.parent().unwrap()).unwrap();
    std::fs::write(&options.action, "old").unwrap();

    let error = install_github_actions(&options).unwrap_err();
    assert!(matches!(error, RemoteError::Exists(_)));

    let mut forced = options;
    forced.force = true;
    install_github_actions(&forced).unwrap();
    assert_ne!(fs::read_to_string(workflow_path).unwrap(), "old");
    assert_ne!(fs::read_to_string(action_path).unwrap(), "old");
}

#[test]
#[serial]
fn rejects_invalid_cron_and_absolute_manifest() {
    let dir = tempfile::tempdir().unwrap();
    let _guard = CwdGuard::new(dir.path());

    let mut options = default_options();
    options.schedule = Some("not a cron".to_owned());
    assert!(matches!(
        install_github_actions(&options).unwrap_err(),
        RemoteError::Invalid(_)
    ));

    let mut options = default_options();
    options.manifest = PathBuf::from("/absolute/pipelight.yml");
    assert!(matches!(
        install_github_actions(&options).unwrap_err(),
        RemoteError::Invalid(_)
    ));
}

#[test]
#[serial]
fn rejects_action_outside_subdirectory() {
    let dir = tempfile::tempdir().unwrap();
    let _guard = CwdGuard::new(dir.path());

    let mut options = default_options();
    options.action = PathBuf::from("action.yml");
    assert!(matches!(
        install_github_actions(&options).unwrap_err(),
        RemoteError::Invalid(_)
    ));
}
