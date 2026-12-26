#![cfg(feature = "media")]

use futures_util::StreamExt;
use sc_rs_v2::{Client, Error, Format, RetryPolicy, Transcoding};
use serde_json::json;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const CLIENT_ID: &str = "mediaClientId0123456789abcdefgh";
const TOKEN: &str = "media-token";

fn transcoding(url: String) -> Transcoding {
    Transcoding {
        url,
        preset: Some("mp3_128".into()),
        duration: Some(1000),
        snipped: Some(false),
        format: Some(Format {
            protocol: Some("progressive".into()),
            mime_type: Some("audio/mpeg".into()),
        }),
        quality: Some("sq".into()),
    }
}

#[tokio::test]
async fn resolves_transcoding_and_streams_via_cdn_without_credentials() {
    let server = MockServer::start().await;
    let signed = format!("{}/cdn/audio.mp3?signature=cdn-secret", server.uri());
    Mock::given(method("GET"))
        .and(path("/media/abc"))
        .and(query_param("client_id", CLIENT_ID))
        .and(query_param("signature_tag", "keep-me"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"url": signed})))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/cdn/audio.mp3"))
        .respond_with(
            ResponseTemplate::new(302)
                .insert_header("location", "/cdn/final.mp3?signature=next-secret"),
        )
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/cdn/final.mp3"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("content-type", "audio/mpeg")
                .set_body_bytes(b"pretend-audio".to_vec()),
        )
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
    let transcoding = transcoding(format!(
        "{}/media/abc?client_id=stale&oauth_token=stale&signature_tag=keep-me",
        server.uri()
    ));
    let resolved = client.resolve_transcoding(&transcoding).await.unwrap();
    assert_eq!(resolved.url(), signed);
    let debug = format!("{resolved:?}");
    assert!(!debug.contains("cdn-secret"));
    assert!(debug.contains("REDACTED"));

    let mut stream = client.open_stream(&resolved).await.unwrap();
    let mut bytes = Vec::new();
    while let Some(chunk) = stream.next().await {
        bytes.extend_from_slice(&chunk.unwrap());
    }
    assert_eq!(bytes, b"pretend-audio");
    server.verify().await;

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 3);
    let api_request = &requests[0];
    assert_eq!(
        api_request
            .headers
            .get("authorization")
            .unwrap()
            .to_str()
            .unwrap(),
        format!("OAuth {TOKEN}")
    );
    let ids: Vec<_> = api_request
        .url
        .query_pairs()
        .filter(|(key, _)| key == "client_id")
        .map(|(_, value)| value.into_owned())
        .collect();
    assert_eq!(ids, [CLIENT_ID]);
    assert_eq!(
        api_request
            .url
            .query_pairs()
            .filter(|(key, _)| key == "oauth_token")
            .count(),
        0
    );
    for cdn_request in &requests[1..] {
        assert!(cdn_request.headers.get("authorization").is_none());
        let query: Vec<_> = cdn_request
            .url
            .query_pairs()
            .map(|(key, value)| (key.into_owned(), value.into_owned()))
            .collect();
        assert!(
            !query
                .iter()
                .any(|(key, _)| key == "client_id" || key == "oauth_token")
        );
    }
}

#[tokio::test]
async fn cdn_errors_are_reported_as_api_errors() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/cdn/gone.mp3"))
        .respond_with(ResponseTemplate::new(403).set_body_json(json!({"message": "expired"})))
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
    let error = match client
        .open_url(&format!("{}/cdn/gone.mp3?signature=x", server.uri()))
        .await
    {
        Err(error) => error,
        Ok(_) => panic!("expected the CDN request to fail"),
    };
    assert!(matches!(error, Error::Api(ref error) if error.is_forbidden()));
}

#[tokio::test]
async fn fetches_hls_manifest_from_the_signed_url() {
    let server = MockServer::start().await;
    let manifest = "\
#EXTM3U
#EXT-X-STREAM-INF:BANDWIDTH=160000,CODECS=\"mp4a.40.2\"
audio/160k.m3u8?token=next
";
    Mock::given(method("GET"))
        .and(path("/cdn/master.m3u8"))
        .respond_with(ResponseTemplate::new(200).set_body_string(manifest))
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
    let playlist = client
        .fetch_hls_playlist(&format!("{}/cdn/master.m3u8?signature=x", server.uri()))
        .await
        .unwrap();
    assert!(playlist.is_master());
    assert_eq!(playlist.variants.len(), 1);
    assert_eq!(playlist.variants[0].bandwidth, Some(160_000));
    assert_eq!(
        playlist.variants[0].uri.as_str(),
        format!("{}/cdn/audio/160k.m3u8?token=next", server.uri())
    );
    let requests = server.received_requests().await.unwrap();
    assert!(requests[0].headers.get("authorization").is_none());
}

#[tokio::test]
async fn empty_transcoding_and_unsafe_media_urls_are_rejected() {
    let server = MockServer::start().await;
    let client = Client::builder()
        .base_url(server.uri())
        .unwrap()
        .client_id(CLIENT_ID)
        .retry(RetryPolicy::none())
        .build()
        .unwrap();
    assert!(matches!(
        client
            .resolve_transcoding(&transcoding(String::new()))
            .await,
        Err(Error::Media(_))
    ));
    for url in [
        "file:///etc/passwd",
        "ftp://example.test/a",
        "https://u:p@example.test/a",
    ] {
        assert!(matches!(client.open_url(url).await, Err(Error::Media(_))));
    }
    assert!(
        server
            .received_requests()
            .await
            .unwrap_or_default()
            .is_empty()
    );
}
