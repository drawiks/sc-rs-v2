use serde::Deserialize;
use serde_json::Value;

use super::{Track, User};

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct SystemPlaylist {
    pub id: String,
    pub urn: Option<String>,
    pub kind: Option<String>,
    #[serde(default)]
    pub title: String,
    pub description: Option<String>,
    pub short_title: Option<String>,
    pub short_description: Option<String>,
    pub tracking_feature_name: Option<String>,
    pub playlist_type: Option<String>,
    pub permalink: Option<String>,
    pub permalink_url: Option<String>,
    pub last_updated: Option<String>,
    pub artwork_url: Option<String>,
    pub calculated_artwork_url: Option<String>,
    pub likes_count: Option<u64>,
    pub seed: Option<Value>,
    #[serde(default)]
    pub tracks: Vec<Track>,
    pub is_public: Option<bool>,
    pub made_for: Option<Value>,
    pub user: Option<User>,
}
