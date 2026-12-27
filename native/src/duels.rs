use std::collections::BTreeSet;
use std::net::TcpStream;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tungstenite::client::IntoClientRequest;
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Message, WebSocket};

use crate::witness::Cursor;

const HEARTBEAT: Duration = Duration::from_secs(5);
const POLL: Duration = Duration::from_millis(100);
const FIRST_RETRY: Duration = Duration::from_secs(1);
const LONGEST_RETRY: Duration = Duration::from_secs(30);
const BUSY_RETRY: Duration = Duration::from_secs(3);
const CONNECT_PATIENCE: Duration = Duration::from_secs(5);
const WRITE_PATIENCE: Duration = Duration::from_secs(5);
const SILENCE: Duration = if cfg!(test) { Duration::from_secs(1) } else { Duration::from_secs(15) };

impl std::fmt::Debug for Account {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Account").field("token", &"[redacted]").finish_non_exhaustive()
    }
}

#[derive(Clone)]
pub struct Account {
    pub server: String,
    pub token: String,
    pub device: String,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Participant {
    pub player: i64,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub osu_user_id: i64,
    #[serde(default)]
    pub side: Option<String>,
    #[serde(default)]
    pub invited: bool,
    #[serde(default)]
    pub accepted: bool,
    #[serde(default)]
    pub connection: String,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Record {
    #[serde(default)]
    pub rating: Option<i64>,
    #[serde(default)]
    pub rd: Option<i64>,
    #[serde(default)]
    pub won: u32,
    #[serde(default)]
    pub lost: u32,
    #[serde(default)]
    pub cover: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Meeting {
    #[serde(default)]
    pub players: std::collections::BTreeMap<String, Record>,
    #[serde(default)]
    pub between: std::collections::BTreeMap<String, u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Projection {
    #[serde(default)]
    pub before: i64,
    #[serde(default)]
    pub after: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Wins {
    #[serde(default, rename = "A")]
    pub a: u32,
    #[serde(default, rename = "B")]
    pub b: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Deadline {
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub at: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Entry {
    pub slot: String,
    pub beatmap_id: i64,
    #[serde(default)]
    pub mods: Vec<String>,
    #[serde(default)]
    pub banned_by: Option<i64>,
    #[serde(default)]
    pub used: bool,
    #[serde(default)]
    pub stars: Option<f32>,
    #[serde(default)]
    pub review: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub artist: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub mapper: Option<String>,
    #[serde(default)]
    pub beatmapset_id: Option<i64>,
    #[serde(default)]
    pub song_seconds: Option<f32>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Played {
    pub score: i64,
    #[serde(default)]
    pub accuracy: Option<f32>,
    #[serde(default)]
    pub combo: Option<i64>,
    #[serde(default)]
    pub misses: Option<u32>,
    #[serde(default)]
    pub mods: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct PoolView {
    #[serde(default)]
    pub manifest: String,
    #[serde(default)]
    pub entries: Vec<Entry>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Room {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub match_id: Option<i64>,
    #[serde(default)]
    pub password: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Turn {
    #[serde(default)]
    pub turn: u32,
    #[serde(rename = "type")]
    pub kind: String,
    pub slot: String,
    #[serde(default)]
    pub by: Option<i64>,
    #[serde(default)]
    pub automatic: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Round {
    pub ordinal: u32,
    pub slot: String,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub winner: Option<i64>,
    #[serde(default)]
    pub ties: u32,
    #[serde(default)]
    pub picked_by: Option<i64>,
    #[serde(default)]
    pub scores: std::collections::BTreeMap<String, Played>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Bonus {
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub consents: Vec<i64>,
    #[serde(default)]
    pub winner: Option<i64>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Client {
    #[default]
    Stable,
    Lazer,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Duel {
    #[serde(default)]
    pub client: Client,
    #[serde(default)]
    pub viewer: Option<i64>,
    pub id: String,
    #[serde(default)]
    pub mode: String,
    pub state: String,
    pub version: u32,
    #[serde(default)]
    pub participants: Vec<Participant>,
    #[serde(default)]
    pub wins: Wins,
    #[serde(default)]
    pub winner: Option<i64>,
    #[serde(default)]
    pub outcome: Option<String>,
    #[serde(default)]
    pub deadlines: Vec<Deadline>,
    #[serde(default)]
    pub actions: Vec<String>,
    #[serde(default)]
    pub pool: Option<PoolView>,
    #[serde(default)]
    pub room: Option<Room>,
    #[serde(default)]
    pub draft: Vec<Turn>,
    #[serde(default)]
    pub rounds: Vec<Round>,
    #[serde(default)]
    pub bonus: Option<Bonus>,
    #[serde(default)]
    pub rating: Option<Projection>,
    #[serde(default)]
    pub meeting: Option<Meeting>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Notice {
    pub id: i64,
    pub duel: String,
    #[serde(default)]
    pub sequence: u32,
    #[serde(default)]
    pub payload: Value,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Failure {
    Network(String),
    Unreadable(String),
    Refused { code: String, message: String, retryable: bool, duel: Option<Box<Duel>> },
    Status(u16),
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Failure::Network(said) => write!(f, "{said}"),
            Failure::Unreadable(said) => write!(f, "unreadable answer: {said}"),
            Failure::Refused { code, message, .. } => write!(f, "{}", if message.is_empty() { code } else { message }),
            Failure::Status(code) => write!(f, "{code}"),
        }
    }
}

pub fn key() -> String {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_nanos());
    format!("dossier-{:x}-{:x}-{:x}", nanos, std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed))
}

#[test]
fn a_refusal_without_a_message_still_explains_the_error() {
    assert_eq!(refused(403, r#"{"error":"NOT_LINKED"}"#).to_string(), "NOT_LINKED");
}

fn refused(code: u16, body: &str) -> Failure {
    #[derive(Deserialize)]
    struct Said {
        #[serde(default)]
        error: String,
        #[serde(default)]
        message: String,
        #[serde(default)]
        retryable: bool,
        #[serde(default)]
        duel: Option<Value>,
    }
    match serde_json::from_str::<Said>(body) {
        Ok(said) if !said.error.is_empty() => Failure::Refused { code: said.error, message: said.message, retryable: said.retryable, duel: said.duel.and_then(|duel| serde_json::from_value::<Duel>(duel).ok()).map(Box::new) },
        _ => Failure::Status(code),
    }
}

pub(crate) fn call<T: serde::de::DeserializeOwned>(account: &Account, method: reqwest::Method, path: &str, body: Option<Value>, operation: Option<&str>) -> Result<T, Failure> {
    call_within(account, method, path, body, operation, None)
}

pub(crate) fn call_within<T: serde::de::DeserializeOwned>(account: &Account, method: reqwest::Method, path: &str, body: Option<Value>, operation: Option<&str>, patience: Option<std::time::Duration>) -> Result<T, Failure> {
    call_timed(account, method, path, body, operation, patience).map(|(value, _, _)| value)
}

fn call_timed<T: serde::de::DeserializeOwned>(account: &Account, method: reqwest::Method, path: &str, body: Option<Value>, operation: Option<&str>, patience: Option<std::time::Duration>) -> Result<(T, Option<i64>, i64), Failure> {
    crate::net::server(&account.server).map_err(Failure::Network)?;
    let client = crate::bot::client().map_err(|why| Failure::Network(why.to_string()))?;
    let mut request = client
        .request(method, format!("{}{path}", account.server))
        .bearer_auth(&account.token)
        .header("X-Render-Worker", crate::bot::worker(&account.device));
    if let Some(operation) = operation {
        request = request.header("Idempotency-Key", operation);
    }
    if let Some(patience) = patience {
        request = request.timeout(patience);
    }
    if let Some(body) = body {
        request = request.json(&body);
    }
    let before = crate::clock::now_millis();
    let response = request.send().map_err(|why| Failure::Network(why.to_string()))?;
    let after = crate::clock::now_millis();
    let local_ms = before + (after - before) / 2;
    let header_ms = response
        .headers()
        .get(reqwest::header::DATE)
        .and_then(|value| value.to_str().ok())
        .and_then(crate::clock::parse_http_date_millis);
    let code = response.status().as_u16();
    let text = crate::net::text(response, crate::net::JSON_LIMIT).map_err(Failure::Network)?;
    if !(200..300).contains(&code) {
        return Err(refused(code, &text));
    }
    let parsed = serde_json::from_str(&text).map_err(|why| Failure::Unreadable(why.to_string()))?;
    Ok((parsed, header_ms, local_ms))
}

pub fn invite(account: &Account, opponent: i64, client: Client, operation: &str) -> Result<Duel, Failure> {
    call(account, reqwest::Method::POST, "/render/duels/invitations", Some(json!({ "opponent_id": opponent, "client": client })), Some(operation))
}

fn parameter(value: &str) -> Result<String, Failure> {
    crate::net::segment(value).map_err(Failure::Network)
}

pub fn act(account: &Account, duel: &str, action: &str, body: Value, version: Option<u32>, operation: &str) -> Result<Duel, Failure> {
    let mut body = body;
    if let (Some(version), Some(map)) = (version, body.as_object_mut()) {
        map.insert("expected_version".into(), json!(version));
    }
    call(account, reqwest::Method::POST, &format!("/render/duels/{}/{}", parameter(duel)?, parameter(action)?), Some(body), Some(operation))
}

pub fn feedback(account: &Account, duel: &str, body: Value) -> Result<(), Failure> {
    call::<Value>(account, reqwest::Method::POST, &format!("/render/duels/{}/feedback", parameter(duel)?), Some(body), Some(&key())).map(|_| ())
}

pub fn read(account: &Account, duel: &str) -> Result<Duel, Failure> {
    call(account, reqwest::Method::GET, &format!("/render/duels/{}", parameter(duel)?), None, None)
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Queue {
    #[serde(default)]
    pub client: Client,
    pub since: String,
    pub status: String,
    #[serde(skip)]
    pub server_clock: Option<(i64, i64)>,
}

impl Queue {
    pub fn since_unix(&self) -> Option<i64> {
        (self.status == "waiting").then(|| crate::clock::parse_rfc3339_seconds(&self.since)).flatten()
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Mine {
    #[serde(default)]
    pub supported_clients: Vec<Client>,
    #[serde(default)]
    pub duels: Vec<Duel>,
    #[serde(default)]
    pub queue: Option<Queue>,
    #[serde(default)]
    pub server_time: Option<String>,
    #[serde(skip)]
    pub server_clock: Option<(i64, i64)>,
}

fn stamp_mine((mut mine, header_ms, local_ms): (Mine, Option<i64>, i64)) -> Mine {
    let server_clock = mine
        .server_time
        .as_deref()
        .and_then(crate::clock::parse_rfc3339_millis)
        .or(header_ms)
        .map(|server_ms| (server_ms, local_ms));
    mine.server_clock = server_clock;
    if let Some(queue) = mine.queue.as_mut() {
        queue.server_clock = server_clock;
    }
    mine
}

pub fn mine(account: &Account) -> Result<Mine, Failure> {
    call_timed(account, reqwest::Method::GET, "/render/duels", None, None, None).map(stamp_mine)
}

pub fn queue(account: &Account, enter: bool, client: Client, operation: &str) -> Result<Mine, Failure> {
    call_timed(account, if enter { reqwest::Method::POST } else { reqwest::Method::DELETE }, "/render/duels/queue", enter.then(|| json!({ "client": client })), Some(operation), None).map(stamp_mine)
}

pub fn notices(account: &Account) -> Result<Vec<Notice>, Failure> {
    #[derive(Deserialize)]
    struct Listed {
        #[serde(default)]
        notifications: Vec<Notice>,
    }
    call::<Listed>(account, reqwest::Method::GET, "/render/duels/notifications", None, None).map(|listed| listed.notifications)
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Standing {
    #[serde(default)]
    pub calibrating: bool,
    #[serde(default)]
    pub played: u32,
    #[serde(default)]
    pub needed: u32,
    #[serde(default)]
    pub rating: Option<i64>,
    #[serde(default)]
    pub rd: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Me {
    #[serde(default)]
    pub player: Option<i64>,
    #[serde(default)]
    pub rating: Standing,
    #[serde(default)]
    pub observations: u32,
    #[serde(default)]
    pub won: u32,
    #[serde(default)]
    pub lost: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Change {
    pub before: i64,
    pub after: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Seat {
    #[serde(default)]
    pub change: Option<Change>,
    #[serde(default)]
    pub player: i64,
    #[serde(default)]
    pub side: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub present: Option<bool>,
    #[serde(default, alias = "osu_user_id")]
    pub osu_id: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Running {
    #[serde(default)]
    pub client: Option<Client>,
    #[serde(default)]
    pub cover_set: Option<i64>,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub mode: String,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub wins: Wins,
    #[serde(default)]
    pub players: Vec<Seat>,
    #[serde(default)]
    pub watching: u32,
    #[serde(default)]
    pub slot: Option<String>,
    #[serde(default)]
    pub beatmap_id: Option<i64>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub stars: Option<f32>,
    #[serde(default)]
    pub song_seconds: Option<f32>,
    #[serde(default)]
    pub seconds_ago: Option<i64>,
    #[serde(default)]
    pub finished_at: Option<String>,
    #[serde(default)]
    pub winner: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Live {
    #[serde(default)]
    pub running: Vec<Running>,
    #[serde(default)]
    pub finished: Vec<Running>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct WinsBySlot {
    pub won: u32,
    pub total: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Overview {
    pub player: i64,
    pub rating: Option<i64>,
    pub points: Vec<i64>,
    pub won: u32,
    pub total: u32,
    pub slots: std::collections::BTreeMap<String, WinsBySlot>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct ArchivePage {
    #[serde(default)]
    pub overview: Option<Overview>,
    pub duels: Vec<Running>,
    pub next: Option<String>,
    #[serde(default)]
    pub limited: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct RecordedRound {
    #[serde(flatten)]
    pub round: Round,
    pub title: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct ResultSheet {
    pub duel: Option<Running>,
    pub rounds: Vec<RecordedRound>,
    #[serde(default)]
    pub pool: Vec<Entry>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ArchiveQuery {
    pub before: Option<String>,
    pub mode: Option<&'static str>,
    pub name: String,
}

pub fn archive(account: &Account, query: &ArchiveQuery) -> Result<ArchivePage, Failure> {
    let mut url = reqwest::Url::parse(&account.server).map_err(|why| Failure::Network(why.to_string()))?;
    url.set_path("/render/duels/archive");
    url.set_query(None);
    if let Some(id) = &query.before {
        url.query_pairs_mut().append_pair("before", id);
    }
    if let Some(mode) = query.mode {
        url.query_pairs_mut().append_pair("mode", mode);
    }
    if !query.name.is_empty() {
        url.query_pairs_mut().append_pair("q", &query.name);
    }
    let path = url.query().map_or_else(|| url.path().to_owned(), |pairs| format!("{}?{pairs}", url.path()));
    match call(account, reqwest::Method::GET, &path, None, None) {
        Err(Failure::Status(404)) if query.before.is_none() => live(account).map(|live| ArchivePage { duels: live.finished, limited: true, ..Default::default() }),
        result => result,
    }
}

pub fn recorded_rounds(account: &Account, id: &str) -> Result<ResultSheet, Failure> {
    match call(account, reqwest::Method::GET, &format!("/render/duels/archive/{}", parameter(id)?), None, None) {
        Err(Failure::Status(404)) => read(account, id).map(|duel| ResultSheet {
            duel: None,
            rounds: duel.rounds.into_iter().map(|round| RecordedRound { round, title: None }).collect(),
            pool: duel.pool.unwrap_or_default().entries,
        }),
        result => result,
    }
}

pub fn me(account: &Account) -> Result<Me, Failure> {
    call(account, reqwest::Method::GET, "/render/duels/profile/me", None, None)
}

pub fn live(account: &Account) -> Result<Live, Failure> {
    call(account, reqwest::Method::GET, "/render/duels/running", None, None)
}

pub fn roles(account: &Account) -> Result<Vec<String>, Failure> {
    #[derive(Deserialize)]
    struct Held {
        #[serde(default)]
        roles: Vec<String>,
    }
    call::<Held>(account, reqwest::Method::GET, "/render/duels/roles/me", None, None).map(|held| held.roles)
}

pub fn seen(account: &Account, ids: &[i64]) -> Result<Value, Failure> {
    call(account, reqwest::Method::POST, "/render/duels/notifications/seen", Some(json!({ "ids": ids })), None)
}

#[derive(Debug, Clone, PartialEq)]
pub enum Heard {
    Connected,
    Lost(String),
    Watching(String),
    Event { duel: String, sequence: u32, event: String, payload: Value, version: u32 },
    Frames { duel: String, player: i64, round: Option<u32>, frames: Vec<(i32, f32, f32, u32)> },
    Witness { duel: String, player: i64, state: Value },
    Refused { duel: String, code: String },
    Clock(i64),
}

pub fn heard_of(text: &str) -> Option<Heard> {
    let said: Value = serde_json::from_str(text).ok()?;
    let duel = said.get("duel").and_then(Value::as_str).unwrap_or_default().to_owned();
    let player = said.get("player").and_then(Value::as_i64).unwrap_or_default();
    match said.get("type")?.as_str()? {
        "watching" => Some(Heard::Watching(duel)),
        "event" => Some(Heard::Event {
            duel,
            sequence: said.get("sequence").and_then(Value::as_u64).unwrap_or_default() as u32,
            event: said.get("event").and_then(Value::as_str).unwrap_or_default().to_owned(),
            payload: said.get("payload").cloned().unwrap_or(Value::Null),
            version: said.get("version").and_then(Value::as_u64).unwrap_or_default() as u32,
        }),
        "frames" => Some(Heard::Frames {
            duel,
            player,
            round: said.get("round").and_then(Value::as_u64).map(|round| round as u32),
            frames: serde_json::from_value(said.get("frames")?.clone()).ok()?,
        }),
        "witness" => Some(Heard::Witness { duel, player, state: said.get("state").cloned().unwrap_or(Value::Null) }),
        "error" => Some(Heard::Refused { duel, code: said.get("error").and_then(Value::as_str).unwrap_or_default().to_owned() }),
        "heartbeat" => said.get("server_time").and_then(Value::as_str).and_then(crate::clock::parse_rfc3339_millis).map(Heard::Clock),
        _ => None,
    }
}

pub fn socket_address(server: &str) -> String {
    socket_at(server, "/render/duels/live")
}

pub fn socket_at(server: &str, path: &str) -> String {
    let Ok(mut url) = crate::net::server(server) else { return String::new() };
    if !path.starts_with('/') || path.starts_with("//") { return String::new(); }
    let scheme = if url.scheme() == "https" { "wss" } else { "ws" };
    if url.set_scheme(scheme).is_err() { return String::new(); }
    format!("{}{path}", url.as_str().trim_end_matches('/'))
}

#[derive(Debug, Clone, PartialEq)]
pub enum Order {
    Watch(String),
    Unwatch(String),
    Playing(Option<(String, u32)>),
    Witness(String, Value),
    Bye(String),
    Stop,
}

pub struct Link {
    orders: Sender<Order>,
}

impl Link {
    pub fn send(&self, order: Order) -> bool {
        self.orders.send(order).is_ok()
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        let _ = self.orders.send(Order::Stop);
    }
}

pub(crate) type Socket = WebSocket<MaybeTlsStream<TcpStream>>;

fn open(account: &Account) -> Result<Socket, String> {
    open_at(account, "/render/duels/live")
}

pub(crate) fn open_at(account: &Account, path: &str) -> Result<Socket, String> {
    crate::net::server(&account.server)?;
    let mut request = socket_at(&account.server, path).into_client_request().map_err(|why| why.to_string())?;
    let headers = request.headers_mut();
    headers.insert("Authorization", format!("Bearer {}", account.token).parse().map_err(|_| "bad token".to_owned())?);
    headers.insert("X-Render-Worker", crate::bot::worker(&account.device).parse().map_err(|_| "bad device name".to_owned())?);
    let host = request.uri().host().ok_or("no host")?.trim_matches(['[', ']']).to_owned();
    let secure = request.uri().scheme_str() == Some("wss");
    let port = request.uri().port_u16().unwrap_or(if secure { 443 } else { 80 });
    let stream = crate::tunnel::reach(&host, port, secure, CONNECT_PATIENCE)?;
    stream.set_read_timeout(Some(CONNECT_PATIENCE)).map_err(|why| why.to_string())?;
    stream.set_write_timeout(Some(WRITE_PATIENCE)).map_err(|why| why.to_string())?;
    let _ = stream.set_nodelay(true);
    let (socket, _) = tungstenite::client_tls_with_config(request, stream, None, None).map_err(|why| why.to_string())?;
    let stream = match socket.get_ref() {
        MaybeTlsStream::Plain(stream) => Some(stream),
        MaybeTlsStream::Rustls(stream) => Some(stream.get_ref()),
        _ => None,
    };
    if let Some(stream) = stream {
        let _ = stream.set_read_timeout(Some(POLL));
    }
    Ok(socket)
}

fn say(socket: &mut Socket, body: Value) -> Result<(), String> {
    socket.send(Message::text(body.to_string())).map_err(|why| why.to_string())
}

fn frames_of(cursor: &Cursor) -> Value {
    Value::Array(cursor.frames.iter().map(|(time, x, y, keys)| json!([time, x, y, keys])).collect())
}

struct Held {
    watched: BTreeSet<String>,
    playing: Option<(String, u32)>,
}

fn session(account: &Account, held: &mut Held, orders: &Receiver<Order>, cursor: Option<&Receiver<Cursor>>, heard: &mut dyn FnMut(Heard) -> bool) -> Result<bool, String> {
    let mut socket = open(account)?;
    if !heard(Heard::Connected) {
        return Ok(false);
    }
    for duel in &held.watched {
        say(&mut socket, json!({ "type": "watch", "duel": duel }))?;
    }
    let mut beat = Instant::now() - HEARTBEAT;
    let mut last_heard = Instant::now();
    loop {
        loop {
            match orders.try_recv() {
                Ok(Order::Stop) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    let _ = socket.close(None);
                    return Ok(false);
                }
                Ok(Order::Watch(duel)) => {
                    held.watched.insert(duel.clone());
                    say(&mut socket, json!({ "type": "watch", "duel": duel }))?;
                }
                Ok(Order::Unwatch(duel)) => {
                    held.watched.remove(&duel);
                    say(&mut socket, json!({ "type": "unwatch", "duel": duel }))?;
                }
                Ok(Order::Playing(now)) => held.playing = now,
                Ok(Order::Witness(duel, state)) => say(&mut socket, json!({ "type": "witness", "duel": duel, "state": state }))?,
                Ok(Order::Bye(duel)) => say(&mut socket, json!({ "type": "bye", "duel": duel }))?,
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
            }
        }
        if let Some(cursor) = cursor {
            while let Ok(fresh) = cursor.try_recv() {
                if let Some((duel, round)) = &held.playing {
                    say(&mut socket, json!({ "type": "frames", "duel": duel, "round": round, "frames": frames_of(&fresh) }))?;
                }
            }
        }
        if beat.elapsed() >= HEARTBEAT {
            say(&mut socket, json!({ "type": "heartbeat" }))?;
            beat = Instant::now();
        }
        if last_heard.elapsed() > SILENCE {
            return Err("the server went silent".into());
        }
        let read = socket.read();
        if read.is_ok() {
            last_heard = Instant::now();
        }
        match read {
            Ok(Message::Text(text)) => {
                if let Some(said) = heard_of(text.as_str()) {
                    if !heard(said) {
                        let _ = socket.close(None);
                        return Ok(false);
                    }
                }
            }
            Ok(Message::Close(_)) => return Err("closed".into()),
            Ok(_) => {}
            Err(tungstenite::Error::Io(why)) if matches!(why.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {}
            Err(why) => return Err(why.to_string()),
        }
    }
}

pub fn connect(account: Account, cursor: Option<Receiver<Cursor>>, mut heard: impl FnMut(Heard) -> bool + Send + 'static) -> Link {
    let (orders, inbox) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut held = Held { watched: BTreeSet::new(), playing: None };
        let mut pause = FIRST_RETRY;
        loop {
            let started = Instant::now();
            match session(&account, &mut held, &inbox, cursor.as_ref(), &mut heard) {
                Ok(false) => return,
                Ok(true) => {}
                Err(why) => {
                    if !heard(Heard::Lost(why)) {
                        return;
                    }
                }
            }
            if started.elapsed() > Duration::from_secs(60) {
                pause = FIRST_RETRY;
            }
            if held.playing.is_some() || !held.watched.is_empty() {
                pause = pause.min(BUSY_RETRY);
            }
            match inbox.recv_timeout(pause) {
                Ok(Order::Stop) | Err(RecvTimeoutError::Disconnected) => return,
                Ok(Order::Watch(duel)) => {
                    held.watched.insert(duel);
                }
                Ok(Order::Unwatch(duel)) => {
                    held.watched.remove(&duel);
                }
                Ok(Order::Playing(now)) => held.playing = now,
                Ok(_) | Err(RecvTimeoutError::Timeout) => {}
            }
            let busy = held.playing.is_some() || !held.watched.is_empty();
            pause = (pause * 2).min(if busy { BUSY_RETRY } else { LONGEST_RETRY });
        }
    });
    Link { orders }
}

pub const WATCH_DELAY_MS: i64 = 1000;
const RESTART_MS: i64 = 2000;
const DRIFT_MS: i64 = 1500;

#[derive(Debug, Clone)]
struct Track {
    frames: Vec<dossier_replay::ReplayFrame>,
    anchor: Option<(i64, Instant)>,
}

#[derive(Debug, Clone, Default)]
pub struct Broadcast {
    tracks: std::collections::BTreeMap<(i64, u32), Track>,
}

impl Broadcast {
    pub fn take(&mut self, player: i64, round: u32, frames: &[(i32, f32, f32, u32)], now: Instant) -> usize {
        self.take_at_rate(player, round, frames, now, 1.0)
    }

    pub fn take_at_rate(&mut self, player: i64, round: u32, frames: &[(i32, f32, f32, u32)], now: Instant, rate: f64) -> usize {
        let track = self.tracks.entry((player, round)).or_insert(Track { frames: Vec::new(), anchor: None });
        let restarted = frames.first().zip(track.frames.last()).is_some_and(|(first, last)| i64::from(first.0) < last.time_ms - RESTART_MS);
        if restarted {
            track.frames.clear();
            track.anchor = None;
        }
        let before = track.frames.len();
        for &(time, x, y, keys) in frames {
            let time = i64::from(time);
            if track.frames.last().is_some_and(|last| time <= last.time_ms) || !x.is_finite() || !y.is_finite() {
                continue;
            }
            track.frames.push(dossier_replay::ReplayFrame { time_ms: time, x, y, keys: dossier_replay::Keys((keys & 0xFF) as u8) });
        }
        if let Some(newest) = track.frames.last().map(|frame| frame.time_ms).filter(|_| track.frames.len() > before) {
            let drifted = track.anchor.is_none_or(|(time, heard)| (time + (now.saturating_duration_since(heard).as_secs_f64() * 1000.0 * rate) as i64 - newest).abs() > DRIFT_MS);
            if drifted {
                track.anchor = Some((newest, now));
            }
        }
        track.frames.len() - before
    }

    pub fn until(&self, player: i64, round: u32, now: Instant) -> Option<i64> {
        self.until_at_rate(player, round, now, 1.0)
    }

    pub(crate) fn until_at_rate(&self, player: i64, round: u32, now: Instant, rate: f64) -> Option<i64> {
        let (time, heard) = self.tracks.get(&(player, round))?.anchor?;
        let elapsed = now.saturating_duration_since(heard).as_secs_f64() * 1000.0 - WATCH_DELAY_MS as f64;
        Some(time + (elapsed * rate).round() as i64)
    }

    pub fn play_time(&self, player: i64, round: u32, now: Instant, rate: f64) -> Option<i64> {
        let frames = &self.tracks.get(&(player, round))?.frames;
        let time = self.until_at_rate(player, round, now, rate)?;
        (time >= frames.first()?.time_ms).then_some(time.min(frames.last()?.time_ms))
    }

    pub fn visible(&self, player: i64, round: u32, now: Instant) -> &[dossier_replay::ReplayFrame] {
        self.visible_at_rate(player, round, now, 1.0)
    }

    pub fn visible_at_rate(&self, player: i64, round: u32, now: Instant, rate: f64) -> &[dossier_replay::ReplayFrame] {
        let (Some(track), Some(until)) = (self.tracks.get(&(player, round)), self.play_time(player, round, now, rate)) else {
            return &[];
        };
        &track.frames[..track.frames.partition_point(|frame| frame.time_ms <= until)]
    }

    pub fn visible_until(&self, player: i64, round: u32, until: i64) -> &[dossier_replay::ReplayFrame] {
        let Some(track) = self.tracks.get(&(player, round)) else {
            return &[];
        };
        if track.frames.first().is_none_or(|first| until < first.time_ms) {
            return &[];
        }
        &track.frames[..track.frames.partition_point(|frame| frame.time_ms <= until)]
    }

    pub fn frames_of(&self, player: i64, round: u32) -> &[dossier_replay::ReplayFrame] {
        self.tracks.get(&(player, round)).map_or(&[], |track| track.frames.as_slice())
    }

    pub fn frame_count(&self, player: i64, round: u32) -> usize {
        self.tracks.get(&(player, round)).map_or(0, |track| track.frames.len())
    }

    pub fn has_unplayed(&self, player: i64, round: u32, now: Instant, rate: f64, tail_ms: i64) -> bool {
        let Some(track) = self.tracks.get(&(player, round)) else { return false };
        let Some(last) = track.frames.last() else { return false };
        let Some(until) = self.until_at_rate(player, round, now, rate) else { return false };
        until < last.time_ms + tail_ms
    }

    pub fn forget(&mut self, round_before: u32) {
        self.tracks.retain(|(_, round), _| *round >= round_before);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broadcast_holds_its_frames_back_by_the_delay_and_drops_repeats() {
        let start = Instant::now();
        let mut seen = Broadcast::default();
        assert_eq!(seen.take(2, 1, &[(1000, 10.0, 20.0, 1), (1016, 11.0, 21.0, 0), (1032, 12.0, 22.0, 5)], start), 3);
        assert_eq!(seen.take(2, 1, &[(1016, 11.0, 21.0, 0), (1048, f32::NAN, 1.0, 0), (1064, 13.0, 23.0, 0)], start), 1);
        assert!(seen.visible(2, 1, start).is_empty());
        let later = start + Duration::from_millis(WATCH_DELAY_MS as u64 + 20);
        let shown = seen.visible(2, 1, later);
        assert_eq!(shown.iter().map(|frame| frame.time_ms).collect::<Vec<_>>(), [1000, 1016, 1032], "the delay counts from the newest frame heard");
        assert_eq!(shown[0].keys, dossier_replay::Keys(1));
        assert_eq!(seen.visible(2, 1, later + Duration::from_secs(10)).len(), 4);
        assert!(seen.visible(3, 1, later).is_empty());
        seen.take(2, 2, &[(500, 1.0, 1.0, 0)], later);
        seen.forget(2);
        assert!(seen.visible(2, 1, later + Duration::from_secs(10)).is_empty());
        assert_eq!(seen.visible(2, 2, later + Duration::from_secs(10)).len(), 1);
    }

    #[test]
    fn double_time_uses_real_seconds_for_delay_and_freezes_at_the_last_frame() {
        let start = Instant::now();
        let mut broadcast = Broadcast::default();
        for n in 0..=4 {
            broadcast.take_at_rate(1, 2, &[(1500 * n, 2.0, 3.0, 0)], start + Duration::from_secs(n as u64), 1.5);
        }
        let now = start + Duration::from_millis(WATCH_DELAY_MS as u64 + 2_000);
        assert_eq!(broadcast.play_time(1, 2, now, 1.5), Some(3000));
        assert_eq!(broadcast.visible_at_rate(1, 2, now, 1.5).len(), 3);
        assert!(broadcast.has_unplayed(1, 2, now, 1.5, 800));
        assert_eq!(broadcast.play_time(1, 2, now + Duration::from_secs(30), 1.5), Some(6000));
        assert!(!broadcast.has_unplayed(1, 2, now + Duration::from_secs(30), 1.5, 800));
    }

    #[test]
    fn a_restarted_map_starts_a_fresh_take_and_late_frames_move_the_clock() {
        let start = Instant::now();
        let mut seen = Broadcast::default();
        seen.take(4, 1, &[(30_000, 1.0, 1.0, 0), (30_016, 2.0, 2.0, 0)], start);
        let back = start + Duration::from_secs(5);
        assert_eq!(seen.take(4, 1, &[(500, 3.0, 3.0, 0), (516, 4.0, 4.0, 0)], back), 2, "the replayed map is kept, not dropped as old");
        let calm = back + Duration::from_millis(WATCH_DELAY_MS as u64);
        assert_eq!(seen.visible(4, 1, calm).iter().map(|frame| frame.time_ms).collect::<Vec<_>>(), [500, 516]);
        let stalled = calm + Duration::from_secs(4);
        seen.take(4, 1, &[(1_000, 5.0, 5.0, 0)], stalled);
        assert_eq!(seen.until(4, 1, stalled), Some(1_000 - WATCH_DELAY_MS), "a gap longer than the drift moves the clock to the newest frame");
        seen.take(4, 1, &[(1_016, 6.0, 6.0, 0)], stalled + Duration::from_millis(300));
        assert_eq!(seen.until(4, 1, stalled + Duration::from_millis(300)), Some(1_300 - WATCH_DELAY_MS), "small jitter does not jerk the clock");
    }

    #[test]
    fn live_seats_accept_both_player_id_field_names() {
        for field in ["osu_id", "osu_user_id"] {
            let seat: super::Seat = serde_json::from_value(serde_json::json!({field: 1984})).unwrap();
            assert_eq!(seat.osu_id, Some(1984));
        }
    }

    #[test]
    fn a_server_snapshot_reads_into_a_duel() {
        let said = r#"{"id":"d1","mode":"direct","state":"SELECTING","version":12,"participants":[{"player":1,"osu_user_id":101,"side":"A","invited":false,"accepted":true,"connection":"present"}],
            "wins":{"A":1,"B":0},"winner":null,"outcome":null,"deadlines":[{"kind":"draft","at":"2026-10-23T12:00:30Z"}],"actions":["pick","surrender"],
            "pool":{"manifest":"abc","entries":[{"slot":"NM1","beatmap_id":5,"mods":["NF"],"banned_by":2,"used":false,"stars":5.1,"review":"human"}]},
            "room":{"name":"Dossier x","match_id":500,"password":"pw"},"draft":[{"turn":0,"type":"ban","slot":"NM1","by":2,"automatic":false}],
            "rounds":[{"ordinal":1,"slot":"NM2","state":"done","winner":1,"ties":0,"picked_by":2}],"bonus":null,"extra":"ignored"}"#;
        let duel: Duel = serde_json::from_str(said).unwrap();
        assert_eq!((duel.state.as_str(), duel.version, duel.wins.a, duel.actions.len()), ("SELECTING", 12, 1, 2));
        assert_eq!(duel.pool.unwrap().entries[0].banned_by, Some(2));
        assert_eq!(duel.room.unwrap().match_id, Some(500));
        assert_eq!((duel.draft[0].kind.as_str(), duel.rounds[0].picked_by), ("ban", Some(2)));
    }

    const SAMPLES: [(&str, &str); 4] = [
        ("duel_invited", include_str!("../tests/fixtures/wire/duel_invited.json")),
        ("duel_drafting", include_str!("../tests/fixtures/wire/duel_drafting.json")),
        ("duel_ready", include_str!("../tests/fixtures/wire/duel_ready.json")),
        ("duel_completed", include_str!("../tests/fixtures/wire/duel_completed.json")),
    ];

    #[test]
    fn the_server_s_own_answers_read_into_duels_with_nothing_lost() {
        let read = |name: &str| serde_json::from_str::<Duel>(SAMPLES.iter().find(|(known, _)| *known == name).unwrap().1).unwrap_or_else(|why| panic!("{name}: {why}"));
        let invited = read("duel_invited");
        assert_eq!((invited.state.as_str(), invited.mode.as_str(), invited.participants.len()), ("INVITED", "direct", 2));
        assert_eq!(invited.actions, ["accept", "decline"]);
        assert!(invited.deadlines.iter().any(|deadline| deadline.kind == "invitation" && deadline.at.is_some()));
        let drafting = read("duel_drafting");
        let pool = drafting.pool.as_ref().expect("the revealed pool");
        assert_eq!((drafting.state.as_str(), pool.entries.len()), ("DRAFTING", 9));
        assert!(pool.entries.iter().all(|entry| !entry.slot.is_empty() && entry.beatmap_id > 0 && entry.stars.is_some()));
        let ready = read("duel_ready");
        assert_eq!(ready.state.as_str(), "WAITING_READY");
        assert_eq!(ready.draft.iter().filter(|turn| turn.kind == "ban").count(), 4);
        assert_eq!(ready.rounds.len(), 2);
        assert!(ready.rounds[0].scores.values().all(|played| played.score > 0));
        let done = read("duel_completed");
        assert_eq!((done.state.as_str(), done.wins.a, done.outcome.as_deref()), ("COMPLETED", 3, Some("played")));
        assert!(done.winner.is_some() && done.meeting.is_some());
        assert_eq!((done.actions.as_slice(), done.bonus.as_ref().map(|bonus| bonus.state.as_str())), (["bonus".to_owned()].as_slice(), Some("offered")));
    }

    #[test]
    fn the_samples_are_the_ones_the_bot_checks_when_its_repository_is_beside_this_one() {
        let theirs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../1984/tests/contract/wire");
        if !theirs.is_dir() {
            return;
        }
        for (name, ours) in SAMPLES {
            let held = std::fs::read_to_string(theirs.join(format!("{name}.json"))).unwrap_or_else(|why| panic!("{name}: {why}"));
            assert!(held == ours, "{name} differs from the bot's sample; run tools/sync-wire.sh");
        }
    }

    #[test]
    fn a_refusal_keeps_its_code_and_the_current_duel() {
        let failure = refused(409, r#"{"error":"VERSION_CONFLICT","message":"Дуэль уже изменилась","retryable":true,"duel":{"id":"d1","state":"DRAFTING","version":3}}"#);
        match failure {
            Failure::Refused { code, retryable, duel, .. } => assert_eq!((code.as_str(), retryable, duel.unwrap().version), ("VERSION_CONFLICT", true, 3)),
            other => panic!("{other:?}"),
        }
        assert_eq!(refused(502, "<html>"), Failure::Status(502));
        let half = refused(409, r#"{"error":"ALREADY_BUSY","duel":{"version":3}}"#);
        assert!(matches!(half, Failure::Refused { ref code, duel: None, .. } if code == "ALREADY_BUSY"), "a duel that cannot be read does not take the code with it: {half:?}");
    }

    #[test]
    fn an_answer_that_is_not_a_duel_is_an_error_and_never_an_empty_duel() {
        for said in [r#"{"slot":"NM1","played":true,"version":4}"#, r#"{"id":"d1","version":4}"#, r#"{"id":"d1","state":"PLAYING"}"#] {
            assert!(serde_json::from_str::<Duel>(said).is_err(), "{said}");
        }
        let without_score = r#"{"id":"d1","state":"PLAYING","version":4,"rounds":[{"ordinal":1,"slot":"NM1","scores":{"101":{"accuracy":0.98}}}]}"#;
        assert!(serde_json::from_str::<Duel>(without_score).is_err(), "a score that names no points is not zero points");
        let bare = r#"{"id":"d1","state":"INVITED","version":1}"#;
        assert_eq!(serde_json::from_str::<Duel>(bare).map(|duel| duel.participants.len()).ok(), Some(0));
    }

    #[test]
    fn keys_never_repeat() {
        let keys: BTreeSet<String> = (0..1000).map(|_| key()).collect();
        assert_eq!(keys.len(), 1000);
        assert!(keys.iter().all(|key| (8..=64).contains(&key.len())));
    }

    #[test]
    fn duel_tokens_do_not_leave_over_plain_http_or_ws() {
        let account = Account { server: "http://remote.invalid".into(), token: "private-token".into(), device: "test".into() };
        assert!(!format!("{account:?}").contains("private-token"));
        assert!(socket_address(&account.server).is_empty());
        assert!(open(&account).is_err());
        assert!(matches!(read(&account, "game"), Err(Failure::Network(msg)) if msg.contains("secure")));
        assert!(parameter("..").is_err());
        assert_eq!(parameter("1/2").unwrap(), "1%2F2");
    }

    #[test]
    fn the_socket_lives_beside_the_server() {
        assert_eq!(socket_address("https://bot.example/"), "wss://bot.example/render/duels/live");
        assert_eq!(socket_address("http://127.0.0.1:8080"), "ws://127.0.0.1:8080/render/duels/live");
    }

    #[test]
    fn stream_lines_become_what_was_heard() {
        assert_eq!(heard_of(r#"{"type":"watching","duel":"d1"}"#), Some(Heard::Watching("d1".into())));
        assert_eq!(heard_of(r#"{"type":"frames","duel":"d1","player":2,"round":3,"frames":[[1000,256.5,192,1]]}"#),
                   Some(Heard::Frames { duel: "d1".into(), player: 2, round: Some(3), frames: vec![(1000, 256.5, 192.0, 1)] }));
        match heard_of(r#"{"type":"event","duel":"d1","sequence":4,"event":"state","payload":{"to":"PLAYING"},"version":9}"#) {
            Some(Heard::Event { sequence, event, payload, version, .. }) => assert_eq!((sequence, event.as_str(), payload["to"].as_str(), version), (4, "state", Some("PLAYING"), 9)),
            other => panic!("{other:?}"),
        }
        assert_eq!(heard_of(r#"{"type":"heartbeat","server_time":"2026-10-27T10:00:05.250000Z"}"#), Some(Heard::Clock(1_793_095_205_250)));
        assert_eq!(heard_of(r#"{"type":"heartbeat"}"#), None);
        assert_eq!(heard_of("not json"), None);
        assert_eq!(heard_of(r#"{"type":"frames","duel":"d1","frames":"bad"}"#), None);
    }

    #[test]
    fn a_silent_server_is_left_and_called_again() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let mut kept = Vec::new();
            for _ in 0..2 {
                let (stream, _) = listener.accept().unwrap();
                kept.push(tungstenite::accept(stream).unwrap());
            }
            kept.len()
        });
        let (tell, heard) = std::sync::mpsc::channel();
        let link = connect(Account { server: format!("http://127.0.0.1:{port}"), token: "secret".into(), device: "box".into() }, None, move |said| tell.send(said).is_ok());
        assert_eq!(heard.recv_timeout(Duration::from_secs(5)).unwrap(), Heard::Connected);
        match heard.recv_timeout(Duration::from_secs(5)).unwrap() {
            Heard::Lost(why) => assert!(why.contains("silent"), "{why}"),
            other => panic!("{other:?}"),
        }
        assert_eq!(heard.recv_timeout(Duration::from_secs(5)).unwrap(), Heard::Connected, "the link calls again after the silence");
        drop(link);
        assert_eq!(server.join().unwrap(), 2);
    }

    #[test]
    fn the_link_watches_beats_forwards_frames_and_hears_the_server() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut seen_headers = Vec::new();
            let callback = |request: &tungstenite::handshake::server::Request, response| {
                seen_headers.push(request.headers().get("Authorization").and_then(|v| v.to_str().ok()).unwrap_or_default().to_owned());
                Ok(response)
            };
            let mut socket = tungstenite::accept_hdr(stream, callback).unwrap();
            let mut said = Vec::new();
            while said.len() < 3 {
                if let Ok(Message::Text(text)) = socket.read() {
                    let value: Value = serde_json::from_str(text.as_str()).unwrap();
                    if value["type"] == "watch" {
                        socket.send(Message::text(r#"{"type":"event","duel":"d1","sequence":2,"event":"state","payload":{"to":"PLAYING"},"version":5}"#)).unwrap();
                    }
                    said.push(value);
                }
            }
            (said, seen_headers)
        });
        let (sink, cursor) = std::sync::mpsc::channel();
        let (tell, heard) = std::sync::mpsc::channel();
        let link = connect(Account { server: format!("http://127.0.0.1:{port}"), token: "secret".into(), device: "дрейк".into() }, Some(cursor), move |said| tell.send(said).is_ok());
        assert_eq!(heard.recv_timeout(Duration::from_secs(5)).unwrap(), Heard::Connected);
        link.send(Order::Watch("d1".into()));
        link.send(Order::Playing(Some(("d1".into(), 1))));
        match heard.recv_timeout(Duration::from_secs(5)).unwrap() {
            Heard::Event { sequence, .. } => assert_eq!(sequence, 2),
            other => panic!("{other:?}"),
        }
        sink.send(Cursor { from: 0, frames: vec![(1000, 256.0, 192.0, 1)] }).unwrap();
        let (said, headers) = server.join().unwrap();
        let mut first: Vec<&str> = said[..2].iter().map(|value| value["type"].as_str().unwrap()).collect();
        first.sort_unstable();
        assert_eq!(first, ["heartbeat", "watch"]);
        assert_eq!(said[2]["type"], "frames");
        assert_eq!(said[2]["frames"], json!([[1000, 256.0, 192.0, 1]]));
        assert_eq!(said[2]["round"], json!(1));
        assert_eq!(headers, ["Bearer secret"]);
    }
}
