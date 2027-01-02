//! `pipelight remote generate` using `matrix2pipelight`.

use std::fs;
use std::io::Read;

use crate::types::remote::Generate;
use matrix2pipelight::{generate, GenerationOptions};
use miette::{Error, Result};

/// Generate a pipelight manifest from matrix JSON.
pub fn generate_manifest(input: &str, options: &Generate) -> Result<String> {
    let generation = GenerationOptions {
        systems: if options.systems.is_empty() {
            None
        } else {
            Some(options.systems.clone())
        },
        devshell_command: options.devshell_command.clone(),
        build_command: options.build_command.clone(),
        test_command: options.test_command.clone(),
        artifact_command: options.artifact_command.clone(),
        gokujo_working_directory: options.gokujo_working_directory.clone(),
        no_gokujo: options.no_gokujo,
        no_dev_shell: options.no_dev_shell,
    };

    generate(input, &generation).map_err(|error| Error::msg(error.to_string()))
}

fn read_matrix(path: &str) -> Result<String> {
    if path == "-" {
        let mut input = String::new();
        std::io::stdin()
            .read_to_string(&mut input)
            .map_err(|error| Error::msg(format!("failed to read stdin: {error}")))?;
        Ok(input)
    } else {
        fs::read_to_string(path)
            .map_err(|error| Error::msg(format!("failed to read {path}: {error}")))
    }
}

pub fn execute(options: &Generate) -> Result<()> {
    let input = read_matrix(&options.matrix)?;
    let yaml = generate_manifest(&input, options)?;

    match &options.output {
        Some(output) => {
            fs::write(output, yaml).map_err(|error| {
                Error::msg(format!("failed to write {}: {error}", output.display()))
            })?;
            println!("Wrote {}", output.display());
        }
        None => print!("{yaml}"),
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::generate_manifest;
    use crate::types::remote::Generate;

    fn options() -> Generate {
        Generate {
            matrix: String::new(),
            output: None,
            systems: Vec::new(),
            build_command: None,
            devshell_command: None,
            test_command: None,
            artifact_command: None,
            gokujo_working_directory: None,
            no_gokujo: false,
            no_dev_shell: false,
        }
    }

    #[test]
    fn generates_one_pipeline_per_matrix_entry() {
        let yaml = generate_manifest(
            r#"{"include":[
                {"name":"build","system":"x86_64-linux","attr":"githubActions.checks.x86_64-linux.build"},
                {"name":"test","system":"aarch64-linux","attr":"githubActions.checks.aarch64-linux.test"}
            ]}"#,
            &options(),
        )
        .unwrap();

        assert!(yaml.contains("build (x86_64-linux)"));
        assert!(yaml.contains("test (aarch64-linux)"));
        assert!(yaml.contains("nix build -L .#githubActions.checks.x86_64-linux.build"));
        assert!(yaml.contains("nix build .#githubActions.checks.aarch64-linux.test.tests"));
    }

    #[test]
    fn filters_systems() {
        let mut options = options();
        options.systems = vec!["x86_64-linux".to_owned()];

        let yaml = generate_manifest(
            r#"{"include":[
                {"name":"build","system":"x86_64-linux"},
                {"name":"test","system":"aarch64-linux"}
            ]}"#,
            &options,
        )
        .unwrap();

        assert!(yaml.contains("build (x86_64-linux)"));
        assert!(!yaml.contains("aarch64-linux"));
    }
}
