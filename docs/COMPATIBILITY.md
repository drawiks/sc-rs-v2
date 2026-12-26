# Compatibility

`sc-rs-v2` targets `https://api-v2.soundcloud.com`, the API used by the
SoundCloud web player. SoundCloud does not publish a specification or
compatibility policy for it. This page lists the methods covered by the crate,
their request formats and deliberate gaps.

## Labels

| Label | Meaning |
|---|---|
| Typed | A typed wrapper, response model and request/response tests |
| Experimental | A typed wrapper for a private write or newer collection endpoint; request details can vary by account, region or server deployment |
| Raw only | No typed wrapper; use `Client::raw_request` |
| Not supported | Intentionally outside the crate |

The tests use a local mock server. They verify this crate's request format and
response decoding; they do not exercise SoundCloud's production servers.

## Catalog and user reads

| Area | Methods | Coverage |
|---|---|---|
| Resolve | `resolve` | Typed |
| Tracks | `track`, `tracks` (up to 50 IDs), `track_albums`, `track_playlists`, `related_tracks` | Typed |
| Track interactions | `track_comments`, `track_likers`, `track_reposters`, `track_download_info` | Typed |
| Playlists | `playlist`, `playlist_likers`, `playlist_reposters` | Typed |
| Search | `search_all`, `search_tracks`, `search_users`, `search_albums`, `search_playlists` | Typed |
| Discovery | `recent_tag_tracks`, `charts` | Typed |
| Users | `user`, `user_tracks`, `user_top_tracks`, `user_albums`, `user_playlists`, `user_followers`, `user_followings` | Typed |
| User activity | `user_likes`, `user_track_likes`, `user_comments`, `user_related_artists`, `user_featured_profiles`, `user_stream`, `user_reposts` | Typed |
| Profiles | `user_web_profiles`, `user_emails` | Typed |
| Comments | `comment` | Typed |
| System playlists | `system_playlist` | Typed |
| Pagination | `Paginator::next_page` for every collection above | Typed |

`user_emails` requires an OAuth token. Other user reads attach the configured
token automatically and may return private or personalized data.

## Account reads

Every method in this section requires OAuth and returns `Error::AuthRequired`
locally when no token is configured.

| Area | Methods | Coverage |
|---|---|---|
| Profile | `me` | Typed |
| History | `my_history` | Typed |
| Stream | `my_stream` | Typed |
| Library | `my_library`, `my_library_stations` | Experimental |
| Messages | `user_conversations`, `user_unread_conversations`, `user_conversation_messages` | Typed |

`my_library` and `my_library_stations` decode known entities through
`Resolved`. Unrecognized collection kinds remain available as
`Resolved::Unknown(Value)`.

## Mutations

All mutations require OAuth and return `Error::AuthRequired` without a token.
None are retried automatically.

| Operation | Methods | Coverage |
|---|---|---|
| Playlists | `create_playlist`, `update_playlist` (including reordering), `delete_playlist` | Experimental |
| Comments | `create_comment`, `delete_comment` | Experimental |
| Track likes | `like_track`, `unlike_track` | Experimental |
| Playlist likes | `like_playlist`, `unlike_playlist` | Experimental |
| Track reposts | `repost_track`, `unrepost_track` | Experimental |
| Playlist reposts | `repost_playlist`, `unrepost_playlist` | Experimental |
| Track metadata | `update_track` | Experimental |
| History | `record_play`, `clear_history` | Experimental |

Request formats:

- Playlist create and update send `{"playlist": ...}`. Track IDs inside a
  playlist are objects such as `{"id": 123}`.
- Comments are sent as flat JSON with `body` and optional `timestamp`.
- Likes and reposts use `PUT` and `DELETE` without a body.
- Track updates send `{"track": ...}`. This changes metadata only, not audio.
- Play history is recorded with `{"track_urn": "soundcloud:tracks:..."}`.

These routes follow the endpoint table of the public web player. SoundCloud
can change their verbs, payloads or permission requirements independently of
this crate.

## Media

Available with the `media` feature, enabled by default.

| Operation | Methods | Notes |
|---|---|---|
| Transcoding resolution | `resolve_transcoding` | Requests the API transcoding URL and returns a signed CDN URL |
| Progressive bytes | `open_stream`, `open_url` | Follows CDN redirects manually and never attaches API credentials |
| HLS parsing | `fetch_hls_playlist`, `fetch_hls_playlist_for`, `hls::HlsPlaylist::parse` | Parses master and media playlists, variants, renditions, segments, keys, init maps and byte ranges |

The crate returns HLS descriptors and can fetch any listed URI with
`open_url`. It does not decrypt AES-128 segments, merge segments or mux audio.
Playback is left to an audio player. Signed URLs expire; resolve the
transcoding again after a CDN `403` or `404`.

## Raw requests

`Client::raw_request(method, path, query, body)` sends JSON to a relative API
path. It applies `client_id` and the configured OAuth token, retries only
`GET`, maps API errors and returns `Value`, or `Value::Null` for an empty
successful response. Absolute URLs, protocol-relative paths, dot segments,
backslashes, queries and fragments in the path are rejected.

The public web player exposes additional routes that have no typed wrapper:

- `charts/selections`, `search/queries`, `search/suggest/tags`
- `stream/posts`, `stream/notifications`, `mixed-selections`
- `me/artist-shortcuts`, `me/connected-applications`, notification preferences
- `users/:id/settings`, `users/:id/spotlight`, `tags/suggested/...`
- routes added to SoundCloud's player before this crate wraps them

Route names come from the public web bundle. Their presence there is not a
compatibility guarantee.

## Not supported

- **Follow and unfollow.** The web player signs `POST`/`DELETE
  me/followings/:id` with a private signature value computed in the browser.
  This crate does not reproduce that signing scheme. Reading followers and
  followings is supported.
- **Audio upload through the private web API, artwork replacement,
  profile/password/email changes and account deletion.** These are multi-step
  or signed flows outside the private client. Uploads are available separately
  through the optional `official` module.
- **Realtime, ads, telemetry and payments.** No typed coverage.
- **DRM, paid-tier restrictions, geo-blocking and private-content bypass.**
  Only resources available to the supplied account and region can be read.
- **Automatic refresh of private API OAuth tokens.** The caller supplies and
  rotates the token. `official::OfficialOAuth` manages tokens for the public
  API only.

## Official API (optional)

The `official` feature is disabled by default. It provides:

- `OfficialOAuth`: PKCE S256 flow generation, authorization URL construction,
  authorization-code exchange, single-use refresh-token exchange and
  client-credentials exchange.
- `OfficialClient::upload_track`: multipart upload to the official `/tracks`
  endpoint with `Authorization: OAuth <access token>`.
- `UploadTrack`: title, optional artist, description, genre, tags and sharing
  settings, filename, MIME type and in-memory audio bytes.

The module follows SoundCloud's public OAuth 2.1 and upload documentation.
Tests use a mock server. Live usage requires a registered application with
the appropriate scopes, and uploads require a user authorization-code token.
SoundCloud's rate limits and upload constraints apply.

## Feature flags

| Feature | Default | Effect |
|---|---|---|
| `discover` | yes | `Client::discover`, `ClientBuilder::discovery_page`, automatic refresh of a rotated client ID |
| `media` | yes | Transcoding resolution, CDN byte streams, HLS fetching |
| `official` | no | `official::OfficialOAuth` and `official::OfficialClient` for the public API and uploads |
| `full` | no | Enables `discover`, `media` and `official` |

The HLS parser is always available as `sc_rs_v2::hls::HlsPlaylist`. Without
`media`, response metadata still includes `Track::media` and
`Track::transcodings`; only network stream helpers are omitted.
