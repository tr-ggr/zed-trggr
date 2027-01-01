//! Contains helper functions for constructing URLs to various Zed-related pages.
//!
//! These URLs will adapt to the configured server URL in order to construct
//! links appropriate for the environment (e.g., by linking to a local copy of
//! zed.dev in development).

use gpui::App;
use http_client::{HttpClientWithUrl, Url};
use settings::Settings;

use crate::ClientSettings;

/// Routes requests to the Zed API, which is separate from Cloud.
pub trait ApiUrlExt {
    fn build_api_url(&self, path: &str, query: &[(&str, &str)]) -> anyhow::Result<Url>;
}

impl ApiUrlExt for HttpClientWithUrl {
    fn build_api_url(&self, path: &str, query: &[(&str, &str)]) -> anyhow::Result<Url> {
        let base = self.base_url();
        let base = match base.as_str() {
            "https://zed.dev" => "https://api.zed.dev",
            "https://staging.zed.dev" => "https://api-staging.zed.dev",
            "http://localhost:3000" => "http://localhost:8080",
            server => server,
        };
        Ok(Url::parse_with_params(&format!("{base}{path}"), query)?)
    }
}

fn server_url(cx: &App) -> &str {
    &ClientSettings::get_global(cx).server_url
}

/// Returns the URL to the account page on zed.dev.
pub fn account_url(cx: &App) -> String {
    format!("{server_url}/account", server_url = server_url(cx))
}

/// Returns the URL to the start trial page on zed.dev.
pub fn start_trial_url(cx: &App) -> String {
    format!(
        "{server_url}/account/start-trial",
        server_url = server_url(cx)
    )
}

/// Returns the URL to the upgrade page on zed.dev.
pub fn upgrade_to_zed_pro_url(cx: &App) -> String {
    format!("{server_url}/account/upgrade", server_url = server_url(cx))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn api_urls_route_known_sites_and_keep_explicit_server_paths() -> anyhow::Result<()> {
        for (site, api) in [
            ("https://zed.dev", "https://api.zed.dev"),
            ("https://staging.zed.dev", "https://api-staging.zed.dev"),
            ("http://localhost:3000", "http://localhost:8080"),
            ("https://example.org/api", "https://example.org/api"),
        ] {
            let client =
                HttpClientWithUrl::new(Arc::new(http_client::BlockedHttpClient), site, None);
            assert_eq!(
                client
                    .build_api_url("/extensions", &[("q", "C++")])?
                    .as_str(),
                format!("{api}/extensions?q=C%2B%2B")
            );
        }
        Ok(())
    }
}
