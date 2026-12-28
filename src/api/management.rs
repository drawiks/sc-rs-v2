use reqwest::Method;

use crate::client::Client;
use crate::error::{Error, Result};
use crate::models::{Comment, CommentId, Resolved, SystemPlaylist, Track, TrackId};
use crate::pagination::Paginator;
use crate::transport::RequestBody;

use super::PageParams;

#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize)]
pub struct UpdateTrack {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub genre: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag_list: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sharing: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub commentable: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub downloadable: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub embeddable: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub permalink: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub purchase_title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub purchase_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub release_date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub isrc: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata_artist: Option<String>,
}

impl Client {
    pub async fn comment(&self, id: impl Into<CommentId>) -> Result<Comment> {
        let id = id.into();
        let url = self.endpoint(&format!("/comments/{id}"))?;
        self.get_json(url, "comment").await
    }

    pub async fn update_track(
        &self,
        id: impl Into<TrackId>,
        request: &UpdateTrack,
    ) -> Result<Track> {
        self.require_oauth().await?;
        let id = id.into();
        let url = self.endpoint(&format!("/tracks/{id}"))?;
        let body = serde_json::json!({"track": request});
        self.send_json(
            Method::PUT,
            url,
            Some(RequestBody::Json(body)),
            "update track",
        )
        .await
    }

    pub async fn system_playlist(&self, urn: &str) -> Result<SystemPlaylist> {
        validate_urn(urn)?;
        let url = self.endpoint(&format!("/system-playlists/{urn}"))?;
        self.get_json(url, "system playlist").await
    }

    pub async fn my_library(&self, params: &PageParams) -> Result<Paginator<'_, Resolved>> {
        self.require_oauth().await?;
        let mut url = self.endpoint("/me/library/all")?;
        params.apply(&mut url);
        Ok(self.paginate(url))
    }

    pub async fn my_library_stations(
        &self,
        params: &PageParams,
    ) -> Result<Paginator<'_, Resolved>> {
        self.require_oauth().await?;
        let mut url = self.endpoint("/me/library/stations")?;
        params.apply(&mut url);
        Ok(self.paginate(url))
    }
}

fn validate_urn(urn: &str) -> Result<()> {
    if urn.is_empty()
        || !urn
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b':' | b'-' | b'_'))
    {
        return Err(Error::Config("invalid SoundCloud URN".into()));
    }
    Ok(())
}
