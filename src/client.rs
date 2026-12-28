use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{Mutex, RwLock};
use url::Url;

use crate::auth::{DiscoveryConfig, SecretString, oauth_header};
use crate::error::{Error, Result};

const DEFAULT_BASE_URL: &str = "https://api-v2.soundcloud.com/";
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);
const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const DEFAULT_USER_AGENT: &str = concat!("sc-rs-v2/", env!("CARGO_PKG_VERSION"));

type HttpConfigurator = Box<dyn FnOnce(reqwest::ClientBuilder) -> reqwest::ClientBuilder + Send>;

#[derive(Debug, Clone, Copy)]
pub struct RetryPolicy {
    pub(crate) max_retries: u32,
    pub(crate) base_delay: Duration,
    pub(crate) max_delay: Duration,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            max_retries: 2,
            base_delay: Duration::from_millis(250),
            max_delay: Duration::from_secs(5),
        }
    }
}

impl RetryPolicy {
    pub fn none() -> Self {
        Self {
            max_retries: 0,
            base_delay: Duration::ZERO,
            max_delay: Duration::ZERO,
        }
    }

    pub fn max_retries(mut self, max_retries: u32) -> Self {
        self.max_retries = max_retries;
        self
    }

    pub fn base_delay(mut self, base_delay: Duration) -> Self {
        self.base_delay = base_delay;
        self
    }

    pub fn max_delay(mut self, max_delay: Duration) -> Self {
        self.max_delay = max_delay;
        self
    }
}

pub(crate) struct AuthState {
    pub(crate) client_id: RwLock<Option<SecretString>>,
    pub(crate) oauth_token: RwLock<Option<SecretString>>,
    pub(crate) refresh: Mutex<()>,
    pub(crate) checked_stale: RwLock<Option<SecretString>>,
    pub(crate) discovery: Option<DiscoveryConfig>,
}

impl fmt::Debug for AuthState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AuthState")
            .field("discovery", &self.discovery)
            .finish_non_exhaustive()
    }
}

#[derive(Clone)]
pub struct Client {
    pub(crate) http: reqwest::Client,
    pub(crate) base_url: Url,
    pub(crate) timeout: Duration,
    pub(crate) retry: RetryPolicy,
    pub(crate) auth: Arc<AuthState>,
}

impl fmt::Debug for Client {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Client")
            .field("base_url", &self.base_url)
            .field("timeout", &self.timeout)
            .field("retry", &self.retry)
            .field("auth", &self.auth)
            .finish()
    }
}

impl Client {
    pub fn builder() -> ClientBuilder {
        ClientBuilder::default()
    }

    #[cfg(feature = "discover")]
    pub async fn discover() -> Result<Self> {
        let client = Self::builder().discover().build()?;
        client.ensure_client_id().await?;
        Ok(client)
    }

    pub async fn set_oauth_token(&self, token: impl Into<String>) -> Result<()> {
        let token = SecretString::new(token.into());
        if token.expose().trim().is_empty() {
            return Err(Error::Config("OAuth token must not be empty".into()));
        }
        oauth_header(&token)?;
        *self.auth.oauth_token.write().await = Some(token);
        Ok(())
    }

    pub async fn clear_oauth_token(&self) {
        *self.auth.oauth_token.write().await = None;
    }

    pub async fn has_oauth_token(&self) -> bool {
        self.auth.oauth_token.read().await.is_some()
    }
}

pub struct ClientBuilder {
    base_url: Url,
    client_id: Option<SecretString>,
    oauth_token: Option<SecretString>,
    discovery: Option<DiscoveryConfig>,
    timeout: Duration,
    connect_timeout: Duration,
    retry: RetryPolicy,
    http_config: Option<HttpConfigurator>,
}

impl fmt::Debug for ClientBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClientBuilder")
            .field("base_url", &self.base_url)
            .field("discovery", &self.discovery)
            .field("timeout", &self.timeout)
            .field("connect_timeout", &self.connect_timeout)
            .field("retry", &self.retry)
            .finish_non_exhaustive()
    }
}

impl Default for ClientBuilder {
    fn default() -> Self {
        Self {
            base_url: Url::parse(DEFAULT_BASE_URL).expect("valid default API URL"),
            client_id: None,
            oauth_token: None,
            discovery: None,
            timeout: DEFAULT_TIMEOUT,
            connect_timeout: DEFAULT_CONNECT_TIMEOUT,
            retry: RetryPolicy::default(),
            http_config: None,
        }
    }
}

impl ClientBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn base_url(mut self, raw: impl AsRef<str>) -> Result<Self> {
        let mut url =
            Url::parse(raw.as_ref()).map_err(|_| Error::Config("invalid base URL".into()))?;
        if !matches!(url.scheme(), "http" | "https")
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
        {
            return Err(Error::Config(
                "base URL must be http(s), without credentials, query or fragment".into(),
            ));
        }
        if !url.path().ends_with('/') {
            let path = format!("{}/", url.path());
            url.set_path(&path);
        }
        self.base_url = url;
        Ok(self)
    }

    pub fn client_id(mut self, client_id: impl Into<String>) -> Self {
        self.client_id = Some(SecretString::new(client_id.into()));
        self
    }

    pub fn oauth_token(mut self, token: impl Into<String>) -> Self {
        self.oauth_token = Some(SecretString::new(token.into()));
        self
    }

    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    pub fn connect_timeout(mut self, timeout: Duration) -> Self {
        self.connect_timeout = timeout;
        self
    }

    pub fn retry(mut self, retry: RetryPolicy) -> Self {
        self.retry = retry;
        self
    }

    pub fn http_config<F>(mut self, configure: F) -> Self
    where
        F: FnOnce(reqwest::ClientBuilder) -> reqwest::ClientBuilder + Send + 'static,
    {
        self.http_config = Some(Box::new(configure));
        self
    }

    #[cfg(feature = "discover")]
    pub fn discover(mut self) -> Self {
        self.discovery = Some(DiscoveryConfig::default());
        self
    }

    #[cfg(feature = "discover")]
    pub fn discovery_page(mut self, url: impl AsRef<str>) -> Result<Self> {
        self.discovery = Some(DiscoveryConfig::default().with_page_url(url.as_ref())?);
        Ok(self)
    }

    pub fn build(self) -> Result<Client> {
        if let Some(client_id) = &self.client_id
            && client_id.expose().trim().is_empty()
        {
            return Err(Error::Config("client_id must not be empty".into()));
        }
        if self.client_id.is_none() && self.discovery.is_none() {
            return Err(Error::Config(
                "provide a client_id or enable client id discovery".into(),
            ));
        }
        if let Some(token) = &self.oauth_token {
            if token.expose().trim().is_empty() {
                return Err(Error::Config("OAuth token must not be empty".into()));
            }
            oauth_header(token)?;
        }

        let mut http_builder = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(self.connect_timeout)
            .user_agent(DEFAULT_USER_AGENT);
        if let Some(configure) = self.http_config {
            http_builder = configure(http_builder);
        }
        let http = http_builder.build().map_err(Error::transport)?;

        Ok(Client {
            http,
            base_url: self.base_url,
            timeout: self.timeout,
            retry: self.retry,
            auth: Arc::new(AuthState {
                client_id: RwLock::new(self.client_id),
                oauth_token: RwLock::new(self.oauth_token),
                refresh: Mutex::new(()),
                checked_stale: RwLock::new(None),
                discovery: self.discovery,
            }),
        })
    }
}
