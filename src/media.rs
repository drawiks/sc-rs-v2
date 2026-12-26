use std::fmt;
use std::pin::Pin;

use bytes::Bytes;
use futures_core::Stream;
use futures_util::StreamExt;
use reqwest::header::{ACCEPT, LOCATION};
use reqwest::{StatusCode, Url};
use serde::Deserialize;

use crate::client::Client;
use crate::error::{ApiError, Error, Result};
use crate::hls::HlsPlaylist;
use crate::models::Transcoding;

const MAX_MEDIA_REDIRECTS: usize = 6;
const MAX_HLS_BYTES: usize = 2 * 1024 * 1024;

pub type ByteStream = Pin<Box<dyn Stream<Item = Result<Bytes>> + Send + 'static>>;

#[derive(Clone, PartialEq, Eq)]
pub struct ResolvedStream {
    url: Url,
}

impl ResolvedStream {
    pub fn url(&self) -> &str {
        self.url.as_str()
    }
}

impl fmt::Debug for ResolvedStream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ResolvedStream")
            .field("host", &self.url.host_str())
            .field("url", &"[REDACTED]")
            .finish()
    }
}

#[derive(Deserialize)]
struct TranscodingUrl {
    url: String,
}

impl Client {
    pub async fn resolve_transcoding(&self, transcoding: &Transcoding) -> Result<ResolvedStream> {
        if transcoding.url.trim().is_empty() {
            return Err(Error::Media("transcoding URL is empty".into()));
        }
        let url = self.resolve_next_href(&transcoding.url)?;
        let response: TranscodingUrl = self.get_json(url, "transcoding").await?;
        let url = parse_http_url(&response.url)?;
        Ok(ResolvedStream { url })
    }

    pub async fn open_stream(&self, stream: &ResolvedStream) -> Result<ByteStream> {
        self.open_url(stream.url()).await
    }

    pub async fn open_url(&self, raw_url: &str) -> Result<ByteStream> {
        let (_, response) = self.media_response(raw_url).await?;
        let status = response.status();
        if !status.is_success() {
            let bytes = response.bytes().await.map_err(Error::transport)?;
            return Err(Error::Api(ApiError::from_response(status, &bytes)));
        }
        let stream = response
            .bytes_stream()
            .map(|chunk| chunk.map_err(Error::transport));
        Ok(Box::pin(stream))
    }

    pub async fn fetch_hls_playlist(&self, raw_url: &str) -> Result<HlsPlaylist> {
        let (final_url, response) = self.media_response(raw_url).await?;
        let status = response.status();
        if !status.is_success() {
            let bytes = response.bytes().await.map_err(Error::transport)?;
            return Err(Error::Api(ApiError::from_response(status, &bytes)));
        }
        if response
            .content_length()
            .is_some_and(|len| len > MAX_HLS_BYTES as u64)
        {
            return Err(Error::Media("HLS playlist is too large".into()));
        }
        let bytes = response.bytes().await.map_err(Error::transport)?;
        if bytes.len() > MAX_HLS_BYTES {
            return Err(Error::Media("HLS playlist is too large".into()));
        }
        let text = String::from_utf8_lossy(&bytes);
        HlsPlaylist::parse(&text, &final_url)
    }

    pub async fn fetch_hls_playlist_for(&self, stream: &ResolvedStream) -> Result<HlsPlaylist> {
        self.fetch_hls_playlist(stream.url()).await
    }

    async fn media_response(&self, raw_url: &str) -> Result<(Url, reqwest::Response)> {
        let mut url = parse_http_url(raw_url)?;
        for _ in 0..=MAX_MEDIA_REDIRECTS {
            let response = self
                .http
                .get(url.clone())
                .header(ACCEPT, "*/*")
                .send()
                .await
                .map_err(Error::transport)?;
            let status = response.status();
            if status.is_redirection() {
                let location = response
                    .headers()
                    .get(LOCATION)
                    .and_then(|value| value.to_str().ok())
                    .ok_or_else(|| Error::Media("media redirect has no Location header".into()))?;
                let next = url
                    .join(location)
                    .map_err(|_| Error::Media("media redirect Location is invalid".into()))?;
                url = parse_http_url(next.as_str())?;
                continue;
            }
            if matches!(
                status,
                StatusCode::MOVED_PERMANENTLY
                    | StatusCode::FOUND
                    | StatusCode::SEE_OTHER
                    | StatusCode::TEMPORARY_REDIRECT
                    | StatusCode::PERMANENT_REDIRECT
            ) {
                return Err(Error::Media("media redirect is missing a target".into()));
            }
            return Ok((url, response));
        }
        Err(Error::Media("too many media redirects".into()))
    }
}

fn parse_http_url(raw: &str) -> Result<Url> {
    let url = Url::parse(raw).map_err(|_| Error::Media("invalid media URL".into()))?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(Error::Media(
            "media URL must use http(s) and contain no credentials".into(),
        ));
    }
    Ok(url)
}
