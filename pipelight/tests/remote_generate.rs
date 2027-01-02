//! End-to-end checks for `pipelight remote generate`.

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

fn pipelight() -> Command {
    Command::new(env!("CARGO_BIN_EXE_pipelight"))
}

fn workdir(name: &str) -> PathBuf {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "pipelight-remote-{name}-{}-{unique}",
        std::process::id()
    ));
    fs::create_dir_all(&path).unwrap();
    path
}

const MATRIX: &str = r#"{"include":[
  {"name":"build","system":"x86_64-linux","attr":"githubActions.checks.x86_64-linux.build"},
  {"name":"test","system":"aarch64-linux","attr":"githubActions.checks.aarch64-linux.test"}
]}"#;

#[test]
fn generates_manifest_from_matrix_file() {
    let dir = workdir("generate-file");
    let matrix = dir.join("matrix.json");
    fs::write(&matrix, MATRIX).unwrap();
    let output = dir.join("pipelight.yml");

    let status = pipelight()
        .args(["remote", "generate", "--matrix"])
        .arg(&matrix)
        .args(["-o"])
        .arg(&output)
        .status()
        .unwrap();
    assert!(status.success(), "remote generate failed");

    let yaml = fs::read_to_string(&output).unwrap();
    assert!(yaml.contains("pipelines:"));
    assert!(yaml.contains("build (x86_64-linux)"));
    assert!(yaml.contains("test (aarch64-linux)"));
    assert!(yaml.contains("nix build -L .#githubActions.checks.x86_64-linux.build"));
    assert!(yaml.contains("nix build .#githubActions.checks.aarch64-linux.test.tests"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn generates_from_stdin_and_filters_systems() {
    let dir = workdir("generate-stdin");
    let matrix = dir.join("matrix.json");
    fs::write(&matrix, MATRIX).unwrap();

    let mut child = pipelight()
        .args([
            "remote",
            "generate",
            "--matrix",
            "-",
            "--systems",
            "x86_64-linux",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(&fs::read(&matrix).unwrap())
        .unwrap();
    drop(child.stdin.take());

    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let yaml = String::from_utf8(output.stdout).unwrap();
    assert!(yaml.contains("build (x86_64-linux)"));
    assert!(!yaml.contains("aarch64-linux"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn invalid_matrix_exits_with_error() {
    let dir = workdir("generate-invalid");
    let matrix = dir.join("bad.json");
    fs::write(&matrix, "{ not json").unwrap();

    let output = pipelight()
        .args(["remote", "generate", "--matrix"])
        .arg(&matrix)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(!String::from_utf8_lossy(&output.stdout).contains("pipelines:"));

    let _ = fs::remove_dir_all(&dir);
}
