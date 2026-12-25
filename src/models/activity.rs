use serde::Deserialize;

use super::{Playlist, Track, TrackId, User};

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Reposted {
    pub target_urn: Option<String>,
    pub user_urn: Option<String>,
    pub caption: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct StreamItem {
    #[serde(rename = "type")]
    pub activity_type: Option<String>,
    pub uuid: Option<String>,
    pub created_at: Option<String>,
    pub caption: Option<String>,
    pub user: Option<User>,
    pub track: Option<Track>,
    pub playlist: Option<Playlist>,
    pub reposted: Option<Reposted>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct HistoryItem {
    pub played_at: Option<u64>,
    pub track_id: Option<TrackId>,
    pub track: Option<Track>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct LikeItem {
    pub kind: Option<String>,
    pub created_at: Option<String>,
    pub track: Option<Track>,
    pub playlist: Option<Playlist>,
}
