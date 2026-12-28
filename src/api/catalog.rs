use reqwest::{Method, Url};

use crate::client::Client;
use crate::error::{Error, Result};
use crate::models::{
    ChartPage, Comment, DownloadInfo, Playlist, PlaylistId, Resolved, Track, TrackId, User,
};
use crate::pagination::{Page, Paginator};
use crate::transport::RequestBody;

use super::PageParams;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChartParams {
    kind: String,
    genre: Option<String>,
    limit: Option<u32>,
    offset: Option<u32>,
}

impl Default for ChartParams {
    fn default() -> Self {
        Self {
            kind: "trending".into(),
            genre: Some("soundcloud:genres:all-music".into()),
            limit: None,
            offset: None,
        }
    }
}

impl ChartParams {
    pub fn new(kind: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            ..Self::default()
        }
    }

    pub fn genre(mut self, genre: impl Into<String>) -> Self {
        self.genre = Some(genre.into());
        self
    }

    pub fn limit(mut self, limit: u32) -> Self {
        self.limit = Some(limit);
        self
    }

    pub fn offset(mut self, offset: u32) -> Self {
        self.offset = Some(offset);
        self
    }
}

impl Client {
    pub(crate) fn paginate<T>(&self, mut url: Url) -> Paginator<'_, T>
    where
        T: serde::de::DeserializeOwned,
    {
        url.query_pairs_mut()
            .append_pair("linked_partitioning", "1");
        Paginator::new(self, url)
    }

    fn with_page_params(&self, path: &str, params: &PageParams) -> Result<Url> {
        let mut url = self.endpoint(path)?;
        params.apply(&mut url);
        Ok(url)
    }

    pub async fn resolve(&self, url: &str) -> Result<Resolved> {
        let mut endpoint = self.endpoint("/resolve")?;
        endpoint.query_pairs_mut().append_pair("url", url);
        self.get_json(endpoint, "resolve").await
    }

    pub async fn track(&self, id: impl Into<TrackId>) -> Result<Track> {
        let id = id.into();
        let url = self.endpoint(&format!("/tracks/{id}"))?;
        self.get_json(url, "track").await
    }

    pub async fn tracks<I, T>(&self, ids: I) -> Result<Vec<Track>>
    where
        I: IntoIterator<Item = T>,
        T: Into<TrackId>,
    {
        let ids: Vec<TrackId> = ids.into_iter().map(Into::into).collect();
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        if ids.len() > 50 {
            return Err(Error::Config(
                "at most 50 track ids can be requested at once".into(),
            ));
        }
        let mut url = self.endpoint("/tracks")?;
        let ids = ids
            .iter()
            .map(|id| id.0.to_string())
            .collect::<Vec<_>>()
            .join(",");
        url.query_pairs_mut().append_pair("ids", &ids);
        self.get_json(url, "tracks").await
    }

    pub fn track_albums(
        &self,
        id: impl Into<TrackId>,
        params: &PageParams,
    ) -> Result<Paginator<'_, Playlist>> {
        let id = id.into();
        let url = self.with_page_params(&format!("/tracks/{id}/albums"), params)?;
        Ok(self.paginate(url))
    }

    pub fn track_playlists(
        &self,
        id: impl Into<TrackId>,
        params: &PageParams,
    ) -> Result<Paginator<'_, Playlist>> {
        let id = id.into();
        let url =
            self.with_page_params(&format!("/tracks/{id}/playlists_without_albums"), params)?;
        Ok(self.paginate(url))
    }

    pub fn track_comments(
        &self,
        id: impl Into<TrackId>,
        params: &PageParams,
    ) -> Result<Paginator<'_, Comment>> {
        let id = id.into();
        let mut url = self.with_page_params(&format!("/tracks/{id}/comments"), params)?;
        url.query_pairs_mut().append_pair("threaded", "0");
        Ok(self.paginate(url))
    }

    pub fn track_likers(
        &self,
        id: impl Into<TrackId>,
        params: &PageParams,
    ) -> Result<Paginator<'_, User>> {
        let id = id.into();
        let url = self.with_page_params(&format!("/tracks/{id}/likers"), params)?;
        Ok(self.paginate(url))
    }

    pub fn track_reposters(
        &self,
        id: impl Into<TrackId>,
        params: &PageParams,
    ) -> Result<Paginator<'_, User>> {
        let id = id.into();
        let url = self.with_page_params(&format!("/tracks/{id}/reposters"), params)?;
        Ok(self.paginate(url))
    }

    pub fn related_tracks(
        &self,
        id: impl Into<TrackId>,
        params: &PageParams,
    ) -> Result<Paginator<'_, Track>> {
        let id = id.into();
        let url = self.with_page_params(&format!("/tracks/{id}/related"), params)?;
        Ok(self.paginate(url))
    }

    pub async fn track_download_info(&self, id: impl Into<TrackId>) -> Result<DownloadInfo> {
        self.require_oauth().await?;
        let id = id.into();
        let url = self.endpoint(&format!("/tracks/{id}/download"))?;
        self.get_json(url, "track download").await
    }

    pub async fn playlist(&self, id: impl Into<PlaylistId>) -> Result<Playlist> {
        let id = id.into();
        let url = self.endpoint(&format!("/playlists/{id}"))?;
        self.get_json(url, "playlist").await
    }

    pub fn playlist_likers(
        &self,
        id: impl Into<PlaylistId>,
        params: &PageParams,
    ) -> Result<Paginator<'_, User>> {
        let id = id.into();
        let url = self.with_page_params(&format!("/playlists/{id}/likers"), params)?;
        Ok(self.paginate(url))
    }

    pub fn playlist_reposters(
        &self,
        id: impl Into<PlaylistId>,
        params: &PageParams,
    ) -> Result<Paginator<'_, User>> {
        let id = id.into();
        let url = self.with_page_params(&format!("/playlists/{id}/reposters"), params)?;
        Ok(self.paginate(url))
    }

    pub async fn create_playlist(&self, request: &CreatePlaylist) -> Result<Playlist> {
        self.require_oauth().await?;
        let url = self.endpoint("/playlists")?;
        let body = serde_json::json!({"playlist": request});
        self.send_json(
            Method::POST,
            url,
            Some(RequestBody::Json(body)),
            "create playlist",
        )
        .await
    }

    pub async fn update_playlist(
        &self,
        id: impl Into<PlaylistId>,
        request: &UpdatePlaylist,
    ) -> Result<Playlist> {
        self.require_oauth().await?;
        let id = id.into();
        let url = self.endpoint(&format!("/playlists/{id}"))?;
        let body = serde_json::json!({"playlist": request});
        self.send_json(
            Method::PUT,
            url,
            Some(RequestBody::Json(body)),
            "update playlist",
        )
        .await
    }

    pub async fn delete_playlist(&self, id: impl Into<PlaylistId>) -> Result<()> {
        self.require_oauth().await?;
        let id = id.into();
        let url = self.endpoint(&format!("/playlists/{id}"))?;
        self.send_empty(Method::DELETE, url, None).await
    }

    pub fn search_all(&self, query: &str, params: &PageParams) -> Result<Paginator<'_, Resolved>> {
        self.search("/search", query, params)
    }

    pub fn search_tracks(&self, query: &str, params: &PageParams) -> Result<Paginator<'_, Track>> {
        self.search("/search/tracks", query, params)
    }

    pub fn search_users(&self, query: &str, params: &PageParams) -> Result<Paginator<'_, User>> {
        self.search("/search/users", query, params)
    }

    pub fn search_albums(
        &self,
        query: &str,
        params: &PageParams,
    ) -> Result<Paginator<'_, Playlist>> {
        self.search("/search/albums", query, params)
    }

    pub fn search_playlists(
        &self,
        query: &str,
        params: &PageParams,
    ) -> Result<Paginator<'_, Playlist>> {
        self.search("/search/playlists", query, params)
    }

    pub fn recent_tag_tracks(
        &self,
        tag: &str,
        params: &PageParams,
    ) -> Result<Paginator<'_, Track>> {
        if tag.trim().is_empty() {
            return Err(Error::Config("tag must not be empty".into()));
        }
        let encoded: String = url::form_urlencoded::byte_serialize(tag.as_bytes()).collect();
        let encoded = encoded.replace('+', "%20");
        let url = self.with_page_params(&format!("/recent-tracks/{encoded}"), params)?;
        Ok(self.paginate(url))
    }

    pub async fn charts(&self, params: &ChartParams) -> Result<ChartPage> {
        let mut url = self.endpoint("/charts")?;
        {
            let mut query = url.query_pairs_mut();
            query.append_pair("kind", &params.kind);
            if let Some(genre) = &params.genre {
                query.append_pair("genre", genre);
            }
            if let Some(limit) = params.limit {
                query.append_pair("limit", &limit.to_string());
            }
            if let Some(offset) = params.offset {
                query.append_pair("offset", &offset.to_string());
            }
        }
        self.get_json(url, "charts").await
    }

    fn search<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        query: &str,
        params: &PageParams,
    ) -> Result<Paginator<'_, T>> {
        if query.trim().is_empty() {
            return Err(Error::Config("search query must not be empty".into()));
        }
        let mut url = self.with_page_params(path, params)?;
        url.query_pairs_mut().append_pair("q", query);
        Ok(self.paginate(url))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct CreatePlaylist {
    pub title: String,
    pub sharing: String,
    pub tracks: Vec<PlaylistTrack>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub genre: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag_list: Option<String>,
}

impl CreatePlaylist {
    pub fn new(
        title: impl Into<String>,
        sharing: impl Into<String>,
        tracks: Vec<PlaylistTrack>,
    ) -> Self {
        Self {
            title: title.into(),
            sharing: sharing.into(),
            tracks,
            description: None,
            genre: None,
            tag_list: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize)]
pub struct UpdatePlaylist {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sharing: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub genre: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag_list: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tracks: Option<Vec<PlaylistTrack>>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct PlaylistTrack {
    pub id: TrackId,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub set_id: Option<String>,
}

impl From<TrackId> for PlaylistTrack {
    fn from(id: TrackId) -> Self {
        Self { id, set_id: None }
    }
}
