use serde::Deserialize;
use serde_json::Value;

use super::UserId;

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct User {
    pub id: UserId,
    pub kind: Option<String>,
    pub urn: Option<String>,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub permalink: String,
    pub permalink_url: Option<String>,
    pub uri: Option<String>,
    pub avatar_url: Option<String>,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub full_name: Option<String>,
    pub city: Option<String>,
    pub country_code: Option<String>,
    pub description: Option<String>,
    pub followers_count: Option<u64>,
    pub followings_count: Option<u64>,
    pub track_count: Option<u64>,
    pub playlist_count: Option<u64>,
    pub likes_count: Option<u64>,
    pub playlist_likes_count: Option<u64>,
    pub reposts_count: Option<u64>,
    pub comments_count: Option<u64>,
    #[serde(default)]
    pub verified: bool,
    pub badges: Option<Badges>,
    pub creator_subscription: Option<Value>,
    #[serde(default)]
    pub creator_subscriptions: Vec<Value>,
    pub visuals: Option<Visuals>,
    pub station_urn: Option<String>,
    pub station_permalink: Option<String>,
    pub created_at: Option<String>,
    pub last_modified: Option<String>,
    #[serde(default)]
    pub web_profiles: Vec<WebProfile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Badges {
    pub pro: Option<bool>,
    pub pro_unlimited: Option<bool>,
    pub verified: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Visuals {
    pub urn: Option<String>,
    pub enabled: Option<bool>,
    #[serde(default)]
    pub visuals: Vec<Visual>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Visual {
    pub urn: Option<String>,
    pub entry_time: Option<u64>,
    pub visual_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct WebProfile {
    pub url: Option<String>,
    pub network: Option<String>,
    pub title: Option<String>,
    pub username: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct UserEmail {
    pub address: Option<String>,
    pub confirmed: Option<bool>,
    pub primary: Option<bool>,
    pub id: Option<Value>,
    #[serde(default)]
    pub kind: Option<String>,
}
