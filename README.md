# sc-rs-v2

[![CI](https://github.com/drawiks/sc-rs-v2/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/drawiks/sc-rs-v2/actions/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/rust-1.101%2B-orange.svg)](https://github.com/drawiks/sc-rs-v2/blob/main/rust-toolchain.toml)
[![License](https://img.shields.io/badge/license-MIT-blue.svg)](https://github.com/drawiks/sc-rs-v2/blob/main/LICENSE)

Async Rust client for SoundCloud's internal v2 API, the one used by the web
player at `api-v2.soundcloud.com`. It provides typed resources, cursor
pagination, authenticated actions, stream resolution and HLS parsing without
requiring an official developer application.

> SoundCloud does not document or support this API. It can change at any time.
> This project is unofficial and not affiliated with SoundCloud.

## Contents

- [Features](#features)
- [Installation](#installation)
- [Quick start](#quick-start)
- [Authentication](#authentication)
- [Usage](#usage)
  - [Pagination](#pagination)
  - [Tracks and users](#tracks-and-users)
  - [Playlists and actions](#playlists-and-actions)
  - [Account data](#account-data)
  - [Streaming audio](#streaming-audio)
  - [Raw requests](#raw-requests)
- [Official API and uploads](#official-api-and-uploads)
- [Errors and retries](#errors-and-retries)
- [Feature flags](#feature-flags)
- [Compatibility](#compatibility)
- [Project layout](#project-layout)
- [Development](#development)
- [License](#license)

## Features

| Area | What the crate does |
|---|---|
| Catalog | Tracks and batch lookup, users, playlists, albums, comments, likers, reposters, related tracks, search, URL resolution, tag tracks, charts |
| Account | Current profile, stream, play history, library, likes, reposts, followers, conversations, messages |
| Actions | Playlist CRUD and reordering, likes, reposts, comments, track metadata updates, history management |
| Media | Transcoding resolution, signed CDN URLs, progressive streams, HLS master and media playlists |
| Auth | Explicit `client_id`, automatic `client_id` discovery and refresh, OAuth token rotation |
| Official API | Optional OAuth 2.1 PKCE helpers and multipart audio uploads through `api.soundcloud.com` |
| Extensibility | Typed transport plus `raw_request` for API routes without a wrapper |

The client is built on [`reqwest`](https://crates.io/crates/reqwest) with
rustls, [`serde`](https://crates.io/crates/serde) and
[`thiserror`](https://crates.io/crates/thiserror). It does not create or own a
Tokio runtime.

## Installation

Until the first crates.io release, depend on the repository:

```toml
[dependencies]
sc-rs-v2 = { git = "https://github.com/drawiks/sc-rs-v2" }
```

Default features are `discover` and `media`. For a smaller build with only
explicit credentials, no network discovery and no stream fetching:

```toml
sc-rs-v2 = { git = "https://github.com/drawiks/sc-rs-v2", default-features = false }
```

To enable everything, including the optional official API helpers:

```toml
sc-rs-v2 = { git = "https://github.com/drawiks/sc-rs-v2", features = ["full"] }
```

The minimum supported Rust version is **1.101**. Streaming examples also use
`futures-util`:

```toml
futures-util = "0.3"
```

## Quick start

Search tracks and print every page:

```no_run
use sc_rs_v2::{Client, PageParams};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::builder()
        .client_id(std::env::var("SOUNDCLOUD_CLIENT_ID")?)
        .build()?;

    let mut results = client.search_tracks("ambient", &PageParams::new().limit(10))?;
    while let Some(page) = results.next_page().await? {
        for track in page.collection {
            println!("{} — {}", track.id, track.title);
        }
    }
    Ok(())
}
```

`Page::collection` contains typed items for the requested resource.
`Paginator::next_page` returns `None` after the last page, so the usual loop
works for any collection endpoint.

## Authentication

The web API uses two independent credentials.

### Client ID

`client_id` identifies the web player and is sent as a query parameter on
every request. Pass your own:

```no_run
use sc_rs_v2::Client;

# fn build() -> Result<Client, sc_rs_v2::Error> {
Client::builder().client_id("your-client-id").build()
# }
```

With the `discover` feature (enabled by default), the client can read the
current key from SoundCloud's public web assets:

```no_run
use sc_rs_v2::Client;

# async fn run() -> Result<(), sc_rs_v2::Error> {
let client = Client::discover().await?;
# let _ = client;
# Ok(())
# }
```

The discovered key is kept in memory. If a request returns `401`, the client
re-resolves the key once and retries only when the value changed. Parallel
requests share one refresh. Use `ClientBuilder::discovery_page` to point
discovery at a different public page, for example in tests.

### User token

Account-specific requests also need an OAuth token from your own SoundCloud
browser session (`oauth_token` cookie). The token is accepted at build time or
set later:

```no_run
use sc_rs_v2::Client;

# async fn run() -> Result<(), sc_rs_v2::Error> {
let client = Client::builder()
    .client_id("your-client-id")
    .oauth_token("your-oauth-token")
    .build()?;

// Replace the token when your session source renews it.
client.set_oauth_token("a-new-token").await?;

// Remove it when the user signs out.
client.clear_oauth_token().await;
# Ok(())
# }
```

The token is sent as `Authorization: OAuth <token>`. Public methods work
without it. Methods that require an account check for a token locally and
return `Error::AuthRequired` without sending a request.

`Debug` implementations redact both credentials, and transport errors are
stored without request URLs. The crate does not persist tokens, implement
password login or solve CAPTCHAs. Keep tokens in your platform's secret
storage.

## Usage

### Pagination

Collection methods return a `Result<Paginator<'_, T>>`. Pages are fetched
lazily. `next_href` is treated as an opaque URL: stale credentials are
stripped, current credentials are added, and links pointing outside the
configured API origin are rejected.

```no_run
use sc_rs_v2::{Client, PageParams};

# async fn run() -> Result<(), sc_rs_v2::Error> {
let client = Client::builder().client_id("your-client-id").build()?;
let mut comments = client.track_comments(123456u64, &PageParams::new().limit(25))?;

while let Some(page) = comments.next_page().await? {
    println!("{} comments on this page", page.collection.len());
}
# Ok(())
# }
```

### Tracks and users

Fetch a track by numeric ID, inspect its artist and available transcodings,
then browse related tracks:

```no_run
use sc_rs_v2::{Client, PageParams};

# async fn run() -> Result<(), sc_rs_v2::Error> {
let client = Client::builder().client_id("your-client-id").build()?;
let track = client.track(123456u64).await?;

println!("{} ({} ms)", track.title, track.duration);
if let Some(artist) = &track.user {
    println!("by {}", artist.username);
}
println!("{} transcodings", track.transcodings().len());

let mut related = client.related_tracks(track.id, &PageParams::new().limit(10))?;
while let Some(page) = related.next_page().await? {
    for recommendation in page.collection {
        println!("{} — {}", recommendation.id, recommendation.title);
    }
}
# Ok(())
# }
```

Batch lookup accepts up to 50 IDs and returns a `Vec<Track>` rather than a
page:

```no_run
use sc_rs_v2::Client;

# async fn run() -> Result<(), sc_rs_v2::Error> {
let client = Client::builder().client_id("your-client-id").build()?;
let tracks = client.tracks([123456u64, 789012]).await?;
for track in tracks {
    println!("{} {}", track.id, track.title);
}
# Ok(())
# }
```

Users expose uploads, top tracks, albums, playlists, followers, followings,
likes, comments, related artists and stream:

```no_run
use sc_rs_v2::{Client, PageParams};

# async fn run() -> Result<(), sc_rs_v2::Error> {
let client = Client::builder().client_id("your-client-id").build()?;
let mut uploads = client.user_tracks(42u64, &PageParams::new().limit(5))?;
if let Some(page) = uploads.next_page().await? {
    for track in page.collection {
        println!("{} — {}", track.id, track.title);
    }
}
# Ok(())
# }
```

### Playlists and actions

Mutation methods require OAuth. The example below creates a private playlist
and appends a track:

```no_run
use sc_rs_v2::{Client, CreatePlaylist, PlaylistTrack, TrackId, UpdatePlaylist};

# async fn run() -> Result<(), sc_rs_v2::Error> {
let client = Client::builder()
    .client_id("your-client-id")
    .oauth_token("your-oauth-token")
    .build()?;

let playlist = CreatePlaylist::new(
    "Late night",
    "private",
    vec![PlaylistTrack::from(TrackId(123456)), TrackId(789012).into()],
);
let created = client.create_playlist(&playlist).await?;

let update = UpdatePlaylist {
    tracks: Some(vec![TrackId(789012).into(), TrackId(123456).into()]),
    ..UpdatePlaylist::default()
};
let _updated = client.update_playlist(created.id, &update).await?;
# Ok(())
# }
```

The same client exposes likes, reposts, comments, metadata updates and play
history:

```no_run
use sc_rs_v2::{Client, UpdateTrack};

# async fn run() -> Result<(), sc_rs_v2::Error> {
let client = Client::builder()
    .client_id("your-client-id")
    .oauth_token("your-oauth-token")
    .build()?;
let me = client.me().await?;
let track_id = 123456u64;

client.like_track(me.id, track_id).await?;
client.unlike_track(me.id, track_id).await?;
client.repost_track(track_id).await?;
client.unrepost_track(track_id).await?;

let comment = client
    .create_comment(track_id, "Great track", Some(12_000))
    .await?;
client.delete_comment(comment.id).await?;

let metadata = UpdateTrack {
    description: Some("Updated description".into()),
    ..UpdateTrack::default()
};
let _track = client.update_track(track_id, &metadata).await?;
# Ok(())
# }
```

Playlist operations also include liking and reposting for a given user ID, and
deleting a playlist. See the
[compatibility matrix](https://github.com/drawiks/sc-rs-v2/blob/main/docs/COMPATIBILITY.md)
for the complete method list and request payloads.

### Account data

Authenticated reads cover the current user, stream, history, library, own
collections, conversations and messages:

```no_run
use sc_rs_v2::{Client, PageParams};

# async fn run() -> Result<(), sc_rs_v2::Error> {
let client = Client::builder()
    .client_id("your-client-id")
    .oauth_token("your-oauth-token")
    .build()?;
let me = client.me().await?;
println!("signed in as {} ({})", me.username, me.id);

let mut history = client.my_history(&PageParams::new().limit(20)).await?;
while let Some(page) = history.next_page().await? {
    for entry in page.collection {
        if let Some(track) = entry.track {
            println!("{}", track.title);
        }
    }
}
# Ok(())
# }
```

`my_library` and `my_library_stations` return `Resolved` values for known
entities and preserve unrecognized collections as `Resolved::Unknown`.

### Streaming audio

Each track lists transcodings for the formats SoundCloud makes available.
Resolve one to obtain a signed CDN URL, then either pass that URL to your
player or consume the bytes through the crate:

```no_run
use futures_util::StreamExt;
use sc_rs_v2::Client;

# async fn run() -> Result<(), Box<dyn std::error::Error>> {
let client = Client::builder().client_id("your-client-id").build()?;
let track = client.track(123456u64).await?;
let transcoding = track
    .transcodings()
    .iter()
    .find(|item| {
        item.format
            .as_ref()
            .and_then(|format| format.protocol.as_deref())
            == Some("progressive")
    })
    .ok_or("no progressive stream")?;

let stream = client.resolve_transcoding(transcoding).await?;
let mut bytes = client.open_stream(&stream).await?;
while let Some(chunk) = bytes.next().await {
    println!("received {} bytes", chunk?.len());
}
# Ok(())
# }
```

For HLS transcodings, fetch and inspect a master or media playlist:

```no_run
use sc_rs_v2::Client;

# async fn run() -> Result<(), Box<dyn std::error::Error>> {
let client = Client::builder().client_id("your-client-id").build()?;
let track = client.track(123456u64).await?;
let transcoding = track
    .transcodings()
    .iter()
    .find(|item| {
        item.format
            .as_ref()
            .and_then(|format| format.protocol.as_deref())
            == Some("hls")
    })
    .ok_or("no HLS stream")?;

let stream = client.resolve_transcoding(transcoding).await?;
let playlist = client.fetch_hls_playlist_for(&stream).await?;

if playlist.is_master() {
    for variant in &playlist.variants {
        println!("{} bit/s: {}", variant.bandwidth.unwrap_or(0), variant.uri);
    }
} else {
    for segment in &playlist.segments {
        println!("{} s: {}", segment.duration, segment.uri);
    }
}
# Ok(())
# }
```

Media requests never send the OAuth token or `client_id` to a CDN. Redirects
are followed manually; `open_url` can fetch any HTTP(S) media URL, including
HLS segments and keys. The crate parses playlists but does not decrypt
AES-128 segments or mux audio. Signed URLs expire, so resolve the transcoding
again after a CDN `403` or `404`.

`ResolvedStream::url` returns the signed URL for use in another player.
`Debug` output hides it; avoid writing signed URLs to logs.

### Raw requests

For routes without a typed method, `raw_request` sends JSON through the same
transport with authentication, redirect checks, retries and error mapping:

```no_run
use sc_rs_v2::{Client, Method};

# async fn run() -> Result<(), sc_rs_v2::Error> {
let client = Client::builder()
    .client_id("your-client-id")
    .oauth_token("your-oauth-token")
    .build()?;

let response = client
    .raw_request(Method::GET, "/charts/selections", &[], None)
    .await?;
println!("{response}");

let body = serde_json::json!({"track_urn": "soundcloud:tracks:123456"});
client
    .raw_request(Method::POST, "/me/play-history", &[], Some(body))
    .await?;
# Ok(())
# }
```

The path must be relative to the API root. Absolute URLs, protocol-relative
paths, dot segments, backslashes, queries and fragments in the path are
rejected. Pass query parameters separately. An empty successful response is
returned as `Value::Null`. Request bodies are `serde_json::Value`; add
`serde_json` to your dependencies when building raw payloads.

## Official API and uploads

Audio uploads use SoundCloud's documented public API with OAuth 2.1 and a
registered application. This functionality ships separately behind the
`official` feature and uses its own types.

Create an authorization URL with PKCE, exchange the code, then refresh the
single-use refresh token:

```no_run
use sc_rs_v2::official::{OfficialOAuth, PkceFlow};

# async fn run() -> Result<(), Box<dyn std::error::Error>> {
let oauth = OfficialOAuth::new("official-client-id", "official-client-secret")?;
let flow = PkceFlow::generate();
let authorization_url = flow.authorization_url(
    "official-client-id",
    "http://localhost:8080/callback",
)?;
println!("Open in a browser: {authorization_url}");

// After the redirect, verify `state` and exchange the returned code.
let token = oauth
    .exchange_code(
        "code-from-redirect",
        "http://localhost:8080/callback",
        flow.verifier(),
    )
    .await?;
let refreshed = oauth
    .refresh(token.refresh_token().ok_or("missing refresh token")?)
    .await?;
println!("access token expires in {:?} seconds", refreshed.expires_in());
# Ok(())
# }
```

`OfficialOAuth` also provides `client_credentials` for app-only public
resources, using HTTP Basic authentication as required by SoundCloud. Token
sets redact both tokens in `Debug` output.

Upload an audio file held in memory:

```no_run
use sc_rs_v2::official::{OfficialClient, UploadTrack};

# async fn run() -> Result<(), sc_rs_v2::Error> {
let official = OfficialClient::new("official-access-token")?;
let audio = std::fs::read("demo.mp3").map_err(|error| {
    sc_rs_v2::Error::Media(error.to_string())
})?;
let upload = UploadTrack::new("Demo", "demo.mp3", audio)
    .artist("The Artist")
    .genre("Ambient")
    .description("Recorded at home")
    .tag_list("ambient demo")
    .sharing("private")
    .content_type("audio/mpeg");

let created = official.upload_track(&upload).await?;
println!("created track {}", created["id"]);
# Ok(())
# }
```

`UploadTrack` holds the audio bytes in memory, which is convenient for short
recordings and previews. The official client does not retry uploads or token
requests. For large files or production retry policies, use SoundCloud's
upload API directly with the same token.

The official helpers follow SoundCloud's documented OAuth 2.1 and upload
contract. Their tests use a local mock server. A live call needs registered
application credentials with the appropriate scopes and, for uploads, a user
authorization-code token.

## Errors and retries

All fallible methods return `sc_rs_v2::Result<T>`, an alias for
`Result<T, sc_rs_v2::Error>`.

| Variant | Meaning |
|---|---|
| `Error::Config` | Invalid client configuration, path, query, or local input |
| `Error::AuthRequired` | The operation needs an OAuth token that was not configured |
| `Error::Api(ApiError)` | SoundCloud returned a non-success HTTP status |
| `Error::Http(reqwest::Error)` | Transport failure with the request URL removed |
| `Error::Decode` | The response did not match the expected type |
| `Error::UntrustedUrl` | A redirect or next-page link left the API origin |
| `Error::Discovery` | The public page no longer exposes a usable `client_id` |
| `Error::InvalidHeader` | A credential cannot be represented as an HTTP header |
| `Error::Media` | Invalid or failed stream, redirect, or HLS operation |

`ApiError` exposes the original `StatusCode`, optional numeric `code`,
`message` and `details`, with helpers such as `is_unauthorized`,
`is_forbidden`, `is_not_found` and `is_rate_limited`. Error bodies that are
empty or HTML are still returned as API errors.

```no_run
use sc_rs_v2::{Client, Error};

# async fn run() -> Result<(), Error> {
let client = Client::builder().client_id("your-client-id").build()?;
match client.track(123456u64).await {
    Ok(track) => println!("{}", track.title),
    Err(Error::Api(error)) if error.is_not_found() => eprintln!("track not found"),
    Err(Error::AuthRequired) => eprintln!("this call needs an OAuth token"),
    Err(error) => eprintln!("request failed: {error}"),
}
# Ok(())
# }
```

Default retry behavior:

- Only `GET` requests are retried.
- `429`, `500`, `502`, `503` and `504` responses and transport failures are
  retried up to two times with exponential backoff.
- `Retry-After` values in seconds are honoured, capped by
  `RetryPolicy::max_delay`.
- Mutations, token exchanges and uploads are never retried.

The retry policy, request timeout, connect timeout and underlying HTTP client
builder are configurable:

```no_run
use std::time::Duration;
use sc_rs_v2::{Client, RetryPolicy};

# fn build() -> Result<Client, sc_rs_v2::Error> {
Client::builder()
    .client_id("your-client-id")
    .timeout(Duration::from_secs(15))
    .connect_timeout(Duration::from_secs(5))
    .retry(
        RetryPolicy::none()
            .max_retries(1)
            .base_delay(Duration::from_millis(100))
            .max_delay(Duration::from_secs(2)),
    )
    .build()
# }
```

Use `ClientBuilder::http_config` to adjust proxy, TLS roots or other
`reqwest::ClientBuilder` options while keeping the library's credential,
redirect and timeout handling.

Response models tolerate new fields and missing optional values. Unknown
`kind` values from search or resolve are preserved in
`Resolved::Unknown(Value)`. Missing or malformed required fields such as IDs
produce `Error::Decode`.

## Feature flags

| Feature | Default | Description |
|---|---|---|
| `discover` | yes | `Client::discover`, custom discovery URLs, automatic refresh of a rotated client ID |
| `media` | yes | Transcoding resolution, CDN streaming and HLS fetching |
| `official` | no | Official OAuth 2.1 helpers and multipart uploads |
| `full` | no | Enables `discover`, `media` and `official` |

The HLS parser is always available as `sc_rs_v2::hls::HlsPlaylist`. Without
`media`, track metadata still contains `Track::media` and
`Track::transcodings`; only stream network helpers are omitted.

## Compatibility

The internal API is private and evolves with SoundCloud's web client.
Response fields are typed, but new fields are ignored and unknown resource
kinds are preserved, which keeps ordinary responses usable across minor
server changes.

Read methods and the core transport are covered by deterministic tests.
Mutation routes, library collections and the official API helpers depend on
contracts that can vary with account permissions and server deployments. See the
[compatibility matrix](https://github.com/drawiks/sc-rs-v2/blob/main/docs/COMPATIBILITY.md)
for method-level details and known limitations.

Notable boundaries:

- Follow and unfollow are not implemented because the web client signs those
  requests with a private value.
- Audio uploads go through the official API, not the private v2 endpoints.
- HLS keys and segments are exposed, but decryption and muxing are left to the
  audio player.
- Private API OAuth tokens are supplied by the caller. The crate does not
  refresh them or handle password login.

## Project layout

```text
src/
  client.rs       builder, HTTP configuration, credential state
  transport.rs    request signing, URL checks, retries, raw requests
  auth.rs         redacted secrets and discovery settings
  discover.rs     client_id extraction from public web assets
  error.rs        Error and ApiError
  pagination.rs   Page<T> and Paginator<T>
  media.rs        transcoding resolution, CDN streams, HLS fetching
  hls.rs          HLS playlist parser
  official.rs     optional official OAuth and upload helpers
  api/            catalog, users/account, mutations, management
  models/         typed resources and IDs
tests/            WireMock transport and contract tests
docs/             method-level compatibility matrix
examples/         runnable examples
```

## Development

The CI workflow runs on Linux and Windows with Rust 1.101. Linux checks
formatting, Clippy with warnings denied, tests, documentation, and each
feature combination. Windows runs the full test suite.

Run the same checks locally:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --all-features --locked
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps --all-features --locked
```

Feature matrix:

```bash
cargo check --workspace --lib --no-default-features --locked
cargo check --workspace --lib --no-default-features --features discover --locked
cargo check --workspace --lib --no-default-features --features media --locked
cargo check --workspace --lib --no-default-features --features official --locked
```

The test suite is self-contained and uses WireMock. To try the example against
SoundCloud, set `SOUNDCLOUD_CLIENT_ID` and run:

```bash
cargo run --example browse
```

When adding or changing an endpoint, update its typed wrapper, models,
mock-server test and the compatibility matrix together.

## License

MIT. See [LICENSE](https://github.com/drawiks/sc-rs-v2/blob/main/LICENSE).
