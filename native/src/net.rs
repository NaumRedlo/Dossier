use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use reqwest::blocking::Client;

pub const REPLAY_LIMIT: u64 = 32 * 1024 * 1024;

pub const JSON_LIMIT: u64 = 16 * 1024 * 1024;
pub const IMAGE_LIMIT: u64 = 12 * 1024 * 1024;
pub const VIDEO_LIMIT: u64 = 2 * 1024 * 1024 * 1024;
const TOO_LARGE: &str = "the response is too large";
const BAD_SERVER: &str = "a secure server address is required";

// Check the address at the point of use as well as when loading settings.
// Never silently send credentials for a misconfigured server to another origin.
pub fn server(address: &str) -> Result<reqwest::Url, String> {
    let url = clean_url(address).ok_or(BAD_SERVER)?;
    let local = cfg!(any(test, debug_assertions))
        && url.scheme() == "http" && matches!(url.host_str(), Some("127.0.0.1" | "[::1]" | "localhost"));
    if !(url.scheme() == "https" || local) || url.query().is_some() || url.fragment().is_some() {
        return Err(BAD_SERVER.into());
    }
    Ok(url)
}

pub fn clean_url(address: &str) -> Option<reqwest::Url> {
    if address.bytes().any(|b| b.is_ascii_control() || matches!(b, b' ' | b'\\')) {
        return None;
    }
    let authority = address.split_once("://")?.1.split(['/', '?', '#']).next()?;
    if authority.is_empty() || authority.contains('@') { return None; }
    let url = reqwest::Url::parse(address).ok()?;
    (url.host().is_some() && url.username().is_empty() && url.password().is_none()).then_some(url)
}

pub fn segment(raw: &str) -> Result<String, String> {
    if matches!(raw, "" | "." | "..") {
        return Err("invalid URL segment".into());
    }
    use std::fmt::Write;
    let mut result = String::with_capacity(raw.len());
    for byte in raw.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            result.push(char::from(byte));
        } else {
            let _ = write!(result, "%{byte:02X}");
        }
    }
    Ok(result)
}

/// Initial URLs are validated by the caller. Re-run the same policy for
/// every Location header, including the final CDN hop.
pub fn redirects(allowed: fn(&reqwest::Url) -> bool) -> reqwest::redirect::Policy {
    reqwest::redirect::Policy::custom(move |hop| {
        if hop.previous().len() >= 5 || !allowed(hop.url()) {
            hop.error("redirect target not permitted")
        } else {
            hop.follow()
        }
    })
}

pub fn limited(reader: impl std::io::Read, max: u64) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let mut bytes = Vec::new();
    reader.take(max.saturating_add(1)).read_to_end(&mut bytes).map_err(|why| why.to_string())?;
    if bytes.len() as u64 > max { return Err(TOO_LARGE.into()); }
    Ok(bytes)
}

pub fn body(reply: reqwest::blocking::Response, max: u64) -> Result<Vec<u8>, String> {
    if reply.content_length().is_some_and(|size| size > max) {
        return Err(TOO_LARGE.into());
    }
    limited(reply, max)
}

pub fn text(reply: reqwest::blocking::Response, max: u64) -> Result<String, String> {
    String::from_utf8(body(reply, max)?).map_err(|_| "invalid UTF-8".into())
}

pub fn json<T: serde::de::DeserializeOwned>(reply: reqwest::blocking::Response) -> Result<T, String> {
    serde_json::from_slice(&body(reply, JSON_LIMIT)?).map_err(|e| e.to_string())
}

const KEEP_ALIVE: Duration = Duration::from_secs(30);
const IDLE_KEPT: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Kind {
    connect: u64,
    total: u64,
    agent: String,
    accept: Option<String>,
}

fn kept() -> &'static Mutex<HashMap<Kind, Client>> {
    static KEPT: OnceLock<Mutex<HashMap<Kind, Client>>> = OnceLock::new();
    KEPT.get_or_init(Mutex::default)
}

pub fn client(connect: u64, total: u64, agent: &str, accept: Option<&str>) -> Result<Client, String> {
    let kind = Kind { connect, total, agent: agent.to_owned(), accept: accept.map(str::to_owned) };
    let mut all = kept().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(found) = all.get(&kind) {
        return Ok(found.clone());
    }
    let mut builder = Client::builder()
        .connect_timeout(Duration::from_secs(connect))
        .timeout(Duration::from_secs(total))
        .tcp_keepalive(KEEP_ALIVE)
        .pool_idle_timeout(IDLE_KEPT)
        .user_agent(agent);
    if let Some(accept) = accept.and_then(|accept| reqwest::header::HeaderValue::from_str(accept).ok()) {
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert(reqwest::header::ACCEPT, accept);
        builder = builder.default_headers(headers);
    }
    let made = builder.build().map_err(|e| e.to_string())?;
    all.insert(kind, made.clone());
    Ok(made)
}

#[cfg(test)]
fn is_kept(connect: u64, total: u64, agent: &str, accept: Option<&str>) -> bool {
    let kind = Kind { connect, total, agent: agent.to_owned(), accept: accept.map(str::to_owned) };
    kept().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).contains_key(&kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_development_loopback_may_use_plain_http() {
        for url in ["http://localhost", "http://127.0.0.1:8080", "http://[::1]:8000", "https://example.net/sub"] {
            assert!(server(url).is_ok(), "{url}");
        }
        for url in ["http://localhost.example", "http://127.0.0.1@other.net", "http://[::2]", "http://192.168.1.1",
                    "https://a@b", "https://@b", "https://host?q=x", "https://example#frag", "ws://localhost", "https:\\evil"] {
            assert!(server(url).is_err(), "{url}");
        }
    }

    #[test]
    fn streamed_limits_check_actual_bytes_even_for_chunked_responses() {
        let mut input = &b"unexpected"[..];
        assert_eq!(limited(&mut input, 3).unwrap_err(), TOO_LARGE);
        assert_eq!(input, b"pected");
        assert_eq!(limited(input, 6).unwrap(), b"pected");
    }

    #[test]
    fn a_path_parameter_cannot_select_another_resource() {
        assert_eq!(segment("a/b?# %ю").unwrap(), "a%2Fb%3F%23%20%25%D1%8E");
        for bad in ["", ".", ".."] { assert!(segment(bad).is_err()); }
    }

    #[test]
    fn one_kind_of_client_is_built_once_and_another_kind_is_built_apart() {
        assert!(!is_kept(3, 4_001, "net-test/1", None));
        client(3, 4_001, "net-test/1", None).expect("a client");
        assert!(is_kept(3, 4_001, "net-test/1", None));
        client(3, 4_001, "net-test/1", None).expect("the same client again");
        assert!(!is_kept(3, 4_002, "net-test/1", None), "another total patience is another client");
        assert!(!is_kept(3, 4_001, "net-test/1", Some("text/html")), "another header is another client");
        client(3, 4_001, "net-test/1", Some("text/html")).expect("a client with a header");
        assert!(is_kept(3, 4_001, "net-test/1", Some("text/html")));
    }

    #[test]
    fn a_header_that_cannot_be_sent_does_not_stop_the_client() {
        client(3, 4_003, "net-test/2", Some("bad\nheader")).expect("a client without the header");
    }
}
