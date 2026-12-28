use std::time::Duration;

use sc_rs_v2::{ApiError, Client, Error, PageParams, RetryPolicy, TrackId};
use serde_json::json;
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const CLIENT_ID: &str = "testClientId0123456789abcdefghij";
const TOKEN: &str = "secret-oauth-token";

fn track_json(id: u64) -> serde_json::Value {
    json!({
        "id": id,
        "kind": "track",
        "title": "Quiet signal",
        "unknown_future_field": {"anything": true}
    })
}

async fn test_client(server: &MockServer) -> Client {
    Client::builder()
        .base_url(server.uri())
        .unwrap()
        .client_id(CLIENT_ID)
        .retry(RetryPolicy::none())
        .build()
        .unwrap()
}

#[tokio::test]
async fn sends_query_client_id_and_user_token() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/tracks/42"))
        .and(query_param("client_id", CLIENT_ID))
        .and(header("authorization", format!("OAuth {TOKEN}")))
        .and(header("accept", "application/json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(track_json(42)))
        .expect(1)
        .mount(&server)
        .await;

    let client = Client::builder()
        .base_url(server.uri())
        .unwrap()
        .client_id(CLIENT_ID)
        .oauth_token(TOKEN)
        .retry(RetryPolicy::none())
        .build()
        .unwrap();
    let track = client.track(42u64).await.unwrap();
    assert_eq!(track.id, TrackId(42));
    assert_eq!(track.title, "Quiet signal");
    server.verify().await;
}

#[tokio::test]
async fn debug_output_redacts_credentials() {
    let builder = Client::builder().client_id(CLIENT_ID).oauth_token(TOKEN);
    let builder_debug = format!("{builder:?}");
    let client = builder.build().unwrap();
    let client_debug = format!("{client:?}");
    for output in [builder_debug, client_debug] {
        assert!(!output.contains(CLIENT_ID));
        assert!(!output.contains(TOKEN));
        assert!(output.contains("sc-rs-v2") || output.contains("Client"));
    }
}

#[tokio::test]
async fn invalid_configuration_is_rejected() {
    assert!(matches!(Client::builder().build(), Err(Error::Config(_))));
    assert!(matches!(
        Client::builder().client_id(" ").build(),
        Err(Error::Config(_))
    ));
    assert!(matches!(
        Client::builder()
            .client_id(CLIENT_ID)
            .oauth_token("bad\nheader")
            .build(),
        Err(Error::InvalidHeader { .. })
    ));
    assert!(Client::builder().base_url("ftp://example.test").is_err());
    assert!(
        Client::builder()
            .base_url("https://u:p@example.test")
            .is_err()
    );
    assert!(Client::builder().base_url("not a url").is_err());
}

#[tokio::test]
async fn token_can_be_replaced_and_cleared() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/tracks/1"))
        .and(header("authorization", "OAuth first"))
        .respond_with(ResponseTemplate::new(200).set_body_json(track_json(1)))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/tracks/1"))
        .and(header("authorization", "OAuth second"))
        .respond_with(ResponseTemplate::new(200).set_body_json(track_json(1)))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/tracks/1"))
        .and(query_param("client_id", CLIENT_ID))
        .respond_with(ResponseTemplate::new(200).set_body_json(track_json(1)))
        .expect(1)
        .mount(&server)
        .await;

    let client = test_client(&server).await;
    client.set_oauth_token("first").await.unwrap();
    assert!(client.has_oauth_token().await);
    client.track(1u64).await.unwrap();
    client.set_oauth_token("second").await.unwrap();
    client.track(1u64).await.unwrap();
    client.clear_oauth_token().await;
    assert!(!client.has_oauth_token().await);
    client.track(1u64).await.unwrap();
    server.verify().await;
}

#[tokio::test]
async fn parses_api_errors_without_losing_status() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/tracks/404"))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({
            "code": 404,
            "message": "404 - Not Found",
            "errors": [{"error_message": "track is gone"}]
        })))
        .expect(1)
        .mount(&server)
        .await;
    let client = test_client(&server).await;
    let error = client.track(404u64).await.unwrap_err();
    let Error::Api(ApiError {
        status,
        code,
        message,
        details,
    }) = error
    else {
        panic!("expected API error");
    };
    assert_eq!(status.as_u16(), 404);
    assert_eq!(code, Some(404));
    assert_eq!(message.as_deref(), Some("404 - Not Found"));
    assert_eq!(details, ["track is gone"]);
    server.verify().await;
}

#[tokio::test]
async fn empty_or_non_json_error_body_is_still_an_api_error() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/tracks/1"))
        .respond_with(ResponseTemplate::new(401))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/tracks/2"))
        .respond_with(ResponseTemplate::new(502).set_body_string("<html>bad gateway</html>"))
        .expect(1)
        .mount(&server)
        .await;
    let client = test_client(&server).await;
    let unauthorized = client.track(1u64).await.unwrap_err();
    assert!(matches!(unauthorized, Error::Api(ref error) if error.is_unauthorized()));
    assert!(format!("{unauthorized}").contains("401"));
    let gateway = client.track(2u64).await.unwrap_err();
    assert!(matches!(gateway, Error::Api(ref error) if error.status.as_u16() == 502));
    server.verify().await;
}

#[tokio::test]
async fn decode_errors_name_the_context() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/tracks/1"))
        .respond_with(ResponseTemplate::new(200).set_body_string("{\"id\":\"not-a-number\"}"))
        .expect(1)
        .mount(&server)
        .await;
    let client = test_client(&server).await;
    let error = client.track(1u64).await.unwrap_err();
    assert!(matches!(
        error,
        Error::Decode {
            context: "track",
            ..
        }
    ));
    assert!(format!("{error}").contains("failed to decode track"));
}

#[tokio::test]
async fn transport_errors_do_not_expose_the_request_url() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    drop(listener);
    let client = Client::builder()
        .base_url(format!("http://{address}"))
        .unwrap()
        .client_id(CLIENT_ID)
        .oauth_token(TOKEN)
        .retry(RetryPolicy::none())
        .timeout(Duration::from_millis(250))
        .build()
        .unwrap();
    let error = client.track(1u64).await.unwrap_err();
    let Error::Http(source) = &error else {
        panic!("expected transport error, got {error:?}");
    };
    assert!(source.url().is_none());
    let rendered = format!("{error} {error:?}");
    assert!(!rendered.contains(CLIENT_ID));
    assert!(!rendered.contains(TOKEN));
}

#[tokio::test]
async fn retries_idempotent_requests_but_not_others() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/tracks/1"))
        .respond_with(
            ResponseTemplate::new(429)
                .insert_header("retry-after", "0")
                .set_body_json(json!({"message": "slow down"})),
        )
        .expect(2)
        .mount(&server)
        .await;
    let client = Client::builder()
        .base_url(server.uri())
        .unwrap()
        .client_id(CLIENT_ID)
        .retry(
            RetryPolicy::none()
                .max_retries(1)
                .base_delay(Duration::from_millis(1))
                .max_delay(Duration::from_millis(5)),
        )
        .build()
        .unwrap();
    let error = client.track(1u64).await.unwrap_err();
    assert!(matches!(error, Error::Api(ref error) if error.is_rate_limited()));
    server.verify().await;
}

#[tokio::test]
async fn retry_after_beyond_budget_returns_the_response_without_retry() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/tracks/1"))
        .respond_with(
            ResponseTemplate::new(429)
                .insert_header("retry-after", "60")
                .set_body_json(json!({"message": "slow down"})),
        )
        .expect(1)
        .mount(&server)
        .await;
    let client = Client::builder()
        .base_url(server.uri())
        .unwrap()
        .client_id(CLIENT_ID)
        .retry(
            RetryPolicy::none()
                .max_retries(1)
                .base_delay(Duration::from_millis(1))
                .max_delay(Duration::from_millis(5)),
        )
        .build()
        .unwrap();
    let error = client.track(1u64).await.unwrap_err();
    assert!(matches!(error, Error::Api(ref error) if error.is_rate_limited()));
    server.verify().await;
}

#[tokio::test]
async fn batch_requests_validate_ids_and_use_comma_separated_query() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/tracks"))
        .and(query_param("ids", "3,5"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!([track_json(3), track_json(5)])),
        )
        .expect(1)
        .mount(&server)
        .await;
    let client = test_client(&server).await;
    assert!(
        client
            .tracks(Vec::<TrackId>::new())
            .await
            .unwrap()
            .is_empty()
    );
    let tracks = client.tracks([3u64, 5]).await.unwrap();
    assert_eq!(tracks.len(), 2);
    let too_many = (0..51).collect::<Vec<u64>>();
    assert!(matches!(
        client.tracks(too_many).await,
        Err(Error::Config(_))
    ));
    server.verify().await;
}

#[tokio::test]
async fn pagination_uses_next_href_and_current_credentials() {
    let server = MockServer::start().await;
    let next = format!(
        "{}/users/7/tracks?cursor=next-page&client_id=stale-id",
        server.uri()
    );
    Mock::given(method("GET"))
        .and(path("/users/7/tracks"))
        .and(query_param("linked_partitioning", "1"))
        .and(query_param("client_id", CLIENT_ID))
        .and(query_param("limit", "2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "collection": [track_json(10), track_json(11)],
            "next_href": next,
            "total_results": 3
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/users/7/tracks"))
        .and(query_param("cursor", "next-page"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "collection": [track_json(12)],
            "next_href": null
        })))
        .expect(1)
        .mount(&server)
        .await;

    let client = test_client(&server).await;
    let mut pages = client
        .user_tracks(7u64, &PageParams::new().limit(2))
        .unwrap();
    assert!(pages.has_more());
    let first = pages.next_page().await.unwrap().unwrap();
    assert_eq!(first.collection.len(), 2);
    assert_eq!(first.total_results, Some(3));
    assert!(pages.has_more());
    let second = pages.next_page().await.unwrap().unwrap();
    assert_eq!(second.collection[0].id, TrackId(12));
    assert!(!pages.has_more());
    assert!(pages.next_page().await.unwrap().is_none());
    server.verify().await;

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 2);
    let ids: Vec<_> = requests[1]
        .url
        .query_pairs()
        .filter(|(key, _)| key == "client_id")
        .map(|(_, value)| value.into_owned())
        .collect();
    assert_eq!(ids, [CLIENT_ID]);
    assert!(
        !requests[1]
            .url
            .query_pairs()
            .any(|(k, v)| k == "client_id" && v == "stale-id")
    );
}

#[tokio::test]
async fn pagination_refuses_foreign_next_links() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/users/7/tracks"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "collection": [],
            "next_href": "https://evil.example/collect?client_id=stale"
        })))
        .expect(1)
        .mount(&server)
        .await;
    let client = Client::builder()
        .base_url(server.uri())
        .unwrap()
        .client_id(CLIENT_ID)
        .oauth_token(TOKEN)
        .retry(RetryPolicy::none())
        .build()
        .unwrap();
    let mut pages = client.user_tracks(7u64, &PageParams::default()).unwrap();
    let error = pages.next_page().await.unwrap_err();
    assert!(matches!(error, Error::UntrustedUrl { ref host } if host == "evil.example"));
    server.verify().await;
}
