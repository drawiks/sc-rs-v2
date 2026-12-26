use sc_rs_v2::models::Track;
use sc_rs_v2::{Comment, Playlist, PlaylistId, Resolved, StreamItem, TrackId, User, UserId};
use serde_json::json;

#[test]
fn track_accepts_unknown_fields_nulls_and_tags_in_both_forms() {
    let value = json!({
        "id": 101,
        "kind": "track",
        "title": "Drift",
        "description": null,
        "genre": "Ambient",
        "tag_list": "ambient chillout",
        "duration": 183000,
        "full_duration": 190000,
        "created_at": "2020-01-01T00:00:00Z",
        "user_id": 5,
        "user": {"id": 5, "username": "someone", "followers_count": null, "extra": 1},
        "media": {
            "transcodings": [{
                "url": "https://api-v2.soundcloud.com/media/1",
                "preset": "mp3_128",
                "duration": 183000,
                "snipped": false,
                "format": {"protocol": "progressive", "mime_type": "audio/mpeg"},
                "quality": "sq"
            }]
        },
        "publisher_metadata": {"id": 8, "contains_music": true, "artist": "A"},
        "likes_count": 2,
        "new_field_from_future": {"ignored": true}
    });
    let track: Track = serde_json::from_value(value).unwrap();
    assert_eq!(track.id, TrackId(101));
    assert_eq!(track.title, "Drift");
    assert_eq!(track.tag_list, ["ambient", "chillout"]);
    assert_eq!(track.description, None);
    assert_eq!(track.user.as_ref().unwrap().id, UserId(5));
    assert_eq!(track.user.as_ref().unwrap().followers_count, None);
    assert_eq!(track.transcodings().len(), 1);
    assert_eq!(
        track.transcodings()[0]
            .format
            .as_ref()
            .unwrap()
            .protocol
            .as_deref(),
        Some("progressive")
    );
    assert_eq!(
        track.publisher_metadata.as_ref().unwrap().artist.as_deref(),
        Some("A")
    );

    let array_tags: Track = serde_json::from_value(json!({
        "id": 102,
        "tag_list": ["one", "two"]
    }))
    .unwrap();
    assert_eq!(array_tags.tag_list, ["one", "two"]);
    assert!(array_tags.title.is_empty());
    assert!(array_tags.transcodings().is_empty());

    let no_tags: Track = serde_json::from_value(json!({"id": 103, "tag_list": null})).unwrap();
    assert!(no_tags.tag_list.is_empty());
}

#[test]
fn invalid_track_ids_are_decode_errors() {
    assert!(serde_json::from_value::<Track>(json!({"id": "oops"})).is_err());
    assert!(serde_json::from_value::<Track>(json!({"title": "no id"})).is_err());
}

#[test]
fn playlist_accepts_full_and_minimal_tracks() {
    let playlist: Playlist = serde_json::from_value(json!({
        "id": 55,
        "kind": "playlist",
        "title": "Set",
        "is_album": false,
        "track_count": 2,
        "tracks": [
            {"id": 1, "kind": "track", "title": "Full", "duration": 1000},
            {"id": 2, "kind": "track-mini"}
        ],
        "user": {"id": 7, "username": "curator"},
        "tag_list": ["a", "b"]
    }))
    .unwrap();
    assert_eq!(playlist.id, PlaylistId(55));
    assert_eq!(playlist.tracks.len(), 2);
    assert_eq!(playlist.tracks[0].title, "Full");
    assert_eq!(playlist.tracks[1].id, TrackId(2));
    assert_eq!(playlist.tracks[1].title, "");
    assert_eq!(playlist.tag_list, ["a", "b"]);
    assert!(!playlist.is_album);
}

#[test]
fn resolve_dispatches_on_kind_and_keeps_unknown_payloads() {
    let track: Resolved = serde_json::from_value(json!({
        "kind": "track", "id": 10, "title": "One"
    }))
    .unwrap();
    assert!(matches!(track, Resolved::Track(ref track) if track.id == TrackId(10)));

    let album: Resolved = serde_json::from_value(json!({
        "kind": "album", "id": 11, "title": "Album"
    }))
    .unwrap();
    assert!(matches!(album, Resolved::Playlist(ref playlist) if playlist.id == PlaylistId(11)));

    let user: Resolved = serde_json::from_value(json!({"kind": "user", "id": 12})).unwrap();
    assert!(matches!(user, Resolved::User(ref user) if user.id == UserId(12)));

    let unknown: Resolved = serde_json::from_value(json!({
        "kind": "live-event", "id": 13, "room": "main"
    }))
    .unwrap();
    assert!(matches!(unknown, Resolved::Unknown(ref value) if value["room"] == "main"));

    let malformed = serde_json::from_value::<Resolved>(json!({"kind": "track", "id": "bad"}));
    assert!(malformed.is_err());
}

#[test]
fn activity_and_identity_models_handle_partial_payloads() {
    let item: StreamItem = serde_json::from_value(json!({
        "type": "track-repost",
        "uuid": "event-1",
        "created_at": "2024-02-03T04:05:06Z",
        "user": {"id": 1, "username": "listener"},
        "track": {"id": 2, "title": "Reposted"},
        "reposted": {"caption": "listen"}
    }))
    .unwrap();
    assert_eq!(item.activity_type.as_deref(), Some("track-repost"));
    assert_eq!(item.track.unwrap().id, TrackId(2));
    assert_eq!(item.reposted.unwrap().caption.as_deref(), Some("listen"));

    let user: User = serde_json::from_value(json!({
        "id": 42, "kind": "user", "username": "name",
        "badges": {"verified": true, "pro": false},
        "creator_subscription": {"product": {"id": "artist"}},
        "web_profiles": [{"url": "https://example.test", "network": "personal"}]
    }))
    .unwrap();
    assert!(user.badges.as_ref().unwrap().verified.unwrap());
    assert_eq!(user.web_profiles.len(), 1);

    let comment: Comment = serde_json::from_value(json!({
        "id": 9, "body": "hi", "timestamp": null, "track_id": 2
    }))
    .unwrap();
    assert_eq!(comment.timestamp, None);
    assert_eq!(comment.track_id, Some(TrackId(2)));
}
