# Task: matrix2pipelight for meta-introspector/wasm-actions

> **Status note for the pipelight integration:** the canonical PR commit is
> `3136bd1` on `feat/matrix2pipelight` (PR #1). Earlier notes referencing
> `fb698e7` or `/tmp` paths are superseded. The crate is now consumed by
> pipelight as a git dependency and exposed as `pipelight remote generate`;
> see `REMOTE_EXECUTION.md`.

This file is a handover from the pipelight session to the new wasm-actions
session. The implementation is complete and validated locally; only the push
and pull request were not done because the pipelight session had no write
access to `meta-introspector/wasm-actions`.

## Objective

Add the missing Rust/WASM layer to `meta-introspector/wasm-actions` that reads a
Nix flake's `githubActions` matrix JSON and emits a `pipelight.yml` with one
pipeline per matrix entry (attribute x system), so nix-github-actions-style
matrix builds run through pipelight instead of GitHub Actions YAML.

Consumer repo: `meta-introspector/lean-worker` (do not modify lean-worker).
Base branch: `meta-introspector/wasm-actions` `main` at
`3b722b49bc1bd67c3ddfc19cccf33dafe0e49d5a`.

Acceptance: `cargo build`/`cargo test` pass; generated YAML has one pipeline per
attribute, is valid YAML, contains the standard Lean steps, and the usage is
documented in the wasm-actions README. Preserve nix-github-actions semantics
(unopinionated, per-attribute parallelism, system restriction). No Lean
toolchain is available locally, so do not run `lake build`.

## Status

- Implementation is complete on branch `feat/matrix2pipelight`, commit
  `3136bd1` ("feat: add matrix2pipelight to generate pipelight manifests"),
  opened as PR #1 against `main`.
- The working clone was `/tmp/kilo-work/wasm-actions`; `/tmp` may not persist
  into a new session.
- Durable patch: `/artifacts/matrix2pipelight.patch` (generated with
  `git format-patch main..feat/matrix2pipelight`); it may not persist across
  sessions. The PR branch/commit is canonical.
- Push/PR was blocked in that session by credentials (see "Blockers" below).
  No repository was pushed or modified there.

## Files in the commit

- `Cargo.toml` — added `"crates/matrix2pipelight"` to workspace members.
- `Cargo.lock` — added the crate and its dependency entries.
- `README.md` — "Pipelight matrix generator" section with input shapes, usage,
  options, example output, and lean-worker invocation.
- `.github/workflows/test--matrix2pipelight.yaml` — runs
  `cargo --locked test -p matrix2pipelight` and a
  `cargo check --target wasm32-unknown-unknown -p matrix2pipelight --lib` job.
- `crates/matrix2pipelight/Cargo.toml` — lib + bin, dependencies `serde`,
  `serde_json`; dev-dependencies `tempfile`, `yaml-rust` (all workspace deps).
- `crates/matrix2pipelight/src/lib.rs` — public re-exports and default command
  constants.
- `crates/matrix2pipelight/src/matrix.rs` — matrix parsing/normalization and
  nix-github-actions platform mapping.
- `crates/matrix2pipelight/src/generate.rs` — pipeline generation, YAML emitter,
  template rendering, gokujo working-directory prefixing.
- `crates/matrix2pipelight/src/main.rs` — CLI.
- `crates/matrix2pipelight/tests/generate.rs` — 10 integration tests.
- `crates/matrix2pipelight/tests/fixtures/matrix.json` — 8 entries (2 checks x
  4 systems).

## Behavior specification

### Input

Accepted shapes (all contain `include` entries, or are a bare array):

- `{"include": [...]}` (the `.#githubActions.matrix` output)
- `{"matrix": {"include": [...]}}`
- the whole `{"checks": ..., "matrix": {"include": [...]}}` flake output
- a bare JSON array of entries

Entry fields: `name`, `system`, `os` (string or list), `attr` (usually the full
flake path `githubActions.checks.<system>.<name>`). Missing `name` derives from
the last `attr` segment; missing `attr` derives to
`githubActions.checks.<system>.<name>`; missing/empty `os` uses
`default_os(system)`:

- `x86_64-linux` -> `ubuntu-24.04`
- `x86_64-darwin` -> `macos-13`
- `aarch64-darwin` -> `macos-14`
- `aarch64-linux` -> `ubuntu-24.04-arm`

Unknown systems get an empty `os` list (parser still accepts the entry).

### Generation

- One pipeline per selected matrix entry (attribute x system), preserving
  per-entry parallelism.
- Pipeline name: `<name> (<system>)`; duplicates get ` [#2]`, ` [#3]`, etc.
- `--systems` keeps exact system matches; `None`/empty keeps everything; no
  matches is an error.
- Standard steps, in order:
  1. `Nix devShell` — `nix develop .#devShells.{{system}}.default --command true`
  2. `Build` — `nix build -L .#{{attr}}`
  3. `Test / lint` — `nix build .#{{attr}}.tests`
  4. `Gokujo gate` (unless `--no-gokujo`) — `lean -o Gokujo.olean Gokujo.lean`,
     `lean --run GokujoMain.lean scan .`, `lean --run GokujoMain.lean sorry .`
  5. `Upload artifacts` — `mkdir -p artifacts`, `cp -r result artifacts/`
- Placeholders: `{{attr}}`, `{{system}}`, `{{name}}`.
- `--gokujo-working-directory DIR` prefixes gokujo commands with
  `cd '<DIR>' && ` (shell-quoted); `.`/empty means no prefix. lean-worker uses
  `minimal/`.
- `--no-dev-shell` and `--no-gokujo` drop those steps.
- `--devshell-command`, `--build-command`, `--test-command`, and
  `--artifact-command` override defaults (`--artifact-command` sets one
  command).
- Generated YAML uses the current pipelight schema (`pipelines` -> `steps` ->
  `commands` with `name`), not lean-worker's old `stages` schema. Merge the
  generated `pipelines` entries into or replace the existing manifest as
  appropriate.
- The emitter writes always-double-quoted scalars and escapes
  `\`, `"`, newline, CR, tab, and other control characters; tests parse the
  result with `yaml-rust`.

### CLI

```
matrix2pipelight [OPTIONS] <MATRIX>

  -o, --output <PATH>               Write to PATH instead of stdout
      --systems <LIST>              Comma-separated systems to keep
      --build-command <COMMAND>     Override the build command
      --devshell-command <COMMAND>  Override the devShell command
      --test-command <COMMAND>      Override the test/lint command
      --artifact-command <COMMAND>  Override the artifact upload command
      --gokujo-working-directory <DIR>
      --no-gokujo
      --no-dev-shell
  -h, --help
  -V, --version
```

`<MATRIX>` is a file path or `-` for stdin.

## Applying the work in the new session

The canonical source is PR #1 branch `feat/matrix2pipelight` at commit
`3136bd1`. In pipelight the crate is already pinned as a git dependency in
`cli/Cargo.toml`; use `pipelight remote generate` to generate manifests.

For a standalone checkout:

```console
git clone https://github.com/meta-introspector/wasm-actions.git /tmp/wasm-actions
cd /tmp/wasm-actions
git fetch origin feat/matrix2pipelight
git checkout 3136bd1d4e0644641e7dcae440aa1d67c7482db3
```

If the PR branch is unavailable, apply the durable patch to a fresh clone
(from `git format-patch main..feat/matrix2pipelight`); the patch may not
persist across sessions. Otherwise re-implement from the specification above;
the design is small and fully described.

## Build/test/validation

The container used for the previous session had no `cc`/`ld`, so builds used a
custom linker. If `/tmp/kilo-work/sysroot` and `/tmp/kilo-work/linkgcc` still
exist:

```console
export PATH="$HOME/.cargo/bin:$PATH"
export RUSTFLAGS="-C linker=/tmp/kilo-work/linkgcc -C link-arg=-B/tmp/kilo-work/sysroot/usr/lib/x86_64-linux-gnu"
export LD_LIBRARY_PATH=/tmp/kilo-work/sysroot/usr/lib/x86_64-linux-gnu
cd /tmp/kilo-work/wasm-actions

cargo fmt --all -- --check
cargo clippy -p matrix2pipelight --all-targets -- -D warnings
cargo test --locked -p matrix2pipelight
cargo build --release --locked -p matrix2pipelight
```

For the wasm32 lib check, `RUSTFLAGS` alone was not enough for host build
scripts in this container; use the host linker config:

```console
cargo --config 'target.x86_64-unknown-linux-gnu.linker="/tmp/kilo-work/linkgcc"' \
  --config 'target.x86_64-unknown-linux-gnu.rustflags=["-C","link-arg=-B/tmp/kilo-work/sysroot/usr/lib/x86_64-linux-gnu"]' \
  check --target wasm32-unknown-unknown -p matrix2pipelight --lib
```

If the sysroot is missing, the container lacks a C linker. Either install
`build-essential` (if root) or recreate it from Debian packages (previously
used: `libc6-dev` 2.41-12+deb13u6, `libgcc-14-dev`/`gcc-14`/`cpp-14`
14.2.0-19, `binutils` 2.44-3 with `libbinutils`, `libsframe1`, `libctf0`,
`libjansson4`), then point a gcc wrapper at the extracted sysroot with
`-B<sysroot>/usr/lib/x86_64-linux-gnu` and set `LD_LIBRARY_PATH` for binutils'
libraries. `rustup`/`cargo` are under `~/.cargo/bin` and may not be on `PATH`.

Validation results from the previous session:

- `cargo fmt --all -- --check`: clean
- `cargo clippy -p matrix2pipelight --all-targets -- -D warnings`: clean
- `cargo test --locked -p matrix2pipelight`: 17 passed, 0 failed
- `cargo check --target wasm32-unknown-unknown -p matrix2pipelight --lib`: pass
- `cargo build --release --locked -p matrix2pipelight`: pass

## Blockers / notes for the new session

- Pushing to `meta-introspector/wasm-actions` failed with:
  `remote: No anonymous write access.` / `fatal: Authentication failed for
  'https://github.com/meta-introspector/wasm-actions.git/'`.
- In the pipelight session, `GH_TOKEN` was invalid, there was no stored `gh`
  login and no SSH key/agent. The only credential helper token had read-only
  access to `meta-introspector/pipelight` (`push: false`) and returned HTTP
  502 `GitHub authorization unavailable` for
  `meta-introspector/wasm-actions`. No commits were pushed.
- The new session should push and open the PR if it has write access. If it
  does not, request write access or have the user apply the patch/commit.
- Do not modify `meta-introspector/lean-worker`. Do not push to the pipelight
  repo for this task.
- No Lean toolchain: validate only with Rust build/test. No network guarantee
  (`gh api`/GitHub API returned HTTP 502 at times). Keep commands under
  3m30s and report blockers instead of guessing credentials.
- The generated manifest uses the current pipelight `pipelines`/`steps`/
  `commands` schema; lean-worker's existing `pipelight.yml` uses the older
  `stages`/`artifacts`/`deploy` schema, so document that the generated file
  should be used as the build manifest or merged accordingly.

## Suggested PR

- Base: `main`, head: `feat/matrix2pipelight`
- Title: `feat: add matrix2pipelight to generate pipelight manifests`
- Body: summarize the crate/CLI, one-pipeline-per-entry behavior, system
  filtering, gokujo working directory, tests (10 passing), wasm32 lib check,
  README/lean-worker usage, and note the generated schema.