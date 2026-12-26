//! Parser for the HLS playlists returned by SoundCloud's audio transcondings.

use url::Url;

use crate::error::{Error, Result};

#[derive(Debug, Clone, PartialEq)]
pub struct HlsPlaylist {
    pub variants: Vec<HlsVariant>,
    pub media: Vec<HlsMedia>,
    pub segments: Vec<HlsSegment>,
    pub target_duration: Option<u64>,
    pub media_sequence: Option<u64>,
    pub end_list: bool,
}

impl HlsPlaylist {
    pub fn is_master(&self) -> bool {
        !self.variants.is_empty()
    }

    pub fn parse(input: &str, base_url: &Url) -> Result<Self> {
        let mut playlist = Self {
            variants: Vec::new(),
            media: Vec::new(),
            segments: Vec::new(),
            target_duration: None,
            media_sequence: None,
            end_list: false,
        };
        let mut saw_header = false;
        let mut pending_variant: Option<HlsVariantAttributes> = None;
        let mut pending_duration = None;
        let mut pending_title = None;
        let mut pending_byterange = None;
        let mut current_key = None;
        let mut current_map = None;

        for (index, raw_line) in input.lines().enumerate() {
            let line = raw_line.trim().trim_start_matches('\u{feff}');
            if line.is_empty() {
                continue;
            }
            if !saw_header {
                if line != "#EXTM3U" {
                    return Err(invalid(index, "missing #EXTM3U header"));
                }
                saw_header = true;
                continue;
            }
            if let Some(attributes) = line.strip_prefix("#EXT-X-STREAM-INF:") {
                pending_variant = Some(HlsVariantAttributes::parse(attributes));
                continue;
            }
            if let Some(value) = line.strip_prefix("#EXTINF:") {
                let (duration, title) = value.split_once(',').unwrap_or((value, ""));
                let duration = duration
                    .trim()
                    .parse::<f64>()
                    .map_err(|_| invalid(index, "invalid segment duration"))?;
                pending_duration = Some(duration);
                pending_title = (!title.is_empty()).then(|| title.to_owned());
                continue;
            }
            if let Some(value) = line.strip_prefix("#EXT-X-TARGETDURATION:") {
                playlist.target_duration = Some(parse_u64(value, index, "target duration")?);
                continue;
            }
            if let Some(value) = line.strip_prefix("#EXT-X-MEDIA-SEQUENCE:") {
                playlist.media_sequence = Some(parse_u64(value, index, "media sequence")?);
                continue;
            }
            if let Some(value) = line.strip_prefix("#EXT-X-BYTERANGE:") {
                pending_byterange = Some(value.trim().to_owned());
                continue;
            }
            if line == "#EXT-X-ENDLIST" {
                playlist.end_list = true;
                continue;
            }
            if let Some(value) = line.strip_prefix("#EXT-X-KEY:") {
                let attrs = AttributeList::parse(value);
                let method = attrs.get("METHOD").unwrap_or_default();
                if method.eq_ignore_ascii_case("NONE") {
                    current_key = None;
                } else {
                    let uri = attrs
                        .get("URI")
                        .map(|uri| resolve_uri(base_url, uri, index))
                        .transpose()?;
                    current_key = Some(HlsKey {
                        method: method.to_owned(),
                        uri,
                        iv: attrs.get("IV").map(str::to_owned),
                        key_format: attrs.get("KEYFORMAT").map(str::to_owned),
                    });
                }
                continue;
            }
            if let Some(value) = line.strip_prefix("#EXT-X-MAP:") {
                let attrs = AttributeList::parse(value);
                let uri = attrs
                    .get("URI")
                    .map(|uri| resolve_uri(base_url, uri, index))
                    .transpose()?;
                current_map = Some(HlsMap {
                    uri,
                    byterange: attrs.get("BYTERANGE").map(str::to_owned),
                });
                continue;
            }
            if let Some(value) = line.strip_prefix("#EXT-X-MEDIA:") {
                let attrs = AttributeList::parse(value);
                let uri = attrs
                    .get("URI")
                    .map(|uri| resolve_uri(base_url, uri, index))
                    .transpose()?;
                playlist.media.push(HlsMedia {
                    media_type: attrs.get("TYPE").map(str::to_owned),
                    group_id: attrs.get("GROUP-ID").map(str::to_owned),
                    name: attrs.get("NAME").map(str::to_owned),
                    language: attrs.get("LANGUAGE").map(str::to_owned),
                    uri,
                    default: attrs.get("DEFAULT").is_some_and(|value| value == "YES"),
                    autoselect: attrs.get("AUTOSELECT").is_some_and(|value| value == "YES"),
                });
                continue;
            }
            if line.starts_with('#') {
                continue;
            }

            let uri = resolve_uri(base_url, line, index)?;
            if let Some(attributes) = pending_variant.take() {
                playlist.variants.push(attributes.into_variant(uri, index)?);
            } else if let Some(duration) = pending_duration.take() {
                playlist.segments.push(HlsSegment {
                    uri,
                    duration,
                    title: pending_title.take(),
                    key: current_key.clone(),
                    map: current_map.clone(),
                    byterange: pending_byterange.take(),
                });
            } else {
                return Err(invalid(
                    index,
                    "URI is not preceded by a segment or variant tag",
                ));
            }
        }
        if !saw_header {
            return Err(Error::Media("empty HLS playlist".into()));
        }
        Ok(playlist)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HlsVariant {
    pub uri: Url,
    pub bandwidth: Option<u64>,
    pub average_bandwidth: Option<u64>,
    pub codecs: Option<String>,
    pub resolution: Option<(u32, u32)>,
    pub audio: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HlsMedia {
    pub media_type: Option<String>,
    pub group_id: Option<String>,
    pub name: Option<String>,
    pub language: Option<String>,
    pub uri: Option<Url>,
    pub default: bool,
    pub autoselect: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HlsSegment {
    pub uri: Url,
    pub duration: f64,
    pub title: Option<String>,
    pub key: Option<HlsKey>,
    pub map: Option<HlsMap>,
    pub byterange: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HlsKey {
    pub method: String,
    pub uri: Option<Url>,
    pub iv: Option<String>,
    pub key_format: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HlsMap {
    pub uri: Option<Url>,
    pub byterange: Option<String>,
}

struct HlsVariantAttributes {
    bandwidth: Option<u64>,
    average_bandwidth: Option<u64>,
    codecs: Option<String>,
    resolution: Option<(u32, u32)>,
    audio: Option<String>,
}

impl HlsVariantAttributes {
    fn parse(input: &str) -> Self {
        let attrs = AttributeList::parse(input);
        let resolution = attrs.get("RESOLUTION").and_then(|value| {
            let (width, height) = value.split_once('x')?;
            Some((width.parse().ok()?, height.parse().ok()?))
        });
        Self {
            bandwidth: attrs.get("BANDWIDTH").and_then(|value| value.parse().ok()),
            average_bandwidth: attrs
                .get("AVERAGE-BANDWIDTH")
                .and_then(|value| value.parse().ok()),
            codecs: attrs.get("CODECS").map(str::to_owned),
            resolution,
            audio: attrs.get("AUDIO").map(str::to_owned),
        }
    }

    fn into_variant(self, uri: Url, line: usize) -> Result<HlsVariant> {
        if self.bandwidth.is_none() {
            return Err(invalid(line, "variant is missing BANDWIDTH"));
        }
        Ok(HlsVariant {
            uri,
            bandwidth: self.bandwidth,
            average_bandwidth: self.average_bandwidth,
            codecs: self.codecs,
            resolution: self.resolution,
            audio: self.audio,
        })
    }
}

struct AttributeList(Vec<(String, String)>);

impl AttributeList {
    fn parse(input: &str) -> Self {
        let mut values = Vec::new();
        let mut start = 0;
        let mut quoted = false;
        let bytes = input.as_bytes();
        let mut index = 0;
        while index <= bytes.len() {
            if index == bytes.len() || (bytes[index] == b',' && !quoted) {
                let part = input[start..index].trim();
                if let Some((key, value)) = part.split_once('=') {
                    let value = value.trim().trim_matches('"');
                    values.push((key.trim().to_owned(), value.to_owned()));
                }
                start = index + 1;
            } else if bytes[index] == b'"' {
                quoted = !quoted;
            }
            index += 1;
        }
        Self(values)
    }

    fn get(&self, key: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(key))
            .map(|(_, value)| value.as_str())
    }
}

fn resolve_uri(base_url: &Url, raw: &str, line: usize) -> Result<Url> {
    let url = base_url
        .join(raw.trim())
        .map_err(|_| invalid(line, "invalid playlist URI"))?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(invalid(
            line,
            "playlist URI must use http(s) without credentials",
        ));
    }
    Ok(url)
}

fn parse_u64(input: &str, line: usize, name: &str) -> Result<u64> {
    input
        .trim()
        .parse()
        .map_err(|_| invalid(line, &format!("invalid {name}")))
}

fn invalid(line: usize, message: &str) -> Error {
    Error::Media(format!(
        "invalid HLS playlist at line {}: {message}",
        line + 1
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> Url {
        Url::parse("https://cf-hls-media.example/signed/playlist.m3u8?token=abc").unwrap()
    }

    #[test]
    fn parses_media_playlist_with_keys_and_maps() {
        let manifest = "\
#EXTM3U
#EXT-X-VERSION:7
#EXT-X-TARGETDURATION:10
#EXT-X-MEDIA-SEQUENCE:42
#EXT-X-MAP:URI=\"init.mp4\",BYTERANGE=\"720@0\"
#EXT-X-KEY:METHOD=AES-128,URI=\"key.bin\",IV=0x00000000000000000000000000000001
#EXTINF:9.98,first
seg-42.m4s
#EXTINF:10.0,
https://cdn.example/absolute/seg-43.m4s?token=def
#EXT-X-KEY:METHOD=NONE
#EXTINF:5.5,
seg-44.m4s
#EXT-X-ENDLIST
";
        let playlist = HlsPlaylist::parse(manifest, &base()).unwrap();
        assert!(!playlist.is_master());
        assert_eq!(playlist.target_duration, Some(10));
        assert_eq!(playlist.media_sequence, Some(42));
        assert!(playlist.end_list);
        assert_eq!(playlist.segments.len(), 3);
        assert_eq!(playlist.segments[0].title.as_deref(), Some("first"));
        assert_eq!(
            playlist.segments[0].uri.as_str(),
            "https://cf-hls-media.example/signed/seg-42.m4s"
        );
        let key = playlist.segments[0].key.as_ref().unwrap();
        assert_eq!(key.method, "AES-128");
        assert_eq!(
            key.uri.as_ref().unwrap().as_str(),
            "https://cf-hls-media.example/signed/key.bin"
        );
        assert_eq!(
            key.iv.as_deref(),
            Some("0x00000000000000000000000000000001")
        );
        let map = playlist.segments[0].map.as_ref().unwrap();
        assert_eq!(map.byterange.as_deref(), Some("720@0"));
        assert!(playlist.segments[2].key.is_none());
    }

    #[test]
    fn parses_master_playlist_variants_and_renditions() {
        let manifest = "\
#EXTM3U
#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"audio\",NAME=\"English\",LANGUAGE=\"en\",AUTOSELECT=YES,DEFAULT=YES,URI=\"audio/en.m3u8\"
#EXT-X-STREAM-INF:BANDWIDTH=256000,AVERAGE-BANDWIDTH=192000,CODECS=\"mp4a.40.2,mp4a.40.5\",AUDIO=\"audio\"
high.m3u8
#EXT-X-STREAM-INF:BANDWIDTH=128000,RESOLUTION=0x0
low.m3u8
";
        let playlist = HlsPlaylist::parse(manifest, &base()).unwrap();
        assert!(playlist.is_master());
        assert_eq!(playlist.media.len(), 1);
        assert!(playlist.media[0].default);
        assert_eq!(playlist.media[0].language.as_deref(), Some("en"));
        assert_eq!(
            playlist.media[0].uri.as_ref().unwrap().as_str(),
            "https://cf-hls-media.example/signed/audio/en.m3u8"
        );
        assert_eq!(playlist.variants.len(), 2);
        assert_eq!(playlist.variants[0].average_bandwidth, Some(192_000));
        assert_eq!(
            playlist.variants[0].codecs.as_deref(),
            Some("mp4a.40.2,mp4a.40.5")
        );
        assert_eq!(playlist.variants[0].audio.as_deref(), Some("audio"));
        assert_eq!(
            playlist.variants[1].uri.as_str(),
            "https://cf-hls-media.example/signed/low.m3u8"
        );
    }

    #[test]
    fn rejects_malformed_manifests_and_unsafe_uris() {
        let base = base();
        assert!(HlsPlaylist::parse("", &base).is_err());
        assert!(HlsPlaylist::parse("not a playlist", &base).is_err());
        assert!(HlsPlaylist::parse("#EXTM3U\n#EXTINF:oops,\nseg.ts", &base).is_err());
        assert!(HlsPlaylist::parse("#EXTM3U\nseg.ts", &base).is_err());
        assert!(HlsPlaylist::parse("#EXTM3U\n#EXTINF:1,\nfile:///etc/passwd", &base).is_err());
        assert!(
            HlsPlaylist::parse(
                "#EXTM3U\n#EXT-X-STREAM-INF:CODECS=\"mp4a\"\nlow.m3u8",
                &base
            )
            .is_err()
        );
    }
}
