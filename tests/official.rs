#![cfg(feature = "official")]

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use sc_rs_v2::Error;
use sc_rs_v2::official::{OfficialClient, OfficialOAuth, PkceFlow, UploadTrack, code_challenge};
use serde_json::json;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const CLIENT_ID: &str = "official-client-id";
const CLIENT_SECRET: &str = "official-client-secret";
const ACCESS_TOKEN: &str = "official-access-token";
const REFRESH_TOKEN: &str = "official-refresh-token";

#[test]
fn pkce_matches_the_rfc_vector_and_builds_the_authorization_url() {
    assert_eq!(
        code_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk").unwrap(),
        "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
    );
    let flow = PkceFlow::from_verifier("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk")
        .unwrap()
        .with_state("state-123");
    let url = flow
        .authorization_url(CLIENT_ID, "myapp://soundcloud/callback")
        .unwrap();
    assert_eq!(
        url.origin().ascii_serialization(),
        "https://secure.soundcloud.com"
    );
    assert_eq!(url.path(), "/authorize");
    let query: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();
    assert_eq!(query["client_id"], CLIENT_ID);
    assert_eq!(query["redirect_uri"], "myapp://soundcloud/callback");
    assert_eq!(query["response_type"], "code");
    assert_eq!(query["code_challenge_method"], "S256");
    assert_eq!(query["code_challenge"], flow.challenge());
    assert_eq!(query["state"], "state-123");

    let generated = PkceFlow::generate();
    assert_eq!(generated.verifier().len(), 64);
    assert_eq!(generated.state().len(), 32);
    assert_eq!(generated.challenge().len(), 43);
    assert!(!format!("{generated:?}").contains(generated.verifier()));
    assert!(code_challenge("too-short").is_err());
    assert!(code_challenge(&"a".repeat(129)).is_err());
}

#[tokio::test]
async fn exchanges_an_authorization_code_with_form_credentials() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/oauth/token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "access_token": ACCESS_TOKEN,
            "refresh_token": REFRESH_TOKEN,
            "expires_in": 3600,
            "token_type": "bearer",
            "scope": "non-expiring"
        })))
        .expect(1)
        .mount(&server)
        .await;
    let oauth = OfficialOAuth::with_token_url(
        format!("{}/oauth/token", server.uri()),
        CLIENT_ID,
        CLIENT_SECRET,
    )
    .unwrap();
    let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
    let token = oauth
        .exchange_code("auth-code", "myapp://callback", verifier)
        .await
        .unwrap();
    assert_eq!(token.access_token(), ACCESS_TOKEN);
    assert_eq!(token.refresh_token(), Some(REFRESH_TOKEN));
    assert_eq!(token.expires_in(), Some(3600));
    assert_eq!(token.token_type(), Some("bearer"));
    assert_eq!(token.scope(), Some("non-expiring"));
    let debug = format!("{token:?}");
    assert!(!debug.contains(ACCESS_TOKEN));
    assert!(!debug.contains(REFRESH_TOKEN));

    let requests = server.received_requests().await.unwrap();
    let content_type = requests[0]
        .headers
        .get("content-type")
        .unwrap()
        .to_str()
        .unwrap();
    assert!(content_type.starts_with("application/x-www-form-urlencoded"));
    assert!(requests[0].headers.get("authorization").is_none());
    let body = String::from_utf8(requests[0].body.clone()).unwrap();
    for expected in [
        "grant_type=authorization_code",
        "client_id=official-client-id",
        "client_secret=official-client-secret",
        "redirect_uri=myapp%3A%2F%2Fcallback",
        "code_verifier=dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk",
        "code=auth-code",
    ] {
        assert!(body.contains(expected), "missing {expected} in {body}");
    }
}

#[tokio::test]
async fn refresh_and_client_credentials_use_their_required_flows() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/refresh"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "access_token": "fresh-access", "refresh_token": "fresh-refresh"
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/client"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "access_token": "app-access", "expires_in": 3600
        })))
        .expect(1)
        .mount(&server)
        .await;
    let refreshing = OfficialOAuth::with_token_url(
        format!("{}/refresh", server.uri()),
        CLIENT_ID,
        CLIENT_SECRET,
    )
    .unwrap();
    let token = refreshing.refresh(REFRESH_TOKEN).await.unwrap();
    assert_eq!(token.access_token(), "fresh-access");
    assert_eq!(token.refresh_token(), Some("fresh-refresh"));

    let app =
        OfficialOAuth::with_token_url(format!("{}/client", server.uri()), CLIENT_ID, CLIENT_SECRET)
            .unwrap();
    let token = app.client_credentials().await.unwrap();
    assert_eq!(token.access_token(), "app-access");
    assert_eq!(token.refresh_token(), None);
    server.verify().await;

    let requests = server.received_requests().await.unwrap();
    let refresh_body = String::from_utf8(requests[0].body.clone()).unwrap();
    assert!(refresh_body.contains("grant_type=refresh_token"));
    assert!(refresh_body.contains("refresh_token=official-refresh-token"));
    assert_eq!(requests[1].body, b"grant_type=client_credentials");
    let expected = format!(
        "Basic {}",
        STANDARD.encode(format!("{CLIENT_ID}:{CLIENT_SECRET}"))
    );
    assert_eq!(
        requests[1]
            .headers
            .get("authorization")
            .unwrap()
            .to_str()
            .unwrap(),
        expected
    );
}

#[tokio::test]
async fn oauth_errors_are_redacted_and_typed() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({
            "error": "invalid_grant", "error_description": "code expired"
        })))
        .expect(1)
        .mount(&server)
        .await;
    let oauth =
        OfficialOAuth::with_token_url(format!("{}/token", server.uri()), CLIENT_ID, CLIENT_SECRET)
            .unwrap();
    let debug = format!("{oauth:?}");
    assert!(!debug.contains(CLIENT_ID));
    assert!(!debug.contains(CLIENT_SECRET));
    let error = oauth.refresh("bad-refresh-token").await.unwrap_err();
    assert!(matches!(error, Error::Api(ref error) if error.status.as_u16() == 400));
    assert!(error.to_string().contains("invalid_grant: code expired"));
    let rendered = format!("{error} {error:?}");
    assert!(!rendered.contains(CLIENT_SECRET));
    assert!(!rendered.contains("bad-refresh-token"));
    assert!(matches!(oauth.refresh("").await, Err(Error::Config(_))));
}

#[tokio::test]
async fn uploads_audio_as_multipart_with_the_official_token() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/tracks"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({
            "id": 99, "kind": "track", "title": "Demo", "duration": 0
        })))
        .expect(1)
        .mount(&server)
        .await;
    let client =
        OfficialClient::with_upload_url(format!("{}/tracks", server.uri()), ACCESS_TOKEN).unwrap();
    assert!(!format!("{client:?}").contains(ACCESS_TOKEN));
    let upload = UploadTrack::new("Demo", "demo.mp3", b"pretend-mp3-data".to_vec())
        .artist("The Artist")
        .description("A test")
        .genre("Ambient")
        .tag_list("test demo")
        .sharing("private")
        .content_type("audio/mpeg");
    assert!(!format!("{upload:?}").contains("pretend-mp3-data"));
    let response = client.upload_track(&upload).await.unwrap();
    assert_eq!(response["id"], 99);
    server.verify().await;

    let requests = server.received_requests().await.unwrap();
    let request = &requests[0];
    assert_eq!(
        request
            .headers
            .get("authorization")
            .unwrap()
            .to_str()
            .unwrap(),
        format!("OAuth {ACCESS_TOKEN}")
    );
    let content_type = request
        .headers
        .get("content-type")
        .unwrap()
        .to_str()
        .unwrap();
    assert!(content_type.starts_with("multipart/form-data; boundary="));
    let body = String::from_utf8_lossy(&request.body);
    for expected in [
        "name=\"track[title]\"",
        "Demo",
        "name=\"track[artist]\"",
        "The Artist",
        "name=\"track[description]\"",
        "A test",
        "name=\"track[genre]\"",
        "Ambient",
        "name=\"track[tag_list]\"",
        "test demo",
        "name=\"track[sharing]\"",
        "private",
        "name=\"track[asset_data]\"; filename=\"demo.mp3\"",
        "Content-Type: audio/mpeg",
        "pretend-mp3-data",
    ] {
        assert!(
            body.contains(expected),
            "missing {expected} in multipart body"
        );
    }
}

#[tokio::test]
async fn upload_validates_local_input_and_surfaces_api_errors() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({"error": "unauthorized"})))
        .expect(1)
        .mount(&server)
        .await;
    let client =
        OfficialClient::with_upload_url(format!("{}/tracks", server.uri()), ACCESS_TOKEN).unwrap();
    assert!(matches!(
        client
            .upload_track(&UploadTrack::new(" ", "demo.mp3", b"data".to_vec()))
            .await,
        Err(Error::Config(_))
    ));
    assert!(matches!(
        client
            .upload_track(&UploadTrack::new("Demo", "demo.mp3", Vec::new()))
            .await,
        Err(Error::Config(_))
    ));
    let error = client
        .upload_track(&UploadTrack::new("Demo", "demo.mp3", b"data".to_vec()))
        .await
        .unwrap_err();
    assert!(matches!(error, Error::Api(ref error) if error.is_unauthorized()));
    assert!(OfficialClient::with_upload_url("file:///tmp/upload", ACCESS_TOKEN).is_err());
    assert!(OfficialClient::new(" ").is_err());
}
