use reqwest::Url;

use crate::client::Client;
use crate::error::Result;
use crate::models::{
    Comment, Conversation, HistoryItem, LikeItem, Message, Playlist, StreamItem, Track, User,
    UserEmail, UserId, WebProfile,
};
use crate::pagination::Paginator;

use super::PageParams;

impl Client {
    fn user_page<T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        params: &PageParams,
    ) -> Result<Paginator<'_, T>> {
        let mut url: Url = self.endpoint(path)?;
        params.apply(&mut url);
        Ok(self.paginate(url))
    }

    pub async fn user(&self, id: impl Into<UserId>) -> Result<User> {
        let id = id.into();
        let url = self.endpoint(&format!("/users/{id}"))?;
        self.get_json(url, "user").await
    }

    pub fn user_tracks(
        &self,
        id: impl Into<UserId>,
        params: &PageParams,
    ) -> Result<Paginator<'_, Track>> {
        let id = id.into();
        self.user_page(&format!("/users/{id}/tracks"), params)
    }

    pub fn user_top_tracks(
        &self,
        id: impl Into<UserId>,
        params: &PageParams,
    ) -> Result<Paginator<'_, Track>> {
        let id = id.into();
        self.user_page(&format!("/users/{id}/toptracks"), params)
    }

    pub fn user_albums(
        &self,
        id: impl Into<UserId>,
        params: &PageParams,
    ) -> Result<Paginator<'_, Playlist>> {
        let id = id.into();
        self.user_page(&format!("/users/{id}/albums"), params)
    }

    pub fn user_playlists(
        &self,
        id: impl Into<UserId>,
        params: &PageParams,
    ) -> Result<Paginator<'_, Playlist>> {
        let id = id.into();
        self.user_page(&format!("/users/{id}/playlists_without_albums"), params)
    }

    pub fn user_followers(
        &self,
        id: impl Into<UserId>,
        params: &PageParams,
    ) -> Result<Paginator<'_, User>> {
        let id = id.into();
        self.user_page(&format!("/users/{id}/followers"), params)
    }

    pub fn user_followings(
        &self,
        id: impl Into<UserId>,
        params: &PageParams,
    ) -> Result<Paginator<'_, User>> {
        let id = id.into();
        self.user_page(&format!("/users/{id}/followings"), params)
    }

    pub fn user_likes(
        &self,
        id: impl Into<UserId>,
        params: &PageParams,
    ) -> Result<Paginator<'_, LikeItem>> {
        let id = id.into();
        self.user_page(&format!("/users/{id}/likes"), params)
    }

    pub fn user_track_likes(
        &self,
        id: impl Into<UserId>,
        params: &PageParams,
    ) -> Result<Paginator<'_, LikeItem>> {
        let id = id.into();
        self.user_page(&format!("/users/{id}/track_likes"), params)
    }

    pub fn user_comments(
        &self,
        id: impl Into<UserId>,
        params: &PageParams,
    ) -> Result<Paginator<'_, Comment>> {
        let id = id.into();
        self.user_page(&format!("/users/{id}/comments"), params)
    }

    pub fn user_related_artists(
        &self,
        id: impl Into<UserId>,
        params: &PageParams,
    ) -> Result<Paginator<'_, User>> {
        let id = id.into();
        self.user_page(&format!("/users/{id}/relatedartists"), params)
    }

    pub fn user_featured_profiles(
        &self,
        id: impl Into<UserId>,
        params: &PageParams,
    ) -> Result<Paginator<'_, User>> {
        let id = id.into();
        self.user_page(&format!("/users/{id}/featured-profiles"), params)
    }

    pub fn user_stream(
        &self,
        id: impl Into<UserId>,
        params: &PageParams,
    ) -> Result<Paginator<'_, StreamItem>> {
        let id = id.into();
        self.user_page(&format!("/stream/users/{id}"), params)
    }

    pub fn user_reposts(
        &self,
        id: impl Into<UserId>,
        params: &PageParams,
    ) -> Result<Paginator<'_, StreamItem>> {
        let id = id.into();
        self.user_page(&format!("/stream/users/{id}/reposts"), params)
    }

    pub async fn user_web_profiles(&self, id: impl Into<UserId>) -> Result<Vec<WebProfile>> {
        let id = id.into();
        let url = self.endpoint(&format!("/users/soundcloud:users:{id}/web-profiles"))?;
        self.get_json(url, "user web profiles").await
    }

    pub async fn user_emails(
        &self,
        id: impl Into<UserId>,
        params: &PageParams,
    ) -> Result<Paginator<'_, UserEmail>> {
        self.require_oauth().await?;
        let id = id.into();
        self.user_page(&format!("/users/{id}/emails"), params)
    }

    pub async fn user_conversations(
        &self,
        id: impl Into<UserId>,
        params: &PageParams,
    ) -> Result<Paginator<'_, Conversation>> {
        self.require_oauth().await?;
        let id = id.into();
        self.user_page(&format!("/users/{id}/conversations"), params)
    }

    pub async fn user_unread_conversations(
        &self,
        id: impl Into<UserId>,
        params: &PageParams,
    ) -> Result<Paginator<'_, Conversation>> {
        self.require_oauth().await?;
        let id = id.into();
        self.user_page(&format!("/users/{id}/conversations/unread"), params)
    }

    pub async fn user_conversation_messages(
        &self,
        id: impl Into<UserId>,
        conversation_id: &str,
        params: &PageParams,
    ) -> Result<Paginator<'_, Message>> {
        self.require_oauth().await?;
        let id = id.into();
        let conversation_id = encode_segment(conversation_id);
        self.user_page(
            &format!("/users/{id}/conversations/{conversation_id}/messages"),
            params,
        )
    }

    pub async fn me(&self) -> Result<User> {
        self.require_oauth().await?;
        let url = self.endpoint("/me")?;
        self.get_json(url, "me").await
    }

    pub async fn my_history(&self, params: &PageParams) -> Result<Paginator<'_, HistoryItem>> {
        self.require_oauth().await?;
        self.user_page("/me/play-history/tracks", params)
    }

    pub async fn my_stream(&self, params: &PageParams) -> Result<Paginator<'_, StreamItem>> {
        self.require_oauth().await?;
        self.user_page("/stream", params)
    }
}

pub(crate) fn encode_segment(segment: &str) -> String {
    url::form_urlencoded::byte_serialize(segment.as_bytes())
        .collect::<String>()
        .replace('+', "%20")
}
