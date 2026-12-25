use serde::Deserialize;

use super::{CommentId, Track, TrackId, User, UserId};

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Comment {
    pub id: CommentId,
    pub kind: Option<String>,
    #[serde(default)]
    pub body: String,
    pub timestamp: Option<u64>,
    pub created_at: Option<String>,
    pub track_id: Option<TrackId>,
    pub user_id: Option<UserId>,
    pub user: Option<User>,
    pub track: Option<Track>,
    pub permalink_url: Option<String>,
    pub urn: Option<String>,
}
