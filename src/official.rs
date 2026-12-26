//! Optional helpers for the official SoundCloud API.
//!
//! The private web API cannot upload audio without additional signed flows.
//! This module talks to the documented public API instead and is enabled by
//! the `official` feature.

use std::fmt;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use rand::distributions::Alphanumeric;
use rand::{Rng, thread_rng};
use reqwest::Url;
use reqwest::header::ACCEPT;
use reqwest::multipart::{Form, Part};
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::auth::{SecretString, oauth_header};
use crate::error::{ApiError, Error, Result};

const AUTHORIZE_URL: &str = "https://secure.soundcloud.com/authorize";
const TOKEN_URL: &str = "https://secure.soundcloud.com/oauth/token";
const UPLOAD_URL: &str = "https://api.soundcloud.com/tracks";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Clone, PartialEq, Eq)]
pub struct PkceFlow {
    verifier: String,
    challenge: String,
    state: String,
}

impl PkceFlow {
    pub fn generate() -> Self {
        let verifier = random_token(64);
        let challenge = code_challenge(&verifier).expect("generated verifier is valid");
        Self {
            verifier,
            challenge,
            state: random_token(32),
        }
    }

    pub fn from_verifier(verifier: impl Into<String>) -> Result<Self> {
        let verifier = verifier.into();
        let challenge = code_challenge(&verifier)?;
        Ok(Self {
            verifier,
            challenge,
            state: random_token(32),
        })
    }

    pub fn with_state(mut self, state: impl Into<String>) -> Self {
        self.state = state.into();
        self
    }

    pub fn verifier(&self) -> &str {
        &self.verifier
    }

    pub fn challenge(&self) -> &str {
        &self.challenge
    }

    pub fn state(&self) -> &str {
        &self.state
    }

    pub fn authorization_url(&self, client_id: &str, redirect_uri: &str) -> Result<Url> {
        if client_id.trim().is_empty() || redirect_uri.trim().is_empty() || self.state.is_empty() {
            return Err(Error::Config(
                "client_id, redirect_uri and state must not be empty".into(),
            ));
        }
        let mut url = Url::parse(AUTHORIZE_URL).expect("valid authorization URL");
        url.query_pairs_mut()
            .append_pair("client_id", client_id)
            .append_pair("redirect_uri", redirect_uri)
            .append_pair("response_type", "code")
            .append_pair("code_challenge", &self.challenge)
            .append_pair("code_challenge_method", "S256")
            .append_pair("state", &self.state);
        Ok(url)
    }
}

impl fmt::Debug for PkceFlow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PkceFlow")
            .field("verifier", &"[REDACTED]")
            .field("challenge", &self.challenge)
            .field("state", &"[REDACTED]")
            .finish()
    }
}

pub fn code_challenge(verifier: &str) -> Result<String> {
    let valid = (43..=128).contains(&verifier.len())
        && verifier
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~'));
    if !valid {
        return Err(Error::Config(
            "PKCE verifier must be 43 to 128 unreserved ASCII characters".into(),
        ));
    }
    Ok(URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes())))
}

#[derive(Clone, PartialEq, Eq)]
pub struct TokenSet {
    access_token: SecretString,
    refresh_token: Option<SecretString>,
    token_type: Option<String>,
    expires_in: Option<u64>,
    scope: Option<String>,
}

impl TokenSet {
    pub fn access_token(&self) -> &str {
        self.access_token.expose()
    }

    pub fn refresh_token(&self) -> Option<&str> {
        self.refresh_token.as_ref().map(SecretString::expose)
    }

    pub fn token_type(&self) -> Option<&str> {
        self.token_type.as_deref()
    }

    pub fn expires_in(&self) -> Option<u64> {
        self.expires_in
    }

    pub fn scope(&self) -> Option<&str> {
        self.scope.as_deref()
    }
}

impl fmt::Debug for TokenSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TokenSet")
            .field("access_token", &"[REDACTED]")
            .field("refresh_token", &"[REDACTED]")
            .field("token_type", &self.token_type)
            .field("expires_in", &self.expires_in)
            .field("scope", &self.scope)
            .finish()
    }
}

#[derive(Deserialize)]
struct RawTokenSet {
    access_token: String,
    refresh_token: Option<String>,
    token_type: Option<String>,
    expires_in: Option<u64>,
    scope: Option<String>,
}

#[derive(Clone)]
pub struct OfficialOAuth {
    http: reqwest::Client,
    token_url: Url,
    client_id: SecretString,
    client_secret: SecretString,
}

impl fmt::Debug for OfficialOAuth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OfficialOAuth")
            .field("token_url", &self.token_url)
            .field("client_id", &"[REDACTED]")
            .field("client_secret", &"[REDACTED]")
            .finish()
    }
}

impl OfficialOAuth {
    pub fn new(client_id: impl Into<String>, client_secret: impl Into<String>) -> Result<Self> {
        Self::with_token_url(TOKEN_URL, client_id, client_secret)
    }

    pub fn with_token_url(
        token_url: impl AsRef<str>,
        client_id: impl Into<String>,
        client_secret: impl Into<String>,
    ) -> Result<Self> {
        let client_id = SecretString::new(client_id.into());
        let client_secret = SecretString::new(client_secret.into());
        if client_id.expose().trim().is_empty() || client_secret.expose().trim().is_empty() {
            return Err(Error::Config(
                "official client_id and client_secret must not be empty".into(),
            ));
        }
        let token_url = parse_http_url(token_url.as_ref())?;
        Ok(Self {
            http: default_http()?,
            token_url,
            client_id,
            client_secret,
        })
    }

    pub async fn exchange_code(
        &self,
        code: &str,
        redirect_uri: &str,
        code_verifier: &str,
    ) -> Result<TokenSet> {
        if code.trim().is_empty() || redirect_uri.trim().is_empty() {
            return Err(Error::Config(
                "authorization code and redirect_uri must not be empty".into(),
            ));
        }
        code_challenge(code_verifier)?;
        self.token_request(
            vec![
                ("grant_type", "authorization_code"),
                ("client_id", self.client_id.expose()),
                ("client_secret", self.client_secret.expose()),
                ("redirect_uri", redirect_uri),
                ("code_verifier", code_verifier),
                ("code", code),
            ],
            false,
        )
        .await
    }

    pub async fn refresh(&self, refresh_token: &str) -> Result<TokenSet> {
        if refresh_token.trim().is_empty() {
            return Err(Error::Config("refresh token must not be empty".into()));
        }
        self.token_request(
            vec![
                ("grant_type", "refresh_token"),
                ("client_id", self.client_id.expose()),
                ("client_secret", self.client_secret.expose()),
                ("refresh_token", refresh_token),
            ],
            false,
        )
        .await
    }

    pub async fn client_credentials(&self) -> Result<TokenSet> {
        self.token_request(vec![("grant_type", "client_credentials")], true)
            .await
    }

    async fn token_request(
        &self,
        form: Vec<(&str, &str)>,
        basic_auth: bool,
    ) -> Result<TokenSet> {
        let mut request = self
            .http
            .post(self.token_url.clone())
            .header(ACCEPT, "application/json")
            .timeout(REQUEST_TIMEOUT)
            .form(&form);
        if basic_auth {
            request = request.basic_auth(
                self.client_id.expose(),
                Some(self.client_secret.expose()),
            );
        }
        let response = request.send().await.map_err(Error::transport)?;
        let status = response.status();
        let bytes = response.bytes().await.map_err(Error::transport)?;
        if !status.is_success() {
            return Err(Error::Api(ApiError::from_response(status, &bytes)));
        }
        let raw: RawTokenSet =
            serde_json::from_slice(&bytes).map_err(|source| Error::Decode {
                context: "OAuth token",
                source,
            })?;
        if raw.access_token.trim().is_empty() {
            return Err(Error::Config(
                "OAuth response contained an empty access token".into(),
            ));
        }
        Ok(TokenSet {
            access_token: SecretString::new(raw.access_token),
            refresh_token: raw.refresh_token.map(SecretString::new),
            token_type: raw.token_type,
            expires_in: raw.expires_in,
            scope: raw.scope,
        })
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct UploadTrack {
    title: String,
    artist: Option<String>,
    description: Option<String>,
    genre: Option<String>,
    tag_list: Option<String>,
    sharing: Option<String>,
    filename: String,
    content_type: String,
    data: Vec<u8>,
}

impl UploadTrack {
    pub fn new(
        title: impl Into<String>,
        filename: impl Into<String>,
        data: impl Into<Vec<u8>>,
    ) -> Self {
        Self {
            title: title.into(),
            artist: None,
            description: None,
            genre: None,
            tag_list: None,
            sharing: None,
            filename: filename.into(),
            content_type: "application/octet-stream".into(),
            data: data.into(),
        }
    }

    pub fn artist(mut self, artist: impl Into<String>) -> Self {
        self.artist = Some(artist.into());
        self
    }

    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn genre(mut self, genre: impl Into<String>) -> Self {
        self.genre = Some(genre.into());
        self
    }

    pub fn tag_list(mut self, tags: impl Into<String>) -> Self {
        self.tag_list = Some(tags.into());
        self
    }

    pub fn sharing(mut self, sharing: impl Into<String>) -> Self {
        self.sharing = Some(sharing.into());
        self
    }

    pub fn content_type(mut self, content_type: impl Into<String>) -> Self {
        self.content_type = content_type.into();
        self
    }
}

impl fmt::Debug for UploadTrack {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UploadTrack")
            .field("title", &self.title)
            .field("artist", &self.artist)
            .field("filename", &self.filename)
            .field("content_type", &self.content_type)
            .field("data_len", &self.data.len())
            .finish_non_exhaustive()
    }
}

#[derive(Clone)]
pub struct OfficialClient {
    http: reqwest::Client,
    upload_url: Url,
    access_token: SecretString,
}

impl fmt::Debug for OfficialClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OfficialClient")
            .field("upload_url", &self.upload_url)
            .field("access_token", &"[REDACTED]")
            .finish()
    }
}

impl OfficialClient {
    pub fn new(access_token: impl Into<String>) -> Result<Self> {
        Self::with_upload_url(UPLOAD_URL, access_token)
    }

    pub fn with_upload_url(
        upload_url: impl AsRef<str>,
        access_token: impl Into<String>,
    ) -> Result<Self> {
        let access_token = SecretString::new(access_token.into());
        if access_token.expose().trim().is_empty() {
            return Err(Error::Config("access token must not be empty".into()));
        }
        oauth_header(&access_token)?;
        Ok(Self {
            http: default_http()?,
            upload_url: parse_http_url(upload_url.as_ref())?,
            access_token,
        })
    }

    pub async fn upload_track(&self, upload: &UploadTrack) -> Result<Value> {
        if upload.title.trim().is_empty() || upload.filename.trim().is_empty() {
            return Err(Error::Config(
                "upload title and filename must not be empty".into(),
            ));
        }
        if upload.data.is_empty() {
            return Err(Error::Config("upload audio is empty".into()));
        }
        if upload.filename.contains('\r') || upload.filename.contains('\n') {
            return Err(Error::Config("upload filename contains a newline".into()));
        }
        let asset = Part::bytes(upload.data.clone())
            .file_name(upload.filename.clone())
            .mime_str(&upload.content_type)
            .map_err(|_| Error::Config("invalid upload MIME type".into()))?;
        let mut form = Form::new()
            .text("track[title]", upload.title.clone())
            .part("track[asset_data]", asset);
        for (name, value) in [
            ("track[artist]", &upload.artist),
            ("track[description]", &upload.description),
            ("track[genre]", &upload.genre),
            ("track[tag_list]", &upload.tag_list),
            ("track[sharing]", &upload.sharing),
        ] {
            if let Some(value) = value {
                form = form.text(name, value.clone());
            }
        }
        let response = self
            .http
            .post(self.upload_url.clone())
            .header(ACCEPT, "application/json")
            .header(reqwest::header::AUTHORIZATION, oauth_header(&self.access_token)?)
            .multipart(form)
            .send()
            .await
            .map_err(Error::transport)?;
        let status = response.status();
        let bytes = response.bytes().await.map_err(Error::transport)?;
        if !status.is_success() {
            return Err(Error::Api(ApiError::from_response(status, &bytes)));
        }
        if bytes.is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_slice(&bytes).map_err(|source| Error::Decode {
            context: "official upload",
            source,
        })
    }
}

fn default_http() -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(10))
        .user_agent(concat!("sc-rs-v2/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(Error::transport)
}

fn parse_http_url(raw: &str) -> Result<Url> {
    let url = Url::parse(raw).map_err(|_| Error::Config("invalid official API URL".into()))?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(Error::Config(
            "official API URL must use http(s) and contain no credentials".into(),
        ));
    }
    Ok(url)
}

fn random_token(length: usize) -> String {
    thread_rng()
        .sample_iter(&Alphanumeric)
        .take(length)
        .map(char::from)
        .collect()
}
