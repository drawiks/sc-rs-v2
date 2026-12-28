use sc_rs_v2::{
    Client, Error, Method, PageParams, Resolved, RetryPolicy, SystemPlaylist, UpdateTrack,
};
use serde_json::{Value, json};
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const CLIENT_ID: &str = "manageClientId0123456789abcdefgh";
const TOKEN: &str = "manage-token";

fn client(server: &MockServer) -> Client {
    Client::builder()
        .base_url(server.uri())
        .unwrap()
        .client_id(CLIENT_ID)
        .oauth_token(TOKEN)
        .retry(RetryPolicy::none())
        .build()
        .unwrap()
}

#[tokio::test]
async fn raw_requests_reach_unmodelled_endpoints_with_typed_transport() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/me/library/all"))
        .and(query_param("limit", "10"))
        .and(query_param("client_id", CLIENT_ID))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "collection": [{"kind": "track", "id": 1}],
            "next_href": null,
            "vendor_field": {"kept": true}
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/me/play-history"))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;

    let client = client(&server);
    let value = client
        .raw_request(Method::GET, "/me/library/all", &[("limit", "10")], None)
        .await
        .unwrap();
    assert_eq!(value["vendor_field"]["kept"], true);
    assert_eq!(value["collection"][0]["id"], 1);
    let empty = client
        .raw_request(
            Method::POST,
            "me/play-history",
            &[],
            Some(json!({"track_urn": "soundcloud:tracks:1"})),
        )
        .await
        .unwrap();
    assert_eq!(empty, Value::Null);
    server.verify().await;

    let requests = server.received_requests().await.unwrap();
    for request in &requests {
        assert_eq!(
            request
                .headers
                .get("authorization")
                .unwrap()
                .to_str()
                .unwrap(),
            format!("OAuth {TOKEN}")
        );
        assert_eq!(
            request
                .url
                .query_pairs()
                .filter(|(key, _)| key == "client_id")
                .count(),
            1
        );
    }
    assert_eq!(
        serde_json::from_slice::<Value>(&requests[1].body).unwrap(),
        json!({"track_urn": "soundcloud:tracks:1"})
    );
}

#[tokio::test]
async fn raw_requests_reject_paths_outside_the_api_base() {
    let server = MockServer::start().await;
    let client = client(&server);
    for path in [
        "",
        "https://evil.example/collect",
        "//evil.example/collect",
        "/tracks?client_id=stolen",
        "/tracks#fragment",
        "/tracks/../users/1",
        "/tracks//1",
        "/tracks\\1",
    ] {
        let error = client
            .raw_request(Method::GET, path, &[], None)
            .await
            .unwrap_err();
        assert!(
            matches!(error, Error::Config(_)),
            "path {path:?}: {error:?}"
        );
    }
    assert!(
        server
            .received_requests()
            .await
            .unwrap_or_default()
            .is_empty()
    );
}

#[tokio::test]
async fn updates_track_metadata_with_a_wrapped_payload() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path("/tracks/8"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": 8, "kind": "track", "title": "New name"
        })))
        .expect(1)
        .mount(&server)
        .await;
    let client = client(&server);
    let update = UpdateTrack {
        title: Some("New name".into()),
        description: Some("Notes".into()),
        genre: Some("Ambient".into()),
        ..UpdateTrack::default()
    };
    let track = client.update_track(8u64, &update).await.unwrap();
    assert_eq!(track.title, "New name");
    let requests = server.received_requests().await.unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&requests[0].body).unwrap(),
        json!({"track": {"title": "New name", "description": "Notes", "genre": "Ambient"}})
    );
}

#[tokio::test]
async fn fetches_single_comments_and_system_playlists() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/comments/12"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({"id": 12, "kind": "comment", "body": "hello"})),
        )
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/system-playlists/charts-top"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "soundcloud:system-playlists:charts-top",
            "urn": "soundcloud:system-playlists:charts-top",
            "kind": "system-playlist",
            "title": "Top",
            "permalink": "charts-top",
            "permalink_url": "https://soundcloud.com/discover/sets/charts-top",
            "playlist_type": "CHARTS",
            "likes_count": 12,
            "is_public": true,
            "seed": {"urn": "soundcloud:users:1", "permalink": "/soundcloud"},
            "user": {"id": 1, "username": "SoundCloud"},
            "tracks": [
                {"id": 10, "kind": "track", "monetization_model": "NOT_APPLICABLE", "policy": "ALLOW"}
            ]
        })))
        .expect(1)
        .mount(&server)
        .await;
    let client = client(&server);
    assert_eq!(client.comment(12u64).await.unwrap().body, "hello");
    let playlist: SystemPlaylist = client.system_playlist("charts-top").await.unwrap();
    assert_eq!(playlist.id, "soundcloud:system-playlists:charts-top");
    assert_eq!(playlist.title, "Top");
    assert_eq!(playlist.likes_count, Some(12));
    assert_eq!(playlist.tracks[0].id.0, 10);
    assert_eq!(playlist.user.unwrap().id.0, 1);
    assert!(matches!(
        client.system_playlist("../users").await,
        Err(Error::Config(_))
    ));
    server.verify().await;
}

#[tokio::test]
async fn library_returns_known_entities_and_preserves_unknown_ones() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/me/library/all"))
        .and(query_param("linked_partitioning", "1"))
        .and(query_param("limit", "2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "collection": [
                {"kind": "track", "id": 1, "title": "Saved"},
                {"kind": "future-collection", "id": 2, "payload": [1, 2, 3]}
            ],
            "next_href": null
        })))
        .expect(1)
        .mount(&server)
        .await;
    let client = client(&server);
    let mut library = client
        .my_library(&PageParams::new().limit(2))
        .await
        .unwrap();
    let page = library.next_page().await.unwrap().unwrap();
    assert_eq!(page.collection.len(), 2);
    match &page.collection[0] {
        Resolved::Track(track) => assert_eq!(track.title, "Saved"),
        other => panic!("expected track, got {other:?}"),
    }
    assert!(matches!(&page.collection[1], Resolved::Unknown(value) if value["id"] == 2));
    assert!(!library.has_more());
    server.verify().await;
}
