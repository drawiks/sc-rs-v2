use std::fmt;

use serde::de::{self, Deserializer, SeqAccess, Visitor};
use serde::Deserialize;
use serde_json::Value;

use super::{TrackId, User, UserId};

pub(super) fn deserialize_tags<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
where
    D: Deserializer<'de>,
{
    struct TagsVisitor;

    impl<'de> Visitor<'de> for TagsVisitor {
        type Value = Vec<String>;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a tag string, a list of tags, or null")
        }

        fn visit_none<E>(self) -> Result<Self::Value, E> {
            Ok(Vec::new())
        }

        fn visit_unit<E>(self) -> Result<Self::Value, E> {
            Ok(Vec::new())
        }

        fn visit_some<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
        where
            D: Deserializer<'de>,
        {
            deserializer.deserialize_any(self)
        }

        fn visit_str<E>(self, value: &str) -> Result<Self::Value, E> {
            Ok(value.split_whitespace().map(str::to_owned).collect())
        }

        fn visit_seq<A>(self, mut sequence: A) -> Result<Self::Value, A::Error>
        where
            A: SeqAccess<'de>,
        {
            let mut tags = Vec::new();
            while let Some(tag) = sequence.next_element::<String>()? {
                tags.push(tag);
            }
            Ok(tags)
        }
    }

    deserializer.deserialize_any(TagsVisitor)
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Track {
    pub id: TrackId,
    pub kind: Option<String>,
    #[serde(default)]
    pub title: String,
    pub description: Option<String>,
    pub caption: Option<String>,
    pub genre: Option<String>,
    #[serde(default, deserialize_with = "deserialize_tags")]
    pub tag_list: Vec<String>,
    #[serde(default)]
    pub duration: u64,
    pub full_duration: Option<u64>,
    pub created_at: Option<String>,
    pub display_date: Option<String>,
    pub last_modified: Option<String>,
    pub release_date: Option<String>,
    pub state: Option<String>,
    pub license: Option<String>,
    pub permalink: Option<String>,
    pub permalink_url: Option<String>,
    pub uri: Option<String>,
    pub urn: Option<String>,
    pub artwork_url: Option<String>,
    pub waveform_url: Option<String>,
    pub stream_url: Option<String>,
    pub user_id: Option<UserId>,
    pub user: Option<User>,
    pub media: Option<Media>,
    pub publisher_metadata: Option<PublisherMetadata>,
    pub label_name: Option<String>,
    pub purchase_title: Option<String>,
    pub purchase_url: Option<String>,
    pub streamable: Option<bool>,
    pub downloadable: Option<bool>,
    pub has_downloads_left: Option<bool>,
    pub public: Option<bool>,
    pub commentable: Option<bool>,
    pub embeddable_by: Option<String>,
    pub sharing: Option<String>,
    pub access: Option<String>,
    pub monetization_model: Option<String>,
    pub policy: Option<String>,
    pub playback_count: Option<u64>,
    pub download_count: Option<u64>,
    pub likes_count: Option<u64>,
    pub favoritings_count: Option<u64>,
    pub comment_count: Option<u64>,
    pub reposts_count: Option<u64>,
    pub station_urn: Option<String>,
    pub station_permalink: Option<String>,
    pub visuals: Option<Value>,
}

impl Track {
    pub fn transcodings(&self) -> &[Transcoding] {
        self.media
            .as_ref()
            .map(|media| media.transcodings.as_slice())
            .unwrap_or_default()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
pub struct Media {
    #[serde(default)]
    pub transcodings: Vec<Transcoding>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
pub struct Transcoding {
    #[serde(default)]
    pub url: String,
    pub preset: Option<String>,
    pub duration: Option<u64>,
    pub snipped: Option<bool>,
    pub format: Option<Format>,
    pub quality: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
pub struct Format {
    pub protocol: Option<String>,
    pub mime_type: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
pub struct PublisherMetadata {
    pub id: Option<Value>,
    pub urn: Option<String>,
    pub contains_music: Option<bool>,
    pub artist: Option<String>,
    pub isrc: Option<String>,
    pub p_line: Option<String>,
    pub p_line_for_display: Option<String>,
    pub writer_composer: Option<String>,
    pub album_title: Option<String>,
    pub release_title: Option<String>,
    pub explicit: Option<bool>,
}
