use serde::de::{self, Deserializer};
use serde::Deserialize;
use serde_json::Value;

use super::{Comment, Playlist, Track, User};

#[derive(Debug, Clone, PartialEq)]
pub enum Resolved {
    Track(Track),
    Playlist(Playlist),
    User(User),
    Comment(Comment),
    Unknown(Value),
}

impl<'de> Deserialize<'de> for Resolved {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = Value::deserialize(deserializer)?;
        let kind = value
            .get("kind")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_ascii_lowercase();
        match kind.as_str() {
            "track" => serde_json::from_value(value)
                .map(Self::Track)
                .map_err(de::Error::custom),
            "playlist" | "album" => serde_json::from_value(value)
                .map(Self::Playlist)
                .map_err(de::Error::custom),
            "user" => serde_json::from_value(value)
                .map(Self::User)
                .map_err(de::Error::custom),
            "comment" => serde_json::from_value(value)
                .map(Self::Comment)
                .map_err(de::Error::custom),
            _ => Ok(Self::Unknown(value)),
        }
    }
}
