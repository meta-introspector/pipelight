use pipelight_remote::{RemoteConfig, RemoteProvider};

#[test]
fn parses_github_actions_configuration() {
    let config: RemoteConfig = serde_yaml::from_str(
        "provider: github-actions\nrunner: self-hosted\nwait: false\ntimeout-secs: 60\n",
    )
    .unwrap();

    assert_eq!(config.provider, RemoteProvider::GitHubActions);
    assert_eq!(config.runner.as_deref(), Some("self-hosted"));
    assert_eq!(config.wait, Some(false));
    assert_eq!(config.timeout_secs, Some(60));
}

#[test]
fn defaults_to_github_actions_and_waiting() {
    let config: RemoteConfig = serde_yaml::from_str("runner: ubuntu-latest\n").unwrap();

    assert_eq!(config.provider, RemoteProvider::GitHubActions);
    assert_eq!(config.wait, Some(true));
    assert_eq!(config.timeout_secs, Some(1800));
}

#[test]
fn parses_local_provider() {
    let config: RemoteConfig = serde_yaml::from_str("provider: local\n").unwrap();

    assert_eq!(config.provider, RemoteProvider::Local);
}

#[test]
fn provider_parsing_normalizes_names() {
    assert_eq!(
        RemoteProvider::parse("github-actions"),
        Some(RemoteProvider::GitHubActions)
    );
    assert_eq!(
        RemoteProvider::parse("GitHub_Actions"),
        Some(RemoteProvider::GitHubActions)
    );
    assert_eq!(RemoteProvider::parse("local"), Some(RemoteProvider::Local));
    assert_eq!(RemoteProvider::parse("gitlab"), None);
}

#[test]
fn backend_selection_matches_providers() {
    assert!(pipelight_remote::backend_for(RemoteProvider::GitHubActions).is_some());
    assert!(pipelight_remote::backend_for(RemoteProvider::Local).is_none());
}
