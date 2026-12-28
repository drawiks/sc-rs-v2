use sc_rs_v2::{ChartParams, Client, RetryPolicy};
use serde_json::json;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const CLIENT_ID: &str = "chartsClientId0123456789abcdefgh";

#[tokio::test]
async fn charts_use_working_defaults_and_decode_ranked_entries() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/charts"))
        .and(query_param("kind", "trending"))
        .and(query_param("genre", "soundcloud:genres:all-music"))
        .and(query_param("limit", "2"))
        .and(query_param("client_id", CLIENT_ID))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "genre": "soundcloud:genres:all-music",
            "kind": "trending",
            "last_updated": "2026-12-27T09:59:03Z",
            "query_urn": "soundcloud:charts:c974a393dfd9437eb84eeab0a8f29b26",
            "next_href": "https://api-v2.soundcloud.com/charts?offset=2&kind=trending&limit=2",
            "collection": [
                {"track": {"id": 101, "kind": "track", "title": "First"}, "score": 0.84},
                {"track": {"id": 102, "kind": "track", "title": "Second"}, "score": 0.52}
            ]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let client = Client::builder()
        .base_url(server.uri())
        .unwrap()
        .client_id(CLIENT_ID)
        .retry(RetryPolicy::none())
        .build()
        .unwrap();
    let page = client
        .charts(&ChartParams::default().limit(2))
        .await
        .unwrap();

    assert_eq!(page.kind.as_deref(), Some("trending"));
    assert_eq!(page.genre.as_deref(), Some("soundcloud:genres:all-music"));
    assert_eq!(page.last_updated.as_deref(), Some("2026-12-27T09:59:03Z"));
    assert_eq!(page.collection.len(), 2);
    assert_eq!(page.collection[0].track.title, "First");
    assert_eq!(page.collection[0].score, 0.84);
    assert_eq!(page.collection[1].track.id.0, 102);
    assert!(page.next_href.as_deref().unwrap().contains("offset=2"));
    server.verify().await;
}

#[tokio::test]
async fn charts_allow_explicit_kind_genre_and_offset() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/charts"))
        .and(query_param("kind", "top"))
        .and(query_param("genre", "soundcloud:genres:electronic"))
        .and(query_param("limit", "1"))
        .and(query_param("offset", "4"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "kind": "top",
            "genre": "soundcloud:genres:electronic",
            "collection": [{"track": {"id": 7, "title": "Seven"}, "score": 1.0}]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let client = Client::builder()
        .base_url(server.uri())
        .unwrap()
        .client_id(CLIENT_ID)
        .retry(RetryPolicy::none())
        .build()
        .unwrap();
    let page = client
        .charts(
            &ChartParams::new("top")
                .genre("soundcloud:genres:electronic")
                .limit(1)
                .offset(4),
        )
        .await
        .unwrap();
    assert_eq!(page.kind.as_deref(), Some("top"));
    assert_eq!(page.collection[0].track.id.0, 7);
    assert_eq!(page.next_href, None);
    server.verify().await;
}
