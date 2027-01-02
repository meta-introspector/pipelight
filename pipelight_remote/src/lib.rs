//! Remote execution support for pipelight.
//!
//! A pipeline can be handed to a remote builder instead of running locally.
//! The first backend is GitHub Actions: a workflow is dispatched, logs are
//! streamed, and the local command exits with the remote conclusion.
//!
//! The [`RemoteProvider`] and [`Backend`] traits are the extension point for
//! other builders (GitLab, a custom runner fleet, etc.).

pub mod backend;
pub mod error;
pub mod github;
pub mod install;

pub use backend::{Backend, DispatchOutcome, DispatchRequest, RemoteConfig, RemoteProvider};
pub use error::RemoteError;
pub use github::GitHubActions;
pub use install::{install_github_actions, InstallOptions, InstalledFiles};

/// Return the built-in backend for a provider.
///
/// Returns `None` for `Local` (run locally) and for providers without a
/// built-in implementation. Add a [`Backend`] implementation and extend this
/// match to support another remote builder.
pub fn backend_for(provider: RemoteProvider) -> Option<Box<dyn Backend>> {
    match provider {
        RemoteProvider::GitHubActions => Some(Box::new(GitHubActions)),
        RemoteProvider::Local => None,
    }
}
