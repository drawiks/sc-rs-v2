#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]

mod api;
mod auth;
mod client;
#[cfg(feature = "discover")]
mod discover;
pub mod error;
pub mod hls;
#[cfg(feature = "media")]
mod media;
pub mod models;
pub mod pagination;
mod transport;

pub use api::{
    ChartParams, CreatePlaylist, PageParams, PlaylistTrack, UpdatePlaylist, UpdateTrack,
};
pub use client::{Client, ClientBuilder, RetryPolicy};
pub use error::{ApiError, Error, Result};
#[cfg(feature = "media")]
pub use media::{ByteStream, ResolvedStream};
pub use models::{
    Badges, ChartEntry, ChartPage, Comment, CommentId, Conversation, DownloadInfo, Format,
    HistoryItem, LikeItem, Media, Message, Playlist, PlaylistId, PublisherMetadata, Reposted,
    Resolved, StreamItem, SystemPlaylist, Track, TrackId, Transcoding, User, UserEmail, UserId,
    Visual, Visuals, WebProfile,
};
pub use reqwest::Method;
