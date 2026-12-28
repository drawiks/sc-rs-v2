#![cfg(feature = "discover")]

use sc_rs_v2::{Client, CreatePlaylist, Error, RetryPolicy};
use serde_json::json;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

fn track_json(id: u64) -> serde_json::Value {
    json!({"id": id, "kind": "track", "title": "Discovered"})
}

fn browser_script(id: &str) -> String {
    format!("window.__sc={{\"client_id\":\"{id}\",\"env\":\"production\"}};")
}

async fn mount_page(server: &MockServer, script_body: String, scripts: u64) {
    Mock::given(method("GET"))
        .and(path("/"))
        .respond_with(ResponseTemplate::new(200).set_body_string(format!(
            "<!doctype html><script src=\"{}/assets/player.js\"></script>",
            server.uri()
        )))
        .expect(scripts)
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/assets/player.js"))
        .respond_with(ResponseTemplate::new(200).set_body_string(script_body))
        .expect(scripts)
        .mount(server)
        .await;
}

#[tokio::test]
async fn discovers_client_id_without_sending_credentials_to_public_pages() {
    let server = MockServer::start().await;
    let id = "A1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6";
    mount_page(&server, browser_script(id), 1).await;
    Mock::given(method("GET"))
        .and(path("/tracks/1"))
        .and(query_param("client_id", id))
        .respond_with(ResponseTemplate::new(200).set_body_json(track_json(1)))
        .expect(1)
        .mount(&server)
        .await;

    let client = Client::builder()
        .base_url(server.uri())
        .unwrap()
        .discovery_page(server.uri())
        .unwrap()
        .retry(RetryPolicy::none())
        .build()
        .unwrap();
    assert_eq!(client.track(1u64).await.unwrap().title, "Discovered");
    server.verify().await;

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 3);
    for public_request in &requests[..2] {
        assert!(public_request.headers.get("authorization").is_none());
        assert!(
            !public_request
                .url
                .query_pairs()
                .any(|(key, _)| key == "client_id")
        );
    }
    assert_eq!(
        requests[2]
            .url
            .query_pairs()
            .filter(|(k, _)| k == "client_id")
            .count(),
        1
    );
}

#[tokio::test]
async fn refreshes_a_rotated_client_id_once_for_concurrent_requests() {
    let server = MockServer::start().await;
    let old = "a".repeat(32);
    let new = "b".repeat(32);
    mount_page(&server, browser_script(&new), 1).await;
    Mock::given(method("GET"))
        .and(path("/tracks/1"))
        .and(query_param("client_id", old.clone()))
        .respond_with(ResponseTemplate::new(401))
        .expect(2)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/tracks/1"))
        .and(query_param("client_id", new.clone()))
        .respond_with(ResponseTemplate::new(200).set_body_json(track_json(1)))
        .expect(2)
        .mount(&server)
        .await;

    let client = Client::builder()
        .base_url(server.uri())
        .unwrap()
        .discovery_page(server.uri())
        .unwrap()
        .client_id(old)
        .retry(RetryPolicy::none())
        .build()
        .unwrap();
    let (first, second) = tokio::join!(client.track(1u64), client.track(1u64));
    assert_eq!(first.unwrap().id.0, 1);
    assert_eq!(second.unwrap().id.0, 1);
    server.verify().await;
}

#[tokio::test]
async fn same_client_id_on_401_is_not_retried() {
    let server = MockServer::start().await;
    let id = "c".repeat(32);
    mount_page(&server, browser_script(&id), 1).await;
    Mock::given(method("GET"))
        .and(path("/tracks/1"))
        .and(query_param("client_id", id.clone()))
        .respond_with(ResponseTemplate::new(401))
        .expect(1)
        .mount(&server)
        .await;
    let client = Client::builder()
        .base_url(server.uri())
        .unwrap()
        .discovery_page(server.uri())
        .unwrap()
        .client_id(id)
        .retry(RetryPolicy::none())
        .build()
        .unwrap();
    let error = client.track(1u64).await.unwrap_err();
    assert!(matches!(error, Error::Api(ref error) if error.is_unauthorized()));
    server.verify().await;
}

#[tokio::test]
async fn concurrent_401_with_unchanged_client_id_discovers_once() {
    let server = MockServer::start().await;
    let id = "f".repeat(32);
    mount_page(&server, browser_script(&id), 1).await;
    Mock::given(method("GET"))
        .and(path("/tracks/1"))
        .and(query_param("client_id", id.clone()))
        .respond_with(ResponseTemplate::new(401))
        .expect(2)
        .mount(&server)
        .await;
    let client = Client::builder()
        .base_url(server.uri())
        .unwrap()
        .discovery_page(server.uri())
        .unwrap()
        .client_id(id)
        .retry(RetryPolicy::none())
        .build()
        .unwrap();
    let (first, second) = tokio::join!(client.track(1u64), client.track(1u64));
    assert!(matches!(first, Err(Error::Api(ref error)) if error.is_unauthorized()));
    assert!(matches!(second, Err(Error::Api(ref error)) if error.is_unauthorized()));
    server.verify().await;
}

#[tokio::test]
async fn mutations_are_not_replayed_after_client_id_rotation() {
    let server = MockServer::start().await;
    let old = "g".repeat(32);
    let new = "h".repeat(32);
    mount_page(&server, browser_script(&new), 0).await;
    Mock::given(method("POST"))
        .and(path("/playlists"))
        .and(query_param("client_id", old.clone()))
        .respond_with(ResponseTemplate::new(401))
        .expect(1)
        .mount(&server)
        .await;
    let client = Client::builder()
        .base_url(server.uri())
        .unwrap()
        .discovery_page(server.uri())
        .unwrap()
        .client_id(old)
        .oauth_token("mutation-token")
        .retry(RetryPolicy::none())
        .build()
        .unwrap();
    let error = client
        .create_playlist(&CreatePlaylist::new("Mix", "private", Vec::new()))
        .await
        .unwrap_err();
    assert!(matches!(error, Error::Api(ref error) if error.is_unauthorized()));
    server.verify().await;
}

#[tokio::test]
async fn explicit_client_id_does_not_trigger_discovery_on_401() {
    let server = MockServer::start().await;
    let id = "d".repeat(32);
    Mock::given(method("GET"))
        .and(path("/tracks/1"))
        .and(query_param("client_id", id.clone()))
        .respond_with(ResponseTemplate::new(401))
        .expect(1)
        .mount(&server)
        .await;
    let client = Client::builder()
        .base_url(server.uri())
        .unwrap()
        .client_id(id)
        .retry(RetryPolicy::none())
        .build()
        .unwrap();
    let error = client.track(1u64).await.unwrap_err();
    assert!(matches!(error, Error::Api(ref error) if error.is_unauthorized()));
    assert!(matches!(
        client.refresh_client_id().await,
        Err(Error::Config(_))
    ));
    server.verify().await;
}

#[tokio::test]
async fn discover_constructor_resolves_the_key_up_front() {
    let server = MockServer::start().await;
    let id = "e".repeat(32);
    mount_page(&server, browser_script(&id), 1).await;
    let client = Client::builder()
        .base_url(server.uri())
        .unwrap()
        .discovery_page(server.uri())
        .unwrap()
        .retry(RetryPolicy::none())
        .build()
        .unwrap();
    client.refresh_client_id().await.unwrap();
    server.verify().await;
}

#[tokio::test]
async fn missing_key_in_scripts_is_a_discovery_error() {
    let server = MockServer::start().await;
    mount_page(&server, "window.client_id='too-short';".into(), 1).await;
    let client = Client::builder()
        .base_url(server.uri())
        .unwrap()
        .discovery_page(server.uri())
        .unwrap()
        .retry(RetryPolicy::none())
        .build()
        .unwrap();
    let error = client.track(1u64).await.unwrap_err();
    assert!(matches!(error, Error::Discovery(_)));
    server.verify().await;
}

#[tokio::test]
async fn discovery_page_rejects_unsafe_urls() {
    let builder = Client::builder();
    assert!(builder.discovery_page("file:///etc/passwd").is_err());
    assert!(
        Client::builder()
            .discovery_page("https://soundcloud.com/")
            .is_ok()
    );
}
