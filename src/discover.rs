use std::time::Duration;

use reqwest::header::{ACCEPT, USER_AGENT};
use reqwest::{StatusCode, Url};

use crate::auth::{DiscoveryConfig, SecretString};
use crate::error::{Error, Result};

const BROWSER_USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const MAX_PAGE_BYTES: usize = 2 * 1024 * 1024;
const MAX_ASSET_BYTES: usize = 12 * 1024 * 1024;
const MAX_REDIRECTS: usize = 6;

pub(crate) async fn discover_client_id(
    http: &reqwest::Client,
    config: &DiscoveryConfig,
    timeout: Duration,
) -> Result<SecretString> {
    let (page_url, page) = fetch_public(http, config.page_url.clone(), timeout, MAX_PAGE_BYTES)
        .await
        .map_err(|error| Error::Discovery(error.to_string()))?;
    let page = String::from_utf8_lossy(&page);
    let mut scripts = script_urls(&page, &page_url);
    scripts.truncate(config.max_assets);
    scripts.reverse();

    for script_url in scripts {
        let Ok((_, script)) = fetch_public(http, script_url, timeout, MAX_ASSET_BYTES).await else {
            continue;
        };
        let script = String::from_utf8_lossy(&script);
        if let Some(client_id) = extract_client_id(&script) {
            return Ok(SecretString::new(client_id));
        }
    }

    Err(Error::Discovery(
        "client_id was not found in the referenced scripts".into(),
    ))
}

async fn fetch_public(
    http: &reqwest::Client,
    mut url: Url,
    timeout: Duration,
    max_bytes: usize,
) -> std::result::Result<(Url, Vec<u8>), String> {
    for _ in 0..=MAX_REDIRECTS {
        let response = http
            .get(url.clone())
            .header(USER_AGENT, BROWSER_USER_AGENT)
            .header(ACCEPT, "text/html,application/javascript,*/*;q=0.8")
            .timeout(timeout)
            .send()
            .await
            .map_err(|error| error.without_url().to_string())?;
        let status = response.status();
        if status.is_redirection() {
            let location = response
                .headers()
                .get("location")
                .and_then(|value| value.to_str().ok())
                .ok_or_else(|| "redirect without a Location header".to_owned())?;
            let next = url
                .join(location)
                .map_err(|_| "invalid redirect URL".to_owned())?;
            if !matches!(next.scheme(), "http" | "https") {
                return Err("redirect to an unsupported scheme".into());
            }
            url = next;
            continue;
        }
        if status != StatusCode::OK {
            return Err(format!("public page returned HTTP {}", status.as_u16()));
        }
        if response
            .content_length()
            .is_some_and(|len| len > max_bytes as u64)
        {
            return Err("public page is too large".into());
        }
        let body = response
            .bytes()
            .await
            .map_err(|error| error.without_url().to_string())?;
        if body.len() > max_bytes {
            return Err("public page is too large".into());
        }
        return Ok((url, body.to_vec()));
    }
    Err("too many redirects".into())
}

pub(crate) fn script_urls(html: &str, base: &Url) -> Vec<Url> {
    let lower = html.to_ascii_lowercase();
    let mut urls = Vec::new();
    let mut offset = 0;

    while let Some(relative) = lower[offset..].find("<script") {
        let start = offset + relative;
        let Some(end) = find_tag_end(html, start + "<script".len()) else {
            break;
        };
        if let Some(src) = script_src(&html[start..=end]) {
            let src = src.trim();
            if !src.is_empty()
                && !src.starts_with("data:")
                && let Ok(url) = base.join(src)
                && matches!(url.scheme(), "http" | "https")
                && !urls.contains(&url)
            {
                urls.push(url);
            }
        }
        offset = end + 1;
    }
    urls
}

fn find_tag_end(html: &str, start: usize) -> Option<usize> {
    let mut quote = None;
    for (index, ch) in html[start..].char_indices() {
        match (quote, ch) {
            (None, '"' | '\'') => quote = Some(ch),
            (Some(active), current) if active == current => quote = None,
            (None, '>') => return Some(start + index),
            _ => {}
        }
    }
    None
}

fn script_src(tag: &str) -> Option<String> {
    let bytes = tag.as_bytes();
    let mut index = "<script".len();
    while index < bytes.len() {
        while index < bytes.len() && (bytes[index].is_ascii_whitespace() || bytes[index] == b'/') {
            index += 1;
        }
        let name_start = index;
        while index < bytes.len()
            && (bytes[index].is_ascii_alphanumeric() || matches!(bytes[index], b'-' | b'_' | b':'))
        {
            index += 1;
        }
        if name_start == index {
            index += 1;
            continue;
        }
        let name = &tag[name_start..index];
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        if index >= bytes.len() || bytes[index] != b'=' {
            continue;
        }
        index += 1;
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        if index >= bytes.len() {
            break;
        }
        let value = if matches!(bytes[index], b'"' | b'\'') {
            let quote = bytes[index];
            index += 1;
            let value_start = index;
            while index < bytes.len() && bytes[index] != quote {
                index += 1;
            }
            let value = &tag[value_start..index];
            index = (index + 1).min(bytes.len());
            value
        } else {
            let value_start = index;
            while index < bytes.len() && !bytes[index].is_ascii_whitespace() && bytes[index] != b'>'
            {
                index += 1;
            }
            &tag[value_start..index]
        };
        if name.eq_ignore_ascii_case("src") {
            return Some(value.to_owned());
        }
    }
    None
}

pub(crate) fn extract_client_id(script: &str) -> Option<String> {
    for (index, _) in script.match_indices("client_id") {
        if index > 0 {
            let previous = script[..index].chars().next_back()?;
            if previous.is_ascii_alphanumeric() || matches!(previous, '_' | '$') {
                continue;
            }
        }
        let mut rest = &script[index + "client_id".len()..];
        rest = rest.trim_start();
        rest = rest
            .strip_prefix('"')
            .or_else(|| rest.strip_prefix('\''))
            .unwrap_or(rest);
        rest = rest.trim_start();
        let Some(stripped) = rest.strip_prefix(':') else {
            continue;
        };
        rest = stripped.trim_start();
        let quote = rest.chars().next()?;
        if !matches!(quote, '"' | '\'') {
            continue;
        }
        rest = &rest[quote.len_utf8()..];
        let end = rest.find(quote)?;
        let candidate = &rest[..end];
        if candidate.len() == 32 && candidate.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
            return Some(candidate.to_owned());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLIENT_ID: &str = "0123456789abcdefABCDEF0123456789";

    #[test]
    fn extracts_literal() {
        let script = format!("var config={{client_id:\"{CLIENT_ID}\",env:\"prod\"}};");
        assert_eq!(extract_client_id(&script).as_deref(), Some(CLIENT_ID));
    }

    #[test]
    fn extracts_quoted_key_literal() {
        let script = format!("{{\"client_id\":\"{CLIENT_ID}\"}}");
        assert_eq!(extract_client_id(&script).as_deref(), Some(CLIENT_ID));
    }

    #[test]
    fn extracts_single_quoted_literal_after_noise() {
        let script = format!("some_client_id:'bad'; client_id : '{CLIENT_ID}'");
        assert_eq!(extract_client_id(&script).as_deref(), Some(CLIENT_ID));
    }

    #[test]
    fn rejects_wrong_length_and_characters() {
        assert!(extract_client_id("client_id:\"abc\"").is_none());
        assert!(extract_client_id(&format!("client_id:\"{}-{CLIENT_ID}\"", "x")).is_none());
        assert!(extract_client_id(&format!("client_id:\"{}!\"", &CLIENT_ID[..31])).is_none());
    }

    #[test]
    fn finds_scripts_and_resolves_relative_urls() {
        let base = Url::parse("https://soundcloud.com/").unwrap();
        let html = r#"
            <script src="https://a-v2.sndcdn.com/assets/app.js"></script>
            <SCRIPT type="text/javascript" data-x=">" src='/assets/extra.js?x=1&amp;y=2'></SCRIPT>
            <script src=//cdn.example/player.js></script>
            <script>var inline = "client_id";</script>
        "#;
        let urls = script_urls(html, &base);
        assert_eq!(urls.len(), 3);
        assert_eq!(urls[0].as_str(), "https://a-v2.sndcdn.com/assets/app.js");
        assert_eq!(
            urls[1].as_str(),
            "https://soundcloud.com/assets/extra.js?x=1&amp;y=2"
        );
        assert_eq!(urls[2].as_str(), "https://cdn.example/player.js");
    }
}
