use reqwest::Method;

use crate::client::Client;
use crate::error::Result;
use crate::models::{Comment, CommentId, PlaylistId, TrackId, UserId};
use crate::transport::RequestBody;

impl Client {
    pub async fn create_comment(
        &self,
        track_id: impl Into<TrackId>,
        body: &str,
        timestamp: Option<u64>,
    ) -> Result<Comment> {
        self.require_oauth().await?;
        let track_id = track_id.into();
        let url = self.endpoint(&format!("/tracks/{track_id}/comments"))?;
        let mut payload = serde_json::json!({"body": body});
        if let Some(timestamp) = timestamp {
            payload["timestamp"] = timestamp.into();
        }
        self.send_json(
            Method::POST,
            url,
            Some(RequestBody::Json(payload)),
            "create comment",
        )
        .await
    }

    pub async fn delete_comment(&self, id: impl Into<CommentId>) -> Result<()> {
        self.require_oauth().await?;
        let id = id.into();
        let url = self.endpoint(&format!("/comments/{id}"))?;
        self.send_empty(Method::DELETE, url, None).await
    }

    pub async fn like_track(
        &self,
        user_id: impl Into<UserId>,
        track_id: impl Into<TrackId>,
    ) -> Result<()> {
        self.track_preference(Method::PUT, user_id.into(), track_id.into())
            .await
    }

    pub async fn unlike_track(
        &self,
        user_id: impl Into<UserId>,
        track_id: impl Into<TrackId>,
    ) -> Result<()> {
        self.track_preference(Method::DELETE, user_id.into(), track_id.into())
            .await
    }

    async fn track_preference(
        &self,
        method: Method,
        user_id: UserId,
        track_id: TrackId,
    ) -> Result<()> {
        self.require_oauth().await?;
        let url = self.endpoint(&format!("/users/{user_id}/track_likes/{track_id}"))?;
        self.send_empty(method, url, None).await
    }

    pub async fn like_playlist(
        &self,
        user_id: impl Into<UserId>,
        playlist_id: impl Into<PlaylistId>,
    ) -> Result<()> {
        self.playlist_preference(Method::PUT, user_id.into(), playlist_id.into())
            .await
    }

    pub async fn unlike_playlist(
        &self,
        user_id: impl Into<UserId>,
        playlist_id: impl Into<PlaylistId>,
    ) -> Result<()> {
        self.playlist_preference(Method::DELETE, user_id.into(), playlist_id.into())
            .await
    }

    async fn playlist_preference(
        &self,
        method: Method,
        user_id: UserId,
        playlist_id: PlaylistId,
    ) -> Result<()> {
        self.require_oauth().await?;
        let url = self.endpoint(&format!(
            "/users/{user_id}/playlist_likes/{playlist_id}"
        ))?;
        self.send_empty(method, url, None).await
    }

    pub async fn repost_track(&self, id: impl Into<TrackId>) -> Result<()> {
        self.repost(Method::PUT, "track", id.into().0).await
    }

    pub async fn unrepost_track(&self, id: impl Into<TrackId>) -> Result<()> {
        self.repost(Method::DELETE, "track", id.into().0).await
    }

    pub async fn repost_playlist(&self, id: impl Into<PlaylistId>) -> Result<()> {
        self.repost(Method::PUT, "playlist", id.into().0).await
    }

    pub async fn unrepost_playlist(&self, id: impl Into<PlaylistId>) -> Result<()> {
        self.repost(Method::DELETE, "playlist", id.into().0).await
    }

    async fn repost(&self, method: Method, kind: &str, id: u64) -> Result<()> {
        self.require_oauth().await?;
        let url = self.endpoint(&format!("/me/{kind}_reposts/{id}"))?;
        self.send_empty(method, url, None).await
    }

    pub async fn record_play(&self, track_urn: &str) -> Result<()> {
        self.require_oauth().await?;
        let url = self.endpoint("/me/play-history")?;
        let body = serde_json::json!({"track_urn": track_urn});
        self.send_empty(Method::POST, url, Some(RequestBody::Json(body)))
            .await
    }

    pub async fn clear_history(&self) -> Result<()> {
        self.require_oauth().await?;
        let url = self.endpoint("/me/play-history")?;
        self.send_empty(Method::DELETE, url, None).await
    }
}
