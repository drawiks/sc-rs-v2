use sc_rs_v2::{
    Client, CreatePlaylist, Error, PlaylistId, PlaylistTrack, RetryPolicy, TrackId, UpdatePlaylist,
    UserId,
};
use serde_json::{Value, json};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const CLIENT_ID: &str = "testClientId0123456789abcdefghij";
const TOKEN: &str = "mutation-token";

fn client(server: &MockServer, with_token: bool) -> Client {
    let builder = Client::builder()
        .base_url(server.uri())
        .unwrap()
        .client_id(CLIENT_ID)
        .retry(RetryPolicy::none());
    let builder = if with_token {
        builder.oauth_token(TOKEN)
    } else {
        builder
    };
    builder.build().unwrap()
}

fn playlist_json() -> Value {
    json!({"id": 77, "kind": "playlist", "title": "Night mix", "track_count": 2})
}

async fn received_body(request: &wiremock::Request) -> Value {
    serde_json::from_slice(&request.body).unwrap()
}

#[tokio::test]
async fn playlist_lifecycle_sends_wrapped_json_and_user_token() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/playlists"))
        .respond_with(ResponseTemplate::new(201).set_body_json(playlist_json()))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("PUT"))
        .and(path("/playlists/77"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": 77, "title": "Renamed", "kind": "playlist"
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("DELETE"))
        .and(path("/playlists/77"))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;

    let client = client(&server, true);
    let create = CreatePlaylist::new(
        "Night mix",
        "public",
        vec![PlaylistTrack::from(TrackId(1)), TrackId(2).into()],
    );
    let created = client.create_playlist(&create).await.unwrap();
    assert_eq!(created.id, PlaylistId(77));
    assert_eq!(created.tracks.len(), 0);

    let update = UpdatePlaylist {
        title: Some("Renamed".into()),
        tracks: Some(vec![TrackId(2).into()]),
        ..UpdatePlaylist::default()
    };
    let updated = client.update_playlist(77u64, &update).await.unwrap();
    assert_eq!(updated.title, "Renamed");
    client.delete_playlist(77u64).await.unwrap();
    server.verify().await;

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests[0].method.as_str(), "POST");
    assert_eq!(
        requests[0]
            .headers
            .get("authorization")
            .unwrap()
            .to_str()
            .unwrap(),
        format!("OAuth {TOKEN}")
    );
    assert!(
        requests[0]
            .url
            .query_pairs()
            .any(|(key, value)| key == "client_id" && value == CLIENT_ID)
    );
    assert_eq!(
        received_body(&requests[0]).await,
        json!({
            "playlist": {
                "title": "Night mix",
                "sharing": "public",
                "tracks": [{"id": 1}, {"id": 2}]
            }
        })
    );
    assert_eq!(requests[1].method.as_str(), "PUT");
    assert_eq!(
        received_body(&requests[1]).await,
        json!({"playlist": {"title": "Renamed", "tracks": [{"id": 2}]}})
    );
    assert_eq!(requests[2].method.as_str(), "DELETE");
    assert!(requests[2].body.is_empty());
}

#[tokio::test]
async fn comments_use_flat_json_and_can_be_deleted() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/tracks/5/comments"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({
            "id": 9, "kind": "comment", "body": "nice", "timestamp": 1234
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("DELETE"))
        .and(path("/comments/9"))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;

    let client = client(&server, true);
    let comment = client
        .create_comment(5u64, "nice", Some(1234))
        .await
        .unwrap();
    assert_eq!(comment.id.0, 9);
    assert_eq!(comment.timestamp, Some(1234));
    client.delete_comment(9u64).await.unwrap();
    server.verify().await;

    let requests = server.received_requests().await.unwrap();
    assert_eq!(
        received_body(&requests[0]).await,
        json!({"body": "nice", "timestamp": 1234})
    );
    assert_eq!(requests[1].method.as_str(), "DELETE");
}

#[tokio::test]
async fn preferences_reposts_and_history_hit_their_routes() {
    let server = MockServer::start().await;
    Mock::given(path("/users/3/track_likes/5"))
        .respond_with(ResponseTemplate::new(204))
        .expect(2)
        .mount(&server)
        .await;
    Mock::given(path("/users/3/playlist_likes/7"))
        .respond_with(ResponseTemplate::new(204))
        .expect(2)
        .mount(&server)
        .await;
    Mock::given(path("/me/track_reposts/5"))
        .respond_with(ResponseTemplate::new(204))
        .expect(2)
        .mount(&server)
        .await;
    Mock::given(path("/me/playlist_reposts/7"))
        .respond_with(ResponseTemplate::new(204))
        .expect(2)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/me/play-history"))
        .respond_with(ResponseTemplate::new(201))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("DELETE"))
        .and(path("/me/play-history"))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;

    let client = client(&server, true);
    let user: UserId = 3u64.into();
    let track: TrackId = 5u64.into();
    let playlist: PlaylistId = 7u64.into();
    client.like_track(user, track).await.unwrap();
    client.unlike_track(user, track).await.unwrap();
    client.like_playlist(user, playlist).await.unwrap();
    client.unlike_playlist(user, playlist).await.unwrap();
    client.repost_track(track).await.unwrap();
    client.unrepost_track(track).await.unwrap();
    client.repost_playlist(playlist).await.unwrap();
    client.unrepost_playlist(playlist).await.unwrap();
    client.record_play("soundcloud:tracks:5").await.unwrap();
    client.clear_history().await.unwrap();
    server.verify().await;

    let requests = server.received_requests().await.unwrap();
    let calls: Vec<_> = requests
        .iter()
        .map(|request| {
            (
                request.method.as_str().to_owned(),
                request.url.path().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        calls,
        [
            ("PUT", "/users/3/track_likes/5"),
            ("DELETE", "/users/3/track_likes/5"),
            ("PUT", "/users/3/playlist_likes/7"),
            ("DELETE", "/users/3/playlist_likes/7"),
            ("PUT", "/me/track_reposts/5"),
            ("DELETE", "/me/track_reposts/5"),
            ("PUT", "/me/playlist_reposts/7"),
            ("DELETE", "/me/playlist_reposts/7"),
            ("POST", "/me/play-history"),
            ("DELETE", "/me/play-history"),
        ]
        .map(|(method, path)| (method.to_owned(), path.to_owned()))
    );
    assert_eq!(
        received_body(&requests[8]).await,
        json!({"track_urn": "soundcloud:tracks:5"})
    );
    for request in &requests {
        assert!(request.headers.contains_key("authorization"));
        assert_eq!(
            request
                .url
                .query_pairs()
                .filter(|(k, _)| k == "client_id")
                .count(),
            1
        );
    }
}

#[tokio::test]
async fn mutations_require_oauth_without_sending_requests() {
    let server = MockServer::start().await;
    let client = client(&server, false);
    let create = CreatePlaylist::new("Mix", "private", Vec::new());
    assert!(matches!(
        client.create_playlist(&create).await,
        Err(Error::AuthRequired)
    ));
    assert!(matches!(
        client.like_track(3u64, 5u64).await,
        Err(Error::AuthRequired)
    ));
    assert!(matches!(
        client.repost_track(5u64).await,
        Err(Error::AuthRequired)
    ));
    assert!(matches!(
        client.create_comment(5u64, "hi", None).await,
        Err(Error::AuthRequired)
    ));
    assert!(matches!(client.me().await, Err(Error::AuthRequired)));
    assert!(matches!(
        client.my_history(&Default::default()).await,
        Err(Error::AuthRequired)
    ));
    assert!(matches!(
        client.track_download_info(5u64).await,
        Err(Error::AuthRequired)
    ));
    assert!(matches!(
        client.user_conversations(3u64, &Default::default()).await,
        Err(Error::AuthRequired)
    ));
    assert!(matches!(
        client
            .user_conversation_messages(3u64, "thread", &Default::default())
            .await,
        Err(Error::AuthRequired)
    ));
    assert!(
        server
            .received_requests()
            .await
            .unwrap_or_default()
            .is_empty()
    );
}

#[tokio::test]
async fn mutations_are_not_retried() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/playlists"))
        .respond_with(ResponseTemplate::new(503).set_body_json(json!({"message": "unavailable"})))
        .expect(1)
        .mount(&server)
        .await;
    let client = Client::builder()
        .base_url(server.uri())
        .unwrap()
        .client_id(CLIENT_ID)
        .oauth_token(TOKEN)
        .build()
        .unwrap();
    let error = client
        .create_playlist(&CreatePlaylist::new("Mix", "private", Vec::new()))
        .await
        .unwrap_err();
    assert!(matches!(error, Error::Api(ref error) if error.status.as_u16() == 503));
    server.verify().await;
}

#[tokio::test]
async fn updating_only_track_order_omits_other_fields() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path("/playlists/77"))
        .respond_with(ResponseTemplate::new(200).set_body_json(playlist_json()))
        .expect(1)
        .mount(&server)
        .await;
    let client = client(&server, true);
    let reorder = UpdatePlaylist {
        tracks: Some(vec![TrackId(9).into(), TrackId(4).into()]),
        ..UpdatePlaylist::default()
    };
    client.update_playlist(77u64, &reorder).await.unwrap();
    let requests = server.received_requests().await.unwrap();
    assert_eq!(
        received_body(&requests[0]).await,
        json!({"playlist": {"tracks": [{"id": 9}, {"id": 4}]}})
    );
}
