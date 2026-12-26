# Compatibility

The client targets `https://api-v2.soundcloud.com`, the private API used by the
SoundCloud web player. There is no public specification or compatibility
promise from SoundCloud. This page records what is implemented, what evidence
it is based on, and what is intentionally left out.

## Evidence levels

- **typed:** a typed wrapper, serde model and offline request/response test.
- **experimental:** the route, HTTP verb and payload shape were taken from
  current public web-player bundles or maintained community clients, but the
  operation has not been executed against a live account in this repository.
  Offline tests verify only our request shape and decoding.
- **raw only:** no typed wrapper. The route can be reached with
  `Client::raw_request`.
- **unsupported:** deliberately not implemented.

Offline tests do not prove that SoundCloud currently accepts a mutation. The
project does not have a test account. Run experiments on your own account,
preferably a throwaway one, before relying on a write operation.

## Catalog and user reads

| Area | Methods | Status |
|---|---|---|
| Resolve | `resolve` | typed |
| Tracks | `track`, `tracks` (up to 50 ids), `track_albums`, `track_playlists`, `related_tracks` | typed |
| Track interactions | `track_comments`, `track_likers`, `track_reposters`, `track_download_info` | typed |
| Playlists | `playlist`, `playlist_likers`, `playlist_reposters` | typed |
| Search | `search_all`, `search_tracks`, `search_users`, `search_albums`, `search_playlists` | typed |
| Discovery | `recent_tag_tracks`, `charts` | typed |
| Users | `user`, `user_tracks`, `user_top_tracks`, `user_albums`, `user_playlists`, `user_followers`, `user_followings` | typed |
| User activity | `user_likes`, `user_track_likes`, `user_comments`, `user_related_artists`, `user_featured_profiles`, `user_stream`, `user_reposts` | typed |
| Profiles | `user_web_profiles`, `user_emails` | typed |
| Comments | `comment` | typed |
| System playlists | `system_playlist` | typed |
| Single tracks | pagination via `Paginator::next_page` | typed |

`user_emails` requires an OAuth token. Other user reads attach the token when
configured and can expose private or personalized content.

## Account reads

All methods in this table require OAuth and return `Error::AuthRequired`
locally when no token is configured.

| Area | Methods | Status |
|---|---|---|
| Profile | `me` | typed |
| History | `my_history` | typed |
| Stream | `my_stream` | typed |
| Library | `my_library`, `my_library_stations` | experimental |
| Messages | `user_conversations`, `user_unread_conversations`, `user_conversation_messages` | typed (token needed for private data) |

`my_library` and `my_library_stations` decode known entities through
`Resolved`; new collection kinds are preserved as `Resolved::Unknown`.

## Mutations

All mutations require OAuth. None are retried automatically.

| Operation | Methods | Status |
|---|---|---|
| Playlists | `create_playlist`, `update_playlist` (including reordering), `delete_playlist` | experimental |
| Comments | `create_comment`, `delete_comment` | experimental |
| Track likes | `like_track`, `unlike_track` | experimental |
| Playlist likes | `like_playlist`, `unlike_playlist` | experimental |
| Track reposts | `repost_track`, `unrepost_track` | experimental |
| Playlist reposts | `repost_playlist`, `unrepost_playlist` | experimental |
| Track metadata | `update_track` | experimental |
| History | `record_play`, `clear_history` | experimental |

Payload notes:

- Playlist create/update sends `{"playlist": ...}`. Track ids inside playlists
  are objects such as `{"id": 123}`.
- A comment is sent as flat JSON with `body` and optional `timestamp`.
- Likes and reposts use `PUT`/`DELETE` without a body.
- Track updates send `{"track": ...}`. Audio replacement is not part of this
  operation.
- Play history is recorded with `{"track_urn": "soundcloud:tracks:..."}`.

The routes were cross-checked against the current public player endpoint table
and the Swift `SoundCloud` client. SoundCloud can change them independently of
this crate.

## Media

Available with the default `media` feature.

| Operation | Methods | Notes |
|---|---|---|
| Transcoding resolution | `resolve_transcoding` | GETs the API transcoding URL and returns a signed CDN URL |
| Progressive bytes | `open_stream`, `open_url` | follows CDN redirects manually; never attaches API credentials |
| HLS parsing | `fetch_hls_playlist`, `fetch_hls_playlist_for`, `hls::HlsPlaylist::parse` | parses master/media playlists, variants, renditions, segments, keys, init maps and byte ranges |

The crate returns HLS descriptors and can fetch any listed URI with
`open_url`. It does not decrypt AES-128 segments, merge segments or mux audio.
Use an audio player for playback. Signed URLs expire; resolve a transcoding
again after a CDN `403` or `404`.

## Raw requests

`Client::raw_request(method, path, query, body)` sends JSON to a relative API
path. It applies `client_id` and the configured OAuth token, retries only
`GET`, parses API errors and returns `Value` (`Null` for an empty successful
response). Absolute URLs, protocol-relative paths, dot segments, backslashes,
queries and fragments in the path are rejected.

Use it for less common operations found in the web player table, for example:

- `charts/selections`, `search/queries`, `search/suggest/tags`;
- `stream/posts`, `stream/notifications`, `mixed-selections`;
- `me/artist-shortcuts`, `me/connected-applications`, notification preferences;
- `users/:id/settings`, `users/:id/spotlight`, `tags/suggested/...`;
- new endpoints that appear before a typed wrapper is added.

The route names come from the public web bundle observed while building this
crate. Their presence in that bundle is not a compatibility guarantee.

## Not implemented

- **Follow and unfollow.** The web player currently signs
  `POST`/`DELETE me/followings/:id` requests with a private signature value
  computed in the browser. Reproducing that signing scheme would amount to
  extracting client secrets and bypassing protection around the endpoint.
  The crate does not do that. Reading followers and followings is supported.
- **Audio upload through the private web API, artwork replacement,
  profile/password/email changes and account deletion.** These are multi-step
  or signed flows. Uploads are supported separately through the optional
  `official` module and `api.soundcloud.com` when you have a registered
  application. Artwork replacement and account administration are not wrapped.
- **Realtime features, ads, telemetry and payments.** No typed coverage.
- **DRM, paid-tier restrictions, geo-blocking or private-content bypass.**
  Only resources available to the supplied account and region can be read.
- **OAuth refresh for the private API.** The crate handles an existing
  private-API OAuth token; it is not an OAuth server SDK.
  `official::OfficialOAuth` is an optional client helper for the public API
  only and does not make private-API tokens refreshable.

## Official API (optional)

The `official` feature is off by default. It adds:

- `OfficialOAuth`: PKCE S256 flow generation, authorization URL, code exchange,
  single-use refresh-token exchange, client-credentials token exchange and
  redacted token storage.
- `OfficialClient::upload_track`: multipart upload to the official `/tracks`
  endpoint using `Authorization: OAuth <access token>`.
- `UploadTrack`: title, optional artist/description/genre/tags/sharing,
  filename, MIME type and in-memory audio bytes.

These helpers were written against SoundCloud's public API guide and are
covered by mock-server tests. They have not been exercised against a real
registered application in this repository. The official API has its own rate
limits, token lifetimes and upload constraints; consult SoundCloud's
documentation before production use.

## Feature flags

| Feature | Default | Effect |
|---|---|---|
| `discover` | yes | `Client::discover`, `ClientBuilder::discover`, automatic refresh of a rotated client id |
| `media` | yes | transcoding resolution, CDN byte streams, HLS fetching |
| `official` | no | `official::OfficialOAuth` and `official::OfficialClient` for the documented public API and uploads |
| `full` | no | enables `discover`, `media` and `official` |

The HLS parser is always available as `sc_rs_v2::hls`. Without `media`, API
metadata still includes `Track::media` and `Track::transcodings`; only network
stream helpers are omitted.
