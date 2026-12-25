use std::fmt;

use reqwest::header::HeaderValue;
use url::Url;

use crate::error::{Error, Result};

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct SecretString(String);

impl SecretString {
    pub(crate) fn new(value: String) -> Self {
        Self(value)
    }

    pub(crate) fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SecretString {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[REDACTED]")
    }
}

#[derive(Debug, Clone)]
pub(crate) struct DiscoveryConfig {
    pub(crate) page_url: Url,
    pub(crate) max_assets: usize,
}

impl Default for DiscoveryConfig {
    fn default() -> Self {
        Self {
            page_url: Url::parse("https://soundcloud.com/").expect("valid default discovery URL"),
            max_assets: 24,
        }
    }
}

impl DiscoveryConfig {
    pub(crate) fn with_page_url(mut self, raw: &str) -> Result<Self> {
        let url = Url::parse(raw).map_err(|_| Error::Config("invalid discovery URL".into()))?;
        if !matches!(url.scheme(), "http" | "https")
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err(Error::Config(
                "discovery URL must be an http(s) URL without credentials".into(),
            ));
        }
        self.page_url = url;
        Ok(self)
    }
}

pub(crate) fn oauth_header(secret: &SecretString) -> Result<HeaderValue> {
    let mut value = HeaderValue::from_str(&format!("OAuth {}", secret.expose())).map_err(|_| {
        Error::InvalidHeader {
            name: "Authorization",
        }
    })?;
    value.set_sensitive(true);
    Ok(value)
}
