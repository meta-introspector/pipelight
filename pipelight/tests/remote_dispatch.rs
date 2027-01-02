//! End-to-end checks for transparent remote handoff from `pipelight run`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(unix)]
use std::process::Output;

fn pipelight() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pipelight"))
}

fn workdir(name: &str) -> PathBuf {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "pipelight-remote-dispatch-{name}-{}-{unique}",
        std::process::id()
    ));
    fs::create_dir_all(&path).unwrap();
    path
}

/// Write a `gh` stub that records invocations and reports a fixed conclusion.
#[cfg(unix)]
fn fake_gh(dir: &Path) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;

    let bin = dir.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let script = r#"#!/bin/sh
echo "$*" >> "${FAKE_GH_LOG:-/dev/null}"
case "$*" in
  *"workflow list"*)
    echo '[{"name":"pipelight-remote.yml","id":1}]'
    ;;
  *"workflow run"*)
    echo "Created workflow dispatch event: https://github.com/owner/repo/actions/runs/42"
    ;;
  *"run watch"*)
    echo "remote log line"
    ;;
  *"run view"*)
    printf '{"conclusion":"%s","status":"completed","url":"https://github.com/owner/repo/actions/runs/42"}\n' \
      "${FAKE_CONCLUSION:-success}"
    ;;
  *)
    echo "unexpected gh: $*" >&2
    exit 1
    ;;
esac
"#;
    let gh = bin.join("gh");
    fs::write(&gh, script).unwrap();
    fs::set_permissions(&gh, fs::Permissions::from_mode(0o755)).unwrap();
    bin
}

/// Run the CLI with a stub `gh` first on `PATH` and no inherited remote config.
#[cfg(unix)]
fn run_remote(manifest: &Path, bin: &Path, log: &Path, extra_env: &[(&str, &str)]) -> Output {
    let mut command = pipelight();
    command
        .args(["run", "remote_only", "--attach", "--config"])
        .arg(manifest)
        .env(
            "PATH",
            format!("{}:{}", bin.display(), std::env::var("PATH").unwrap()),
        )
        .env("GITHUB_REPOSITORY", "owner/repo")
        .env("FAKE_GH_LOG", log)
        .env_remove("PIPELIGHT_REMOTE")
        .env_remove("PIPELIGHT_REMOTE_MANIFEST")
        .env_remove("PIPELIGHT_REMOTE_WAIT");
    for (key, value) in extra_env {
        command.env(key, value);
    }
    command.output().unwrap()
}

#[cfg(unix)]
#[test]
fn dispatches_to_remote_and_skips_local_steps() {
    let dir = workdir("dispatch");
    let log = dir.join("gh.log");
    let bin = fake_gh(&dir);
    let manifest = dir.join("pipelight.yml");
    fs::write(
        &manifest,
        r#"pipelines:
  - name: remote_only
    options:
      remote:
        provider: github-actions
        wait: true
    steps:
      - name: local marker
        commands:
          - echo local > local-marker
"#,
    )
    .unwrap();

    let output = run_remote(&manifest, &bin, &log, &[("FAKE_CONCLUSION", "success")]);

    assert!(
        output.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!dir.join("local-marker").exists(), "local step ran");
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("remote log line"),
        "remote logs were not streamed"
    );
    let invocations = fs::read_to_string(&log).unwrap();
    assert!(invocations.contains("workflow run"), "{invocations}");
    assert!(invocations.contains("run view"), "{invocations}");

    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn explicit_local_provider_skips_dispatch() {
    let dir = workdir("local");
    let log = dir.join("gh.log");
    let bin = fake_gh(&dir);
    let manifest = dir.join("pipelight.yml");
    fs::write(
        &manifest,
        r#"pipelines:
  - name: remote_only
    options:
      remote:
        provider: local
    steps:
      - name: local marker
        commands:
          - echo local > local-marker
"#,
    )
    .unwrap();

    let output = run_remote(&manifest, &bin, &log, &[("FAKE_CONCLUSION", "success")]);

    assert!(
        output.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(dir.join("local-marker").exists(), "local step did not run");
    assert!(
        !log.exists(),
        "local provider still dispatched: {}",
        fs::read_to_string(&log).unwrap_or_default()
    );

    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn environment_provider_overrides_pipeline_config() {
    let dir = workdir("env-override");
    let log = dir.join("gh.log");
    let bin = fake_gh(&dir);

    let remote_manifest = dir.join("remote.yml");
    fs::write(
        &remote_manifest,
        r#"pipelines:
  - name: remote_only
    options:
      remote:
        provider: local
    steps:
      - name: local marker
        commands:
          - echo local > local-marker
"#,
    )
    .unwrap();
    let output = run_remote(
        &remote_manifest,
        &bin,
        &log,
        &[
            ("FAKE_CONCLUSION", "success"),
            ("PIPELIGHT_REMOTE", "github-actions"),
        ],
    );
    assert!(output.status.success());
    assert!(!dir.join("local-marker").exists(), "local step ran");
    assert!(log.exists(), "environment provider did not dispatch");

    let local_manifest = dir.join("local.yml");
    fs::write(
        &local_manifest,
        r#"pipelines:
  - name: remote_only
    options:
      remote:
        provider: github-actions
    steps:
      - name: local marker
        commands:
          - echo local > local-marker-env
"#,
    )
    .unwrap();
    let log2 = dir.join("gh2.log");
    let output = run_remote(
        &local_manifest,
        &bin,
        &log2,
        &[("PIPELIGHT_REMOTE", "local")],
    );
    assert!(output.status.success());
    assert!(
        dir.join("local-marker-env").exists(),
        "remote step did not run"
    );
    assert!(!log2.exists(), "environment local still dispatched");

    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn environment_wait_false_returns_after_dispatch() {
    let dir = workdir("env-no-wait");
    let log = dir.join("gh.log");
    let bin = fake_gh(&dir);
    let manifest = dir.join("pipelight.yml");
    fs::write(
        &manifest,
        r#"pipelines:
  - name: remote_only
    options:
      remote:
        provider: github-actions
    steps:
      - name: local marker
        commands:
          - echo local > local-marker
"#,
    )
    .unwrap();

    let output = run_remote(
        &manifest,
        &bin,
        &log,
        &[
            ("FAKE_CONCLUSION", "success"),
            ("PIPELIGHT_REMOTE_WAIT", "0"),
        ],
    );

    assert!(output.status.success());
    assert!(!dir.join("local-marker").exists(), "local step ran");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Remote run:"), "{stdout}");
    let invocations = fs::read_to_string(&log).unwrap();
    assert!(invocations.contains("workflow run"), "{invocations}");
    assert!(!invocations.contains("run view"), "waited despite no-wait");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn install_rejects_unknown_and_local_providers() {
    let unknown = pipelight()
        .args(["remote", "install", "bogus", "--dry-run"])
        .output()
        .unwrap();
    assert!(!unknown.status.success());

    let local = pipelight()
        .args(["remote", "install", "local", "--dry-run"])
        .output()
        .unwrap();
    assert!(!local.status.success());
}
