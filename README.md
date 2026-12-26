# sc-rs-v2

Async Rust client for the private HTTP API behind the SoundCloud web player
(`api-v2.soundcloud.com`), with typed models, pagination, mutations, stream
resolution and HLS manifest parsing.

This is not an official SoundCloud SDK. The API is undocumented and may change
without notice. See [Compatibility](https://github.com/drawiks/sc-rs-v2/blob/main/docs/COMPATIBILITY.md)
for the exact scope and known gaps.

## Install

The crate is not published on crates.io yet. Add it from Git:

```toml
[dependencies]
sc-rs-v2 = { git = "https://github.com/drawiks/sc-rs-v2" }
```

The MSRV is Rust 1.101. The default features are `discover` and `media`.
For every feature, including optional OAuth helpers and uploads through the
official public API, use `features = ["full"]`. To use only your own
credentials and skip network media and official API helpers:

```toml
sc-rs-v2 = { git = "https://github.com/drawiks/sc-rs-v2", default-features = false }
```

## Quick start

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

## Authentication

The API uses two credentials:

- `client_id` identifies the web player and is required on every request.
  Supply your own with `ClientBuilder::client_id`, or enable discovery.
- An OAuth token identifies your account and is required for `/me`, own
  collections, mutations and restricted tracks. It is the `oauth_token` value
  from your own browser session. Tokens are attached as
  `Authorization: OAuth <token>` and are never persisted by the crate.

With the `discover` feature you can skip storing a `client_id`:

```no_run
use sc_rs_v2::Client;

# async fn run() -> Result<(), sc_rs_v2::Error> {
let client = Client::discover().await?;
# Ok(())
# }
```

`Client::discover` reads the public SoundCloud page and its JS assets, keeps the
key in memory and refreshes it once when a request returns `401`. Concurrent
refreshes are collapsed into one discovery request. If the refreshed key is
unchanged, the original `401` is returned. A custom page can be supplied with
`ClientBuilder::discovery_page`.

Public requests do not need an OAuth token. Account requests fail locally with
`Error::AuthRequired` before touching the network when no token is configured.
The token can be rotated in a running client:

```no_run
# async fn run(client: sc_rs_v2::Client) -> Result<(), sc_rs_v2::Error> {
client.set_oauth_token(std::env::var("SOUNDCLOUD_OAUTH_TOKEN").unwrap()).await?;
// ... later, after the external session refreshes the cookie ...
client.set_oauth_token("a-new-token").await?;
client.clear_oauth_token().await;
# Ok(())
# }
```

The crate does not implement password login, CAPTCHA handling or token
persistence. Store tokens in your platform's secret storage.

## Official API and uploads

The private web API has no reliable upload flow implemented here. For uploading
audio, enable the optional `official` feature and use the documented public API
(`api.soundcloud.com`) with a registered application. These types are separate
from `Client` because they use different hosts and OAuth 2.1 credentials.

```no_run
use sc_rs_v2::official::{OfficialClient, UploadTrack};

# async fn run() -> Result<(), sc_rs_v2::Error> {
// Token obtained through the official authorization-code + PKCE flow.
let official = OfficialClient::new("official-access-token")?;
let upload = UploadTrack::new("Demo", "demo.mp3", std::fs::read("demo.mp3").unwrap())
    .artist("The Artist")
    .genre("Ambient")
    .content_type("audio/mpeg");
let created = official.upload_track(&upload).await?;
# let _ = created;
# Ok(())
# }
```

`OfficialOAuth` builds authorization URLs, exchanges codes, refreshes tokens
and obtains client-credentials tokens. `UploadTrack` currently holds the audio
in memory; for multi-gigabyte files read it in your application and reuse the
official API directly. Uploads and token exchanges are never retried
automatically.

## What is covered

- **Catalog:** tracks and batch lookup, users, playlists and albums, comments,
  likers, reposters, related tracks, search, resolve, tag tracks, charts.
- **Account reads:** `/me`, stream and history, own uploads, likes, reposts,
  followers, featured profiles, web profiles, conversations and messages.
- **Mutations:** create, update and delete playlists; reorder playlist tracks;
  like and unlike tracks or playlists; repost and unrepost tracks or playlists;
  create and delete comments; update track metadata; record and clear play
  history.
- **Media:** resolve a transcoding to a signed CDN URL, stream progressive
  audio without forwarding credentials, parse HLS master and media playlists.
- **Escape hatch:** `Client::raw_request` reaches routes that do not have a
  typed wrapper yet while keeping authentication, URL validation, retries and
  errors in one place.
- **Official API:** optional PKCE/OAuth helpers and multipart track upload for
  applications registered with SoundCloud.

See the [compatibility matrix](https://github.com/drawiks/sc-rs-v2/blob/main/docs/COMPATIBILITY.md)
for individual methods, response models and limitations.

## Examples

Search and inspect a track:

```no_run
use sc_rs_v2::{Client, PageParams};

# async fn run() -> Result<(), sc_rs_v2::Error> {
let client = Client::builder().client_id("your-client-id").build()?;
let mut users = client.search_users("electronic", &PageParams::new().limit(5))?;
if let Some(page) = users.next_page().await? {
    for user in page.collection {
        println!("{} (@{})", user.id, user.username);
    }
}
# Ok(())
# }
```

Perform an authenticated action:

```no_run
use sc_rs_v2::{Client, CreatePlaylist, PlaylistTrack, TrackId};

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
println!("created playlist {}", created.id);
# Ok(())
# }
```

Resolve a progressive stream:

```no_run
use futures_util::StreamExt;
use sc_rs_v2::Client;

# async fn run() -> Result<(), Box<dyn std::error::Error>> {
let client = Client::builder().client_id("your-client-id").build()?;
let track = client.track(123456u64).await?;
let transcoding = track
    .transcodings()
    .iter()
    .find(|item| item.format.as_ref().and_then(|format| format.protocol.as_deref()) == Some("progressive"))
    .ok_or("no progressive stream")?;
let stream = client.resolve_transcoding(transcoding).await?;
// Hand the signed URL to your player, or consume bytes with open_stream:
let _bytes = client.open_stream(&stream).await?;
# Ok(())
# }
```

`ResolvedStream` URLs are short-lived signed URLs. Their `Debug` output is
redacted. Never log the URL returned by `url()`.

## Behavior

- API requests never follow redirects automatically. Relative `next_href`
  values are checked against the configured API origin and have stale
  credentials removed.
- `GET` retries `429`, `500`, `502`, `503` and `504` twice by default with
  exponential backoff. `Retry-After` seconds are honoured up to
  `RetryPolicy::max_delay`. Mutations are never retried automatically.
- Transport errors are stored without their request URL, and `Debug` for the
  client and builder redacts all credentials.
- Missing optional response fields become `None` or defaults. Unknown fields
  are ignored. Unknown `kind` values returned by resolve or search are kept in
  `Resolved::Unknown(Value)` instead of breaking the page.
- Malformed required fields, such as a non-numeric track id, return
  `Error::Decode`.
- HTTP failures return `Error::Api(ApiError)` with the original status code,
  optional code, message and error details. Empty or non-JSON error bodies are
  still API errors.

## Development

Local Rust is not required. Every push runs formatting, Clippy with warnings as
errors, tests and rustdoc on GitHub Actions. The regular suite is offline and
uses WireMock; no SoundCloud account or credentials are needed.

Live mutation behavior is not exercised in CI because it needs a real OAuth
token and disposable content. Treat those wrappers as experimental until
verified against your account. See the [compatibility matrix](https://github.com/drawiks/sc-rs-v2/blob/main/docs/COMPATIBILITY.md).

## License

MIT. See [LICENSE](https://github.com/drawiks/sc-rs-v2/blob/main/LICENSE).
