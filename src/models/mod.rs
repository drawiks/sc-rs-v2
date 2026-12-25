//! Response types used by the web API.

use serde::Deserialize;

mod activity;
mod comment;
mod ids;
mod message;
mod playlist;
mod resolved;
mod track;
mod user;

pub use activity::{HistoryItem, LikeItem, Reposted, StreamItem};
pub use comment::Comment;
pub use ids::{CommentId, PlaylistId, TrackId, UserId};
pub use message::{Conversation, Message};
pub use playlist::Playlist;
pub use resolved::Resolved;
pub use track::{
    Format, Media, PublisherMetadata, Track, Transcoding,
};
pub use user::{Badges, User, UserEmail, Visual, Visuals, WebProfile};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DownloadInfo {
    #[serde(rename = "redirectUri")]
    pub redirect_uri: Option<String>,
}
