//! Async client for the API used by the SoundCloud web player.

#![forbid(unsafe_code)]

mod auth;
mod client;
#[cfg(feature = "discover")]
mod discover;
pub mod error;
pub mod pagination;
mod transport;

pub use client::{Client, ClientBuilder, RetryPolicy};
pub use error::{ApiError, Error, Result};
