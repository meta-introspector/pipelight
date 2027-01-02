# Remote execution with pipelight

pipelight can hand a pipeline to GitHub Actions (and, through the backend
trait, other remote builders) while keeping the local command line
unchanged. The remote workflow installs and runs pipelight itself: a
composite action builds the pipelight CLI from a git ref (or reuses a cached
binary) and runs the requested pipeline.

## Install the GitHub Actions entry points

```console
pipelight remote install github-actions
```

This writes two repository-relative files:

- `.github/workflows/pipelight-remote.yml` — the workflow that dispatches
  and runs pipelight on GitHub Actions.
- `.github/actions/pipelight/action.yml` — a composite action that wraps the
  published `pipelight-action` and runs pipelight.

Useful options:

```console
# Scheduled nightly runs on self-hosted runners
pipelight remote install github-actions \
  --schedule "0 3 * * *" \
  --runner self-hosted \
  --labels linux,x64

# Custom workflow/action paths, source ref, and branch triggers
pipelight remote install github-actions \
  --workflow .github/workflows/remote.yml \
  --action .github/actions/pipelight/action.yml \
  --ref v1.2.3 \
  --action-ref main \
  --branches main,master

# Inspect the generated files without writing them
pipelight remote install github-actions --dry-run
```

The workflow triggers on pushes to the configured branches, pull requests,
the optional cron schedule, and `workflow_dispatch`. Its dispatch inputs are:

| input | default | purpose |
| --- | --- | --- |
| `pipeline` | `all` | Pipeline name, or `all` to run the whole manifest with `pipelight trigger`. |
| `manifest` | `pipelight.yml` | Manifest used by the remote run. |
| `runner` | `ubuntu-latest` | Runner label when the workflow does not pin self-hosted labels. |
| `pipelight_ref` | `master` | Pipelight source ref built/run by the action. |
| `pipelight_repo` | `https://github.com/meta-introspector/pipelight.git` | Pipelight source repository. |

The composite action passes its inputs to
`meta-introspector/pipelight/.github/actions/pipelight-action@<action-ref>`.
That action builds the CLI from the pipelight source (cached under
`~/.cache/pipelight-action`) or uses `pipelight-path`, and runs
`pipelight trigger` or `pipelight run <pipeline>` with `--attach` and
`--config`, so a failing pipeline fails the workflow. The generated action
does not download an install script.

Commit both generated files before using the workflow. `--force` overwrites
existing files; without it the installer refuses to clobber them.

## Run a pipeline remotely

```console
pipelight remote run --pipeline ci
pipelight remote run --pipeline all --no-wait
pipelight remote run --pipeline ci --ref v1.2.3 --repo https://github.com/meta-introspector/pipelight-fork.git
```

The command dispatches the installed workflow with `gh workflow run`, waits
for completion, streams the remote logs through `gh run watch`, and exits with
status 0 only when the remote conclusion is `success`. `--no-wait` prints the
run URL and returns immediately. `--timeout` bounds the wait.

`pipelight remote run` requires `gh` authenticated for the target repository
and the workflow to exist in the repository. It does not download artifacts in
this version; logs are streamed and the run URL is reported.

## Transparent handoff from `pipelight run`

Add a `remote` section to a pipeline's options:

```yaml
pipelines:
  - name: ci
    options:
      remote:
        provider: github-actions
        workflow: .github/workflows/pipelight-remote.yml
        runner: ubuntu-latest
        pipelight-ref: master
        wait: true
        timeout-secs: 1800
    steps:
      - name: test
        commands:
          - cargo test
```

Then:

```console
pipelight run ci
```

pipelight dispatches the configured workflow instead of running the steps
locally, streams the remote logs, and exits with the remote status. Set
`wait: false` (or `PIPELIGHT_REMOTE_WAIT=0`) to dispatch and return without
waiting; `pipelight run ci --attach false` also dispatches without waiting.

A pipeline can set `provider: local` to keep it on the local machine even when
other pipelines in the same manifest use a remote provider (equivalent to
`PIPELIGHT_REMOTE=local` for that pipeline).

Environment variables override the pipeline configuration:

- `PIPELIGHT_REMOTE=github-actions|local` (or `github`, `gha`)
- `PIPELIGHT_REMOTE_RUNNER`
- `PIPELIGHT_REMOTE_LABELS` (comma-separated; runner labels are fixed when the
  workflow pins self-hosted labels)
- `PIPELIGHT_REMOTE_WORKFLOW`
- `PIPELIGHT_REMOTE_REF` (pipelight source ref)
- `PIPELIGHT_REMOTE_REPO` (pipelight source repository)
- `PIPELIGHT_REMOTE_MANIFEST`
- `PIPELIGHT_REMOTE_TIMEOUT` (seconds)
- `PIPELIGHT_REMOTE_WAIT=0|false`

`PIPELIGHT_REMOTE=local` explicitly runs the pipeline locally. The `repo` and
`manifest` keys in `options.remote` describe the remote pipelight source and
manifest; the local manifest path is passed to the workflow as the `manifest`
input, so the manifest must exist in the commit/ref the workflow runs from
(for example, commit it before dispatching). Running from a subdirectory or
with an absolute manifest path is not supported by the transparent handoff;
use `pipelight remote run` with a repository-relative manifest instead.

## Generate a manifest from a Nix matrix

`pipelight remote generate` uses the `matrix2pipelight` crate (git dependency
pinned to the `meta-introspector/wasm-actions` PR, commit `3136bd1`) to turn a
Nix `githubActions` matrix JSON into one pipelight pipeline per matrix entry:

```console
pipelight remote generate --matrix matrix.json -o pipelight.yml
pipelight remote generate --matrix matrix.json \
  --systems x86_64-linux,aarch64-linux \
  --gokujo-working-directory minimal \
  -o build-pipelines.yml
```

The input can be a bare array, `{"include": [...]}`,
`{"matrix": {"include": [...]}}`, or the whole flake output with `checks` and
`matrix.include`. Generation options match `matrix2pipelight`: `--systems`,
`--build-command`, `--devshell-command`, `--test-command`,
`--artifact-command`, `--gokujo-working-directory`, `--no-gokujo`, and
`--no-dev-shell`. The generated file is a complete pipelight manifest; merge
its `pipelines` entries into an existing manifest or use it as the build
manifest.

## Runners, scheduling, and limits

- Scheduling is GitHub Actions `schedule:` (cron in UTC). The installer adds
  it only when `--schedule` is supplied.
- The installer targets runner labels via `runs-on`; without `--labels` the
  workflow uses the `runner` input (default `ubuntu-latest`). With `--labels`,
  the first label is `self-hosted` when `--self-hosted` is passed and the
  `runner` value otherwise, followed by the supplied labels. GitHub-hosted
  runners and self-hosted runners are both supported by the workflow;
  `remote run --runner` overrides the runner input for workflows that do not
  pin labels.
- The installer does not register runner machines or create ARC/autoscaled
  runners. Registration is an organization/repository administrator action
  (or an ARC controller); the workflow can only target the labels once runners
  exist. Custom self-hosted labels may require an `actionlint` allowlist for
  local linting.
- GitHub-hosted runners and self-hosted runners are both supported by the
  workflow; `remote run --runner` overrides the runner input for workflows
  that do not pin labels.
- The GitHub backend uses the `gh` CLI. It does not use a direct REST client,
  so token/enterprise-host behavior follows `gh`.
- Other builders are extension points: implement
  `pipelight_remote::Backend` (dispatch/wait) and add a `RemoteProvider`
  variant/parser. Only `github-actions` and the `local` opt-out are built in.

## Nix

The CLI is exposed as a flake package and app:

```console
nix run .#pipelight-remote remote install github-actions --dry-run
nix run github:meta-introspector/pipelight#pipelight-remote remote run --pipeline ci
```

`packages.pipelight-remote` and `apps.pipelight-remote` point at the same
pipelight package as `packages.default`; the command itself provides the
install/generate/run behavior.