use std::fmt;

use reqwest::StatusCode;
use serde_json::Value;
use thiserror::Error;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiError {
    pub status: StatusCode,
    pub code: Option<i64>,
    pub message: Option<String>,
    pub details: Vec<String>,
}

impl ApiError {
    pub(crate) fn from_response(status: StatusCode, body: &[u8]) -> Self {
        let value = serde_json::from_slice::<Value>(body).ok();
        let code = value.as_ref().and_then(|value| {
            let code = value.get("code")?;
            code.as_i64()
                .or_else(|| code.as_str().and_then(|code| code.parse().ok()))
        });
        let mut message = value.as_ref().and_then(|value| {
            ["message", "error", "status"]
                .into_iter()
                .find_map(|key| value.get(key).and_then(Value::as_str))
                .map(str::to_owned)
        });
        if let Some(description) = value
            .as_ref()
            .and_then(|value| value.get("error_description"))
            .and_then(Value::as_str)
            && !description.is_empty()
        {
            match &mut message {
                Some(message) => {
                    message.push_str(": ");
                    message.push_str(description);
                }
                None => message = Some(description.to_owned()),
            }
        }
        let details = value
            .as_ref()
            .and_then(|value| value.get("errors"))
            .and_then(Value::as_array)
            .map(|errors| {
                errors
                    .iter()
                    .filter_map(|error| {
                        error
                            .as_str()
                            .or_else(|| error.get("error_message").and_then(Value::as_str))
                    })
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        Self {
            status,
            code,
            message,
            details,
        }
    }

    pub fn is_unauthorized(&self) -> bool {
        self.status == StatusCode::UNAUTHORIZED
    }

    pub fn is_forbidden(&self) -> bool {
        self.status == StatusCode::FORBIDDEN
    }

    pub fn is_not_found(&self) -> bool {
        self.status == StatusCode::NOT_FOUND
    }

    pub fn is_rate_limited(&self) -> bool {
        self.status == StatusCode::TOO_MANY_REQUESTS
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "SoundCloud returned HTTP {}", self.status.as_u16())?;
        if let Some(code) = self.code {
            write!(f, " (code {code})")?;
        }
        if let Some(message) = &self.message {
            write!(f, ": {message}")?;
        }
        Ok(())
    }
}

impl std::error::Error for ApiError {}

#[derive(Debug, Error)]
#[non_exhaustive]
pub enum Error {
    #[error("invalid configuration: {0}")]
    Config(String),
    #[error("an OAuth token is required for this operation")]
    AuthRequired,
    #[error(transparent)]
    Api(#[from] ApiError),
    #[error("HTTP transport error: {0}")]
    Http(#[source] reqwest::Error),
    #[error("failed to decode {context}: {source}")]
    Decode {
        context: &'static str,
        #[source]
        source: serde_json::Error,
    },
    #[error("refusing to follow URL outside the API origin ({host})")]
    UntrustedUrl { host: String },
    #[error("client id discovery failed: {0}")]
    Discovery(String),
    #[error("invalid {name} header value")]
    InvalidHeader { name: &'static str },
    #[error("media error: {0}")]
    Media(String),
}

impl Error {
    pub(crate) fn transport(source: reqwest::Error) -> Self {
        Self::Http(source.without_url())
    }
}
