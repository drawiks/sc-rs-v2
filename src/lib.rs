//! Async client for the API used by the SoundCloud web player.

#![forbid(unsafe_code)]

mod auth;
mod api;
mod client;
#[cfg(feature = "discover")]
mod discover;
pub mod error;
pub mod models;
pub mod pagination;
mod transport;

pub use api::{ChartParams, CreatePlaylist, PageParams, PlaylistTrack, UpdatePlaylist};
pub use client::{Client, ClientBuilder, RetryPolicy};
pub use error::{ApiError, Error, Result};
