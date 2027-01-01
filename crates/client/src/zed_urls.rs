//! Contains helper functions for constructing URLs to various Zed-related pages.
//!
//! These URLs will adapt to the configured server URL in order to construct
//! links appropriate for the environment (e.g., by linking to a local copy of
//! zed.dev in development).

use http_client::{HttpClientWithUrl, Url};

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
