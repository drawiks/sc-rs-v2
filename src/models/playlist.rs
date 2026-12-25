use serde::Deserialize;

use super::track::deserialize_tags;
use super::{PlaylistId, Track, User, UserId};

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Playlist {
    pub id: PlaylistId,
    pub kind: Option<String>,
    #[serde(default)]
    pub title: String,
    pub description: Option<String>,
    pub genre: Option<String>,
    #[serde(default, deserialize_with = "deserialize_tags")]
    pub tag_list: Vec<String>,
    #[serde(default)]
    pub duration: u64,
    pub track_count: Option<u64>,
    #[serde(default)]
    pub tracks: Vec<Track>,
    #[serde(default)]
    pub is_album: bool,
    pub playlist_type: Option<String>,
    pub set_type: Option<String>,
    pub public: Option<bool>,
    pub sharing: Option<String>,
    pub managed_by_feeds: Option<bool>,
    pub permalink: Option<String>,
    pub permalink_url: Option<String>,
    pub uri: Option<String>,
    pub urn: Option<String>,
    pub artwork_url: Option<String>,
    pub created_at: Option<String>,
    pub display_date: Option<String>,
    pub last_modified: Option<String>,
    pub published_at: Option<String>,
    pub release_date: Option<String>,
    pub label_name: Option<String>,
    pub user_id: Option<UserId>,
    pub user: Option<User>,
    pub likes_count: Option<u64>,
    pub playlist_likes_count: Option<u64>,
    pub reposts_count: Option<u64>,
    pub comments_count: Option<u64>,
}
