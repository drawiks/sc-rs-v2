use std::time::Duration;

use reqwest::header::{ACCEPT, RETRY_AFTER};
use reqwest::{Method, StatusCode, Url};
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::auth::{SecretString, oauth_header};
use crate::client::Client;
use crate::error::{ApiError, Error, Result};

#[derive(Debug, Clone)]
pub(crate) enum RequestBody {
    Json(Value),
}

impl Client {
    pub(crate) fn endpoint(&self, path: &str) -> Result<Url> {
        self.base_url
            .join(path.trim_start_matches('/'))
            .map_err(|_| Error::Config("invalid endpoint path".into()))
    }

    pub(crate) fn resolve_next_href(&self, href: &str) -> Result<Url> {
        let mut url = Url::parse(href)
            .or_else(|_| self.base_url.join(href))
            .map_err(|_| Error::Config("invalid next_href".into()))?;
        let trusted = matches!(url.scheme(), "http" | "https")
            && url.origin() == self.base_url.origin()
            && url.username().is_empty()
            && url.password().is_none();
        if !trusted {
            return Err(Error::UntrustedUrl {
                host: url.host_str().unwrap_or_default().to_owned(),
            });
        }
        let query: Vec<(String, String)> = url
            .query_pairs()
            .filter(|(key, _)| key != "client_id" && key != "oauth_token")
            .map(|(key, value)| (key.into_owned(), value.into_owned()))
            .collect();
        url.set_query(None);
        url.query_pairs_mut().extend_pairs(query);
        Ok(url)
    }

    pub(crate) async fn get_json<T: DeserializeOwned>(
        &self,
        url: Url,
        context: &'static str,
    ) -> Result<T> {
        self.send_json(Method::GET, url, None, context).await
    }

    pub(crate) async fn send_json<T: DeserializeOwned>(
        &self,
        method: Method,
        url: Url,
        body: Option<RequestBody>,
        context: &'static str,
    ) -> Result<T> {
        let response = self.send_authenticated(method, url, body).await?;
        let status = response.status();
        let bytes = response.bytes().await.map_err(Error::transport)?;
        if !status.is_success() {
            return Err(Error::Api(ApiError::from_response(status, &bytes)));
        }
        serde_json::from_slice(&bytes).map_err(|source| Error::Decode { context, source })
    }

    pub(crate) async fn send_empty(
        &self,
        method: Method,
        url: Url,
        body: Option<RequestBody>,
    ) -> Result<()> {
        let response = self.send_authenticated(method, url, body).await?;
        let status = response.status();
        if status.is_success() {
            return Ok(());
        }
        let bytes = response.bytes().await.map_err(Error::transport)?;
        Err(Error::Api(ApiError::from_response(status, &bytes)))
    }

    pub(crate) async fn require_oauth(&self) -> Result<()> {
        if self.auth.oauth_token.read().await.is_some() {
            Ok(())
        } else {
            Err(Error::AuthRequired)
        }
    }

    /// Sends a JSON request to an API-v2 path that does not have a typed wrapper yet.
    ///
    /// `path` must be relative to the API root, without a query string or fragment.
    /// `client_id` and the configured OAuth token are added by the transport.
    pub async fn raw_request(
        &self,
        method: Method,
        path: &str,
        query: &[(&str, &str)],
        body: Option<Value>,
    ) -> Result<Value> {
        let relative = path.trim_start_matches('/');
        if relative.is_empty()
            || path.starts_with("//")
            || relative.contains("://")
            || relative.contains('\\')
            || relative.contains('?')
            || relative.contains('#')
            || relative
                .split('/')
                .any(|segment| segment == ".." || segment == "." || segment.is_empty())
        {
            return Err(Error::Config(
                "raw API path must be a relative path without empty segments, query or fragment"
                    .into(),
            ));
        }
        let mut url = self.endpoint(relative)?;
        if url.origin() != self.base_url.origin() || !url.path().starts_with(self.base_url.path()) {
            return Err(Error::UntrustedUrl {
                host: url.host_str().unwrap_or_default().to_owned(),
            });
        }
        url.query_pairs_mut().extend_pairs(query);
        let body = body.map(RequestBody::Json);
        let response = self.send_authenticated(method, url, body).await?;
        let status = response.status();
        let bytes = response.bytes().await.map_err(Error::transport)?;
        if !status.is_success() {
            return Err(Error::Api(ApiError::from_response(status, &bytes)));
        }
        if bytes.is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_slice(&bytes).map_err(|source| Error::Decode {
            context: "raw response",
            source,
        })
    }

    pub(crate) async fn ensure_client_id(&self) -> Result<SecretString> {
        if let Some(client_id) = self.auth.client_id.read().await.clone() {
            return Ok(client_id);
        }
        let _guard = self.auth.refresh.lock().await;
        if let Some(client_id) = self.auth.client_id.read().await.clone() {
            return Ok(client_id);
        }
        let client_id = self.discover_id().await?;
        *self.auth.client_id.write().await = Some(client_id.clone());
        *self.auth.checked_stale.write().await = None;
        Ok(client_id)
    }

    #[cfg(feature = "discover")]
    pub async fn refresh_client_id(&self) -> Result<()> {
        let config = self
            .auth
            .discovery
            .as_ref()
            .ok_or_else(|| Error::Config("client id discovery is not enabled".into()))?;
        let _guard = self.auth.refresh.lock().await;
        let client_id =
            crate::discover::discover_client_id(&self.http, config, self.timeout).await?;
        *self.auth.client_id.write().await = Some(client_id);
        *self.auth.checked_stale.write().await = None;
        Ok(())
    }

    #[cfg(not(feature = "discover"))]
    pub async fn refresh_client_id(&self) -> Result<()> {
        Err(Error::Config(
            "this build does not include client id discovery".into(),
        ))
    }

    async fn discover_id(&self) -> Result<SecretString> {
        let config = self
            .auth
            .discovery
            .as_ref()
            .ok_or_else(|| Error::Config("client_id is missing".into()))?;
        #[cfg(feature = "discover")]
        {
            crate::discover::discover_client_id(&self.http, config, self.timeout).await
        }
        #[cfg(not(feature = "discover"))]
        {
            let _ = config;
            Err(Error::Config(
                "this build does not include client id discovery".into(),
            ))
        }
    }

    async fn refresh_if_stale(&self, stale: &SecretString) -> Result<Option<SecretString>> {
        if self.auth.discovery.is_none() {
            return Ok(None);
        }
        let _guard = self.auth.refresh.lock().await;
        if let Some(current) = self.auth.client_id.read().await.clone()
            && current != *stale
        {
            return Ok(Some(current));
        }
        if self.auth.checked_stale.read().await.as_ref() == Some(stale) {
            return Ok(None);
        }
        let fresh = self.discover_id().await?;
        if fresh != *stale {
            *self.auth.client_id.write().await = Some(fresh.clone());
            *self.auth.checked_stale.write().await = None;
            Ok(Some(fresh))
        } else {
            *self.auth.checked_stale.write().await = Some(stale.clone());
            Ok(None)
        }
    }

    async fn send_authenticated(
        &self,
        method: Method,
        url: Url,
        body: Option<RequestBody>,
    ) -> Result<reqwest::Response> {
        let mut refreshed = false;
        loop {
            let client_id = self.ensure_client_id().await?;
            let signed_url = with_client_id(&url, client_id.expose())?;
            let response = self
                .send_with_retries(&method, signed_url, body.as_ref())
                .await?;
            if response.status() == StatusCode::UNAUTHORIZED
                && !refreshed
                && is_safe_method(&method)
                && self.refresh_if_stale(&client_id).await?.is_some()
            {
                refreshed = true;
                continue;
            }
            return Ok(response);
        }
    }

    async fn send_with_retries(
        &self,
        method: &Method,
        url: Url,
        body: Option<&RequestBody>,
    ) -> Result<reqwest::Response> {
        let max_retries = if *method == Method::GET {
            self.retry.max_retries
        } else {
            0
        };
        for attempt in 0..=max_retries {
            match self.send_once(method, url.clone(), body).await {
                Ok(response) if should_retry_status(response.status()) && attempt < max_retries => {
                    let retry_after = parse_retry_after(response.headers());
                    if retry_after.is_some_and(|delay| delay > self.retry.max_delay) {
                        return Ok(response);
                    }
                    drop(response);
                    self.wait_before_retry(attempt, retry_after).await;
                }
                Ok(response) => return Ok(response),
                Err(error) if attempt < max_retries => {
                    let _ = error;
                    self.wait_before_retry(attempt, None).await;
                }
                Err(error) => return Err(Error::transport(error)),
            }
        }
        unreachable!("retry loop always returns")
    }

    async fn send_once(
        &self,
        method: &Method,
        url: Url,
        body: Option<&RequestBody>,
    ) -> std::result::Result<reqwest::Response, reqwest::Error> {
        let mut request = self
            .http
            .request(method.clone(), url)
            .header(ACCEPT, "application/json")
            .timeout(self.timeout);
        if let Some(token) = self.auth.oauth_token.read().await.clone() {
            // Validated when the token is stored.
            let value = oauth_header(&token).expect("stored OAuth token is valid");
            request = request.header(reqwest::header::AUTHORIZATION, value);
        }
        match body {
            Some(RequestBody::Json(value)) => request.json(value),
            None => request,
        }
        .send()
        .await
    }

    async fn wait_before_retry(&self, attempt: u32, retry_after: Option<Duration>) {
        let exponential = self
            .retry
            .base_delay
            .saturating_mul(1u32 << attempt.min(20));
        let delay = retry_after.unwrap_or_else(|| exponential.min(self.retry.max_delay));
        if !delay.is_zero() {
            tokio::time::sleep(delay).await;
        }
    }
}

fn with_client_id(url: &Url, client_id: &str) -> Result<Url> {
    let mut url = url.clone();
    let query: Vec<(String, String)> = url
        .query_pairs()
        .filter(|(key, _)| key != "client_id" && key != "oauth_token")
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect();
    url.set_query(None);
    {
        let mut pairs = url.query_pairs_mut();
        pairs.extend_pairs(query);
        pairs.append_pair("client_id", client_id);
    }
    Ok(url)
}

fn should_retry_status(status: StatusCode) -> bool {
    matches!(
        status,
        StatusCode::TOO_MANY_REQUESTS
            | StatusCode::INTERNAL_SERVER_ERROR
            | StatusCode::BAD_GATEWAY
            | StatusCode::SERVICE_UNAVAILABLE
            | StatusCode::GATEWAY_TIMEOUT
    )
}

fn is_safe_method(method: &Method) -> bool {
    *method == Method::GET || *method == Method::HEAD
}

fn parse_retry_after(headers: &reqwest::header::HeaderMap) -> Option<Duration> {
    headers
        .get(RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse::<u64>()
        .ok()
        .map(Duration::from_secs)
}
