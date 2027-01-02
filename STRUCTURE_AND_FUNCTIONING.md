# Internal structure

The pipelight source code is splitted into 5-6 crates.

You can find READMEs in each modules(crates) for better crate by crate
understanding.

## pipelight crate

**Entry point**

This crate is the smallest and has only one purpose. It is the entry point for
building a single binary.

## cast crate

**File convertion utilities**

Mostly a wrapper around [serde](https://github.com/serde-rs/serde). This crate
contains the functions to read and parse `pipelight.<toml/yaml/ts>`
configuration files into Rust simple structs.

Beware! Those structs are not to be used as is and or converted to more
comfortable structures.

## utils crate

**Trivial convenience tooling**

Contains great utility functions for some trivial things.

- git (fetch somoe info on git repositpories and generate git-hooks)
- logger (set the logger configuration on the fly)
- teleport (find a file recursively in the filesystem)
- dates (Date manipulation and serialization, Time computing)
- files (Query the filesystem)
- signal (functions to handle SIGTERM, Ctrl-C and others)

## exec crate

**Wrapper around process execution**

Functions to pipe processes output, retrieve pids, cwd and so on. Used to keep
track of pipeline subprocesses.

## workflow crate

**The pipeline execution logic\***

Read the Pipeline Struct extracted from tthe configuration file and set the
execution workflow.

## cli crate

**Command line structure definition**

Define the command line sub-command, options and arguments. Makes extensive use
of [Clap.rs](https://docs.rs/clap/latest/clap/)

The `remote` subcommands (`remote install`, `remote run`, `remote generate`)
are implemented in `cli/src/remote_exec`. `pipelight run` consults
`cli/src/remote_exec/transparent.rs` before local execution and dispatches to
GitHub Actions when a pipeline or environment selects a remote provider.

## remote crate

**Remote execution backends and installers**

`pipelight_remote` holds the `RemoteConfig` schema, the `Backend` trait, the
GitHub Actions `gh`-based implementation, and the installer for the generated
workflow/composite action. It is shared by the CLI and by the config crates so
`options.remote` can be deserialized alongside the existing pipeline options.

## switch crate

**A switch/case over commands line args**

Determines which functions to run based on the command line arguments.

## template crate

**Generate config file templates**

Contains the functions to generate templates when using commands like
`pipelight init --template toml`

# Internal functionning

**When running a pipeline. This is what happens.**

The entry point is `pipelight/src/main.rs`.

Then a switch/case function from `swicth/src/case.rs` to determine wich command
to execute.

The command is then detached from the standard I/O and sent to the background.

## Detaching processes (the secret sauce)

Pipelight is a single binary to execute pipelines, whach files, print logs...
