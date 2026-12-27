use std::collections::HashMap;
use std::time::Duration;

pub const ENGINE: &str = concat!("dossier ", env!("CARGO_PKG_VERSION"));
pub const BUILD: &str = env!("CARGO_PKG_VERSION");
pub const DRAWN_RULESETS: [u8; 2] = [0, 3];
pub const PRERELEASE: bool = true;

const PATIENCE: Duration = Duration::from_secs(12);
const CONNECT_PATIENCE: Duration = Duration::from_secs(5);
const KEEP_ALIVE: Duration = Duration::from_secs(30);
const IDLE_KEPT: Duration = Duration::from_secs(60);
const RETRY_AFTER: Duration = if cfg!(test) { Duration::from_millis(20) } else { Duration::from_millis(1200) };
const DONATE_PATIENCE: Duration = Duration::from_secs(60);
const BOARD_PATIENCE: Duration = Duration::from_secs(60);

fn default_pub_visibility() -> String {
    "public".to_owned()
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct Publication {
    #[serde(default)]
    pub code: String,
    pub id: String,
    pub kind: String,
    pub local_id: String,
    pub revision: u64,
    pub name: String,
    pub content: serde_json::Value,
    pub mine: bool,
    #[serde(default = "default_pub_visibility")]
    pub visibility: String,
    #[serde(default)]
    pub publish_at: Option<String>,
    #[serde(default)]
    pub scheduled: bool,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub avg_stars: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PublishOptions {
    pub visibility: String,
    pub publish_at: Option<String>,
    pub category: String,
    pub tags: Vec<String>,
}

pub fn publications(server: &str, token: &str, device: &str, kind: &str, offset: usize) -> Result<Vec<Publication>, Refused> {
    let reply = authorized(server)?.get(format!("{server}/render/catalog/{}", crate::net::segment(kind).map_err(Refused::Said)?))
        .query(&[("offset", offset)]).header("X-Render-Worker", crate::bot::worker(device)).bearer_auth(token).send().map_err(|e| Refused::Network(e.to_string()))?;
    crate::net::json(status(reply)?).map_err(Refused::Network)
}

pub fn publication_by_code(server: &str, token: &str, device: &str, code: &str) -> Result<Publication, Refused> {
    let clean = code.trim().to_ascii_uppercase();
    let reply = authorized(server)?
        .get(format!("{server}/render/catalog/code/{}", crate::net::segment(&clean).map_err(Refused::Said)?))
        .header("X-Render-Worker", crate::bot::worker(device))
        .bearer_auth(token)
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    crate::net::json(status(reply)?).map_err(Refused::Network)
}

#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
pub struct Offered {
    pub id: u64,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub stars: f64,
    #[serde(default)]
    pub md5: String,
}

pub fn suggested(server: &str, token: &str, device: &str, low: f64, high: f64, mods: &str) -> Result<Vec<Offered>, Refused> {
    let reply = authorized(server)?.get(format!("{server}/render/pools/suggest"))
        .query(&[("low", format!("{low:.2}")), ("high", format!("{high:.2}")), ("mod", mods.to_owned())]).header("X-Render-Worker", crate::bot::worker(device)).bearer_auth(token).send().map_err(|e| Refused::Network(e.to_string()))?;
    crate::net::json(status(reply)?).map_err(Refused::Network)
}

#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct KamertonRequest {
    #[serde(rename = "mod")]
    pub mod_code: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slot_index: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_stars: Option<f64>,
    pub existing_slots: Vec<String>,
    pub exclude_hashes: Vec<String>,
    pub exclude_sets: Vec<u64>,
    pub mappers: Vec<String>,
    pub seed: u64,
    pub limit: usize,
}

#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
pub struct KamertonPick {
    pub id: u64,
    #[serde(default)]
    pub set: Option<u64>,
    #[serde(default)]
    pub md5: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub mapper: String,
    #[serde(default)]
    pub stars: f64,
    #[serde(default)]
    pub bpm: f64,
    #[serde(default)]
    pub length: u32,
    #[serde(default)]
    pub slot: String,
    #[serde(default)]
    pub source: String,
}

#[derive(Debug, Clone, Default, PartialEq, serde::Deserialize)]
pub struct KamertonReply {
    #[serde(default)]
    pub slot: String,
    #[serde(default)]
    pub target_stars: Option<f64>,
    #[serde(default)]
    pub items: Vec<KamertonPick>,
}

pub fn kamerton_suggest(
    server: &str,
    token: &str,
    device: &str,
    req: &KamertonRequest,
) -> Result<KamertonReply, Refused> {
    let reply = long(server, Duration::from_secs(25))?
        .post(format!("{server}/render/pools/kamerton"))
        .header("X-Render-Worker", crate::bot::worker(device))
        .bearer_auth(token)
        .json(req)
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    crate::net::json(status(reply)?).map_err(Refused::Network)
}

pub fn published_content(pool: &crate::pools::Pool, backdrop: Option<&[u8]>) -> Result<serde_json::Value, String> {
    if pool.collection {
        return Ok(serde_json::json!({"name": pool.name, "hashes": pool.slots.iter().filter_map(|slot| slot.hash.clone()).collect::<Vec<_>>()}));
    }
    let mut content: serde_json::Value = serde_json::from_slice(&crate::pool_share::to_file(pool)).map_err(|e| e.to_string())?;
    if let Some(fields) = content.as_object_mut() {
        let measured: Vec<f64> = pool
            .slots
            .iter()
            .filter_map(|s| s.measure.map(|m| m.stars))
            .filter(|sr| sr.is_finite() && *sr > 0.0)
            .collect();
        let avg = if !measured.is_empty() {
            Some(((measured.iter().sum::<f64>() / measured.len() as f64) * 100.0).round() / 100.0)
        } else {
            pool.saved.as_ref().and_then(|s| s.avg_stars)
        };
        if let Some(avg) = avg {
            fields.insert("avg_stars".into(), serde_json::json!(avg));
        }
        if let (Some(chosen), Some(picture)) = (pool.backdrop.as_ref(), backdrop) {
            fields.insert("backdrop".into(), crate::pools::sent_backdrop(chosen, picture));
        }
    }
    Ok(content)
}

pub fn publish(server: &str, token: &str, device: &str, pool: &crate::pools::Pool, backdrop: Option<&[u8]>) -> Result<Publication, Refused> {
    let options = pool
        .saved
        .as_ref()
        .map(|s| PublishOptions {
            visibility: if s.visibility.is_empty() { "public".to_owned() } else { s.visibility.clone() },
            publish_at: s.publish_at.clone(),
            category: s.category.clone(),
            tags: s.tags.clone(),
        })
        .unwrap_or_else(|| PublishOptions {
            visibility: "public".to_owned(),
            ..Default::default()
        });
    publish_with(server, token, device, pool, backdrop, &options)
}

pub fn publish_with(
    server: &str,
    token: &str,
    device: &str,
    pool: &crate::pools::Pool,
    backdrop: Option<&[u8]>,
    options: &PublishOptions,
) -> Result<Publication, Refused> {
    let content = published_content(pool, backdrop).map_err(Refused::Said)?;
    let kind = if pool.collection { "collection" } else { "pool" };
    let visibility = if options.visibility == "private" { "private" } else { "public" };
    let payload = serde_json::json!({
        "content": content,
        "revision": pool.published_revision,
        "visibility": visibility,
        "publish_at": options.publish_at,
        "category": options.category,
        "tags": options.tags,
    });
    let reply = authorized(server)?
        .put(format!("{server}/render/catalog/{kind}/{}", crate::net::segment(&pool.id).map_err(Refused::Said)?))
        .header("X-Render-Worker", crate::bot::worker(device))
        .bearer_auth(token)
        .json(&payload)
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    crate::net::json(status(reply)?).map_err(Refused::Network)
}

pub fn withdraw_publication(server: &str, token: &str, device: &str, kind: &str, key: &str) -> Result<(), Refused> {
    let reply = authorized(server)?
        .delete(format!(
            "{server}/render/catalog/{}/{}",
            crate::net::segment(kind).map_err(Refused::Said)?,
            crate::net::segment(key).map_err(Refused::Said)?,
        ))
        .header("X-Render-Worker", crate::bot::worker(device))
        .bearer_auth(token)
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    status(reply).map(|_| ())
}

pub fn withdraw(server: &str, token: &str, device: &str, pool: &crate::pools::Pool) -> Result<(), Refused> {
    let kind = if pool.collection { "collection" } else { "pool" };
    withdraw_publication(server, token, device, kind, &pool.id)
}

#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
pub struct Plan {
    pub id: String,
    #[serde(default)]
    pub offer_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub currency: String,
    pub periodicity: String,
    pub amount: String,
}

#[derive(Debug, Clone, PartialEq, Default, serde::Deserialize)]
pub struct BadgeTier {
    #[serde(default)]
    pub offer: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub rank: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Default, serde::Deserialize)]
pub struct Badge {
    #[serde(default)]
    pub tier: BadgeTier,
    #[serde(default)]
    pub title: BadgeTier,
    #[serde(default)]
    pub owned: Vec<BadgeTier>,
    #[serde(default)]
    pub stage: u8,
    #[serde(default)]
    pub served_days: i64,
    #[serde(default)]
    pub show_badge: bool,
    #[serde(default)]
    pub show_title: bool,
    #[serde(default)]
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
pub struct Subscription {
    pub state: String,
    pub access: bool,
    pub plan: Plan,
    #[serde(default)]
    pub paid_until: Option<String>,
    #[serde(default)]
    pub cancelled_at: Option<String>,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub payment_url: Option<String>,
    #[serde(default)]
    pub carried_seconds: i64,
    #[serde(default)]
    pub change: Option<Box<Subscription>>,
    #[serde(default)]
    pub badge: Option<Badge>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Trouble {
    pub status: u16,
    pub reason: String,
    pub subscription: Option<Subscription>,
}

#[derive(serde::Deserialize)]
struct Plans {
    plans: Vec<Plan>,
}

#[derive(serde::Deserialize)]
struct Held {
    #[serde(default)]
    subscription: Option<Subscription>,
    #[serde(default)]
    badge: Option<Badge>,
}

#[derive(serde::Deserialize)]
struct Failure {
    #[serde(default)]
    error: String,
    #[serde(default)]
    subscription: Option<Subscription>,
}

pub fn plans(server: &str, token: &str, device: &str) -> Result<Vec<Plan>, Refused> {
    let reply = authorized(server)?.get(format!("{server}/render/billing/plans")).header("X-Render-Worker", crate::bot::worker(device)).bearer_auth(token).send().map_err(|e| Refused::Network(e.to_string()))?;
    Ok(crate::net::json::<Plans>(status(reply)?).map_err(Refused::Network)?.plans)
}

pub fn subscription(server: &str, token: &str, device: &str) -> Result<Option<Subscription>, Refused> {
    let reply = authorized(server)?.get(format!("{server}/render/billing/status")).header("X-Render-Worker", crate::bot::worker(device)).bearer_auth(token).send().map_err(|e| Refused::Network(e.to_string()))?;
    let held = crate::net::json::<Held>(status(reply)?).map_err(Refused::Network)?;
    Ok(held.subscription.map(|subscription| Subscription { badge: held.badge, ..subscription }))
}

#[derive(Debug, Clone, PartialEq, Default, serde::Deserialize)]
pub struct Worn {
    #[serde(default)]
    pub rank: Option<usize>,
    #[serde(default)]
    pub name_rank: Option<usize>,
    #[serde(default)]
    pub stage: u8,
    #[serde(default)]
    pub title: Option<BadgeTier>,
    #[serde(default)]
    pub title_tint: Option<usize>,
    #[serde(default)]
    pub title_stage: u8,
}

impl Worn {
    pub fn colour_rank(&self) -> Option<usize> {
        self.name_rank.or(self.rank)
    }
}

#[derive(Debug, Clone, Default, serde::Deserialize)]
struct TitleTint {
    #[serde(default)]
    rank: Option<usize>,
    #[serde(default)]
    stage: u8,
}

#[derive(Debug, Default, serde::Deserialize)]
struct WornList {
    #[serde(default)]
    badges: std::collections::HashMap<String, Worn>,
    #[serde(default)]
    title_tints: std::collections::HashMap<String, TitleTint>,
}

#[cfg(test)]
fn worn_of(text: &str) -> std::collections::HashMap<i64, Worn> {
    serde_json::from_str::<WornList>(text).map(worn_list).unwrap_or_default()
}

fn worn_list(list: WornList) -> std::collections::HashMap<i64, Worn> {
    let mut out: std::collections::HashMap<i64, Worn> = list
        .badges
        .into_iter()
        .filter_map(|(player, worn)| Some((player.parse().ok()?, worn)))
        .collect();
    for (player, tint) in list.title_tints {
        let Ok(id) = player.parse::<i64>() else { continue; };
        let entry = out.entry(id).or_default();
        entry.title_tint = tint.rank;
        if tint.stage > 0 {
            entry.title_stage = tint.stage;
        }
    }
    out
}

pub fn badges(server: &str, token: &str, device: &str, players: &[i64]) -> Result<std::collections::HashMap<i64, Worn>, Refused> {
    if players.is_empty() {
        return Ok(std::collections::HashMap::new());
    }
    let wanted = players.iter().take(200).map(i64::to_string).collect::<Vec<_>>().join(",");
    let reply = authorized(server)?.get(format!("{server}/render/billing/badges")).query(&[("players", wanted)]).header("X-Render-Worker", crate::bot::worker(device)).bearer_auth(token).send().map_err(|e| Refused::Network(e.to_string()))?;
    let list = crate::net::json::<WornList>(status(reply)?).map_err(Refused::Network)?;
    Ok(worn_list(list))
}

pub fn wear(server: &str, token: &str, device: &str, show_badge: Option<bool>, show_title: Option<bool>, title: Option<String>) -> Result<Badge, Refused> {
    let reply = authorized(server)?.post(format!("{server}/render/billing/badge")).header("X-Render-Worker", crate::bot::worker(device)).bearer_auth(token)
        .json(&serde_json::json!({"show_badge": show_badge, "show_title": show_title, "title": title})).send().map_err(|e| Refused::Network(e.to_string()))?;
    crate::net::json::<Held>(status(reply)?).map_err(Refused::Network)?.badge.ok_or_else(|| Refused::Said("no badge".into()))
}

fn held(reply: reqwest::blocking::Response) -> Result<Subscription, Trouble> {
    let code = reply.status().as_u16();
    if reply.status().is_success() {
        return match crate::net::json::<Held>(reply) {
            Ok(Held { subscription: Some(subscription), badge }) => Ok(Subscription { badge: badge.or(subscription.badge), ..subscription }),
            _ => Err(Trouble { status: code, reason: "invalid answer".into(), subscription: None }),
        };
    }
    let said = crate::net::json::<Failure>(reply).unwrap_or(Failure { error: String::new(), subscription: None });
    Err(Trouble { status: code, reason: said.error, subscription: said.subscription })
}

pub fn checkout(server: &str, token: &str, device: &str, plan: &str, email: &str, change: bool) -> Result<Subscription, Trouble> {
    let network = |e: Refused| Trouble { status: 0, reason: e.to_string(), subscription: None };
    let reply = authorized(server).map_err(network)?.post(format!("{server}/render/billing/checkout")).header("X-Render-Worker", crate::bot::worker(device)).bearer_auth(token)
        .json(&serde_json::json!({"plan": plan, "email": email, "change": change})).send().map_err(|e| network(Refused::Network(e.to_string())))?;
    held(reply)
}

pub fn cancel(server: &str, token: &str, device: &str) -> Result<Subscription, Trouble> {
    let network = |e: Refused| Trouble { status: 0, reason: e.to_string(), subscription: None };
    let result = authorized(server).map_err(network)?.post(format!("{server}/render/billing/cancel")).header("X-Render-Worker", crate::bot::worker(device)).bearer_auth(token)
        .send().map_err(|e| network(Refused::Network(e.to_string()))).and_then(held);
    match result {
        Err(error) if error.status == 0 || error.status == 409 || error.status >= 500 => {
            match subscription(server, token, device) {
                Ok(Some(current)) if current.state == "cancelled" => Ok(current),
                _ => Err(error),
            }
        }
        other => other,
    }

}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    Network(String),
    NotThere,
    Said(String),
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refused::Network(said) | Refused::Said(said) => write!(f, "{said}"),
            Refused::NotThere => write!(f, "not there"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct QueuedMap {
    pub beatmap_md5: String,
    #[serde(default)]
    pub beatmapset_id: Option<u64>,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct Hello {
    #[serde(default)]
    pub build: String,
    #[serde(default)]
    pub agree: bool,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub waiting: u32,
    #[serde(default)]
    pub upcoming: Vec<QueuedMap>,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct Pairing {
    pub code: String,
    #[serde(default)]
    pub link: String,
    #[serde(default)]
    pub expires_in: u64,
    #[serde(default)]
    pub osu: bool,
}

pub fn osu_link(server: &str, code: &str) -> String {
    if crate::net::server(server).is_err() { return String::new(); }
    format!("{server}/render/pair/{}/osu", tidy(code))
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct Chat {
    pub id: i64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub private: bool,
    #[serde(default)]
    pub photo: bool,
}

pub fn chat_avatar(server: &str, token: &str, name: &str, chat: i64) -> Result<Vec<u8>, Refused> {
    let response = authorized(server)?
        .get(format!("{server}/render/chat/{chat}/avatar"))
        .header("X-Render-Worker", crate::bot::worker(name))
        .bearer_auth(token)
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    crate::net::body(status(response)?, crate::net::IMAGE_LIMIT).map_err(Refused::Network)
}

pub fn chats(server: &str, token: &str, name: &str) -> Result<Vec<Chat>, Refused> {
    twice(|| {
        let response = authorized(server)?
            .get(format!("{server}/render/me/chats"))
            .header("X-Render-Worker", crate::bot::worker(name))
            .bearer_auth(token)
            .send()
            .map_err(|e| Refused::Network(e.to_string()))?;
        crate::net::json::<Vec<Chat>>(status(response)?).map_err(Refused::Network)
    })
}

#[derive(Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(tag = "status", rename_all = "lowercase")]
pub enum Paired {
    Waiting,
    Linked {
        token: String,
        #[serde(default)]
        who: String,
    },
    Gone,
    Throttled,
}

impl std::fmt::Debug for Paired {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Waiting => "Waiting",
            Self::Linked { .. } => "Linked([redacted])",
            Self::Gone => "Gone",
            Self::Throttled => "Throttled",
        })
    }
}

pub fn worker(name: &str) -> String {
    name.bytes().map(|byte| if byte.is_ascii_graphic() && byte != b'%' || byte == b' ' { char::from(byte).to_string() } else { format!("%{byte:02X}") }).collect()
}

fn authorized(server: &str) -> Result<reqwest::blocking::Client, Refused> {
    crate::net::server(server).map_err(Refused::Said)?;
    client()
}

pub(crate) fn client() -> Result<reqwest::blocking::Client, Refused> {
    static SHARED: std::sync::OnceLock<Result<reqwest::blocking::Client, String>> = std::sync::OnceLock::new();
    SHARED
        .get_or_init(|| {
            let builder = reqwest::blocking::Client::builder().redirect(reqwest::redirect::Policy::none());
            // The test servers live on loopback, including deliberately
            // closed ports. A system proxy can turn a refused socket into HTTP 503.
            #[cfg(test)]
            let builder = builder.no_proxy();
            builder
                .connect_timeout(CONNECT_PATIENCE)
                .timeout(PATIENCE)
                .tcp_keepalive(KEEP_ALIVE)
                .pool_idle_timeout(IDLE_KEPT)
                .user_agent(ENGINE)
                .build()
                .map_err(|e| e.to_string())
        })
        .clone()
        .map_err(Refused::Network)
}

fn transient(refused: &Refused) -> bool {
    match refused {
        Refused::Network(_) => true,
        Refused::Said(code) => matches!(code.as_str(), "502" | "503" | "504"),
        Refused::NotThere => false,
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Link {
    pub answered: Option<i64>,
    pub refused: Option<(i64, Refused)>,
    pub retries: u32,
    pub asked: u32,
}

fn link() -> &'static std::sync::Mutex<Link> {
    static LINK: std::sync::OnceLock<std::sync::Mutex<Link>> = std::sync::OnceLock::new();
    LINK.get_or_init(std::sync::Mutex::default)
}

pub fn link_state() -> Link {
    link().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone()
}

fn noted(change: impl FnOnce(&mut Link)) {
    change(&mut link().lock().unwrap_or_else(|poisoned| poisoned.into_inner()));
}

fn clock() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64)
}

fn twice<T>(mut call: impl FnMut() -> Result<T, Refused>) -> Result<T, Refused> {
    noted(|link| link.asked += 1);
    let outcome = match call() {
        Err(first) if transient(&first) => {
            noted(|link| link.retries += 1);
            std::thread::sleep(RETRY_AFTER);
            call()
        }
        done => done,
    };
    match &outcome {
        Ok(_) | Err(Refused::NotThere) => noted(|link| link.answered = Some(clock())),
        Err(Refused::Said(code)) => noted(|link| {
            link.answered = Some(clock());
            link.refused = Some((clock(), Refused::Said(code.clone())));
        }),
        Err(refused) => noted(|link| link.refused = Some((clock(), refused.clone()))),
    }
    outcome
}

fn status(response: reqwest::blocking::Response) -> Result<reqwest::blocking::Response, Refused> {
    match response.status().as_u16() {
        200..=299 => Ok(response),
        404 => Err(Refused::NotThere),
        code => Err(Refused::Said(format!("{code}"))),
    }
}

pub fn hello(server: &str, token: &str, name: &str) -> Result<Hello, Refused> {
    let mut request = authorized(server)?
        .get(format!("{server}/render/hello"))
        .header("X-Render-Worker", crate::bot::worker(name))
        .query(&[("engine", ENGINE)]);
    if !token.is_empty() {
        request = request.bearer_auth(token);
    }
    let response = request.send().map_err(|e| Refused::Network(e.to_string()))?;
    crate::net::json::<Hello>(status(response)?).map_err(Refused::Network)
}

pub fn pair(server: &str, name: &str) -> Result<Pairing, Refused> {
    let response = authorized(server)?
        .post(format!("{server}/render/pair"))
        .json(&serde_json::json!({
            "name": name,
            "os": std::env::consts::OS,
            "arch": std::env::consts::ARCH,
            "cores": std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1),
            "build": BUILD,
        }))
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    crate::net::json::<Pairing>(status(response)?).map_err(Refused::Network)
}

pub fn paired(server: &str, code: &str) -> Result<Paired, Refused> {
    let response = authorized(server)?
        .get(format!("{server}/render/pair/{}", crate::net::segment(code).map_err(Refused::Said)?))
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    match response.status().as_u16() {
        404 => return Ok(Paired::Gone),
        429 => return Ok(Paired::Throttled),
        _ => {}
    }
    crate::net::json::<Paired>(status(response)?).map_err(Refused::Network)
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct Me {
    pub telegram_id: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub avatar: bool,
    #[serde(default = "yes")]
    pub telegram: bool,
    #[serde(default)]
    pub player: Option<i64>,
}

fn yes() -> bool {
    true
}

pub fn link_telegram(server: &str, token: &str, name: &str) -> Result<Pairing, Refused> {
    let response = authorized(server)?
        .post(format!("{server}/render/me/telegram"))
        .header("X-Render-Worker", crate::bot::worker(name))
        .bearer_auth(token)
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    crate::net::json::<Pairing>(status(response)?).map_err(Refused::Network)
}

pub fn me(server: &str, token: &str, name: &str) -> Result<Me, Refused> {
    let response = authorized(server)?
        .get(format!("{server}/render/me"))
        .header("X-Render-Worker", crate::bot::worker(name))
        .bearer_auth(token)
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    crate::net::json::<Me>(status(response)?).map_err(Refused::Network)
}

#[derive(Debug, Default, serde::Deserialize)]
struct Present {
    #[serde(default)]
    online: Option<u32>,
}

pub fn presence(server: &str, token: &str, name: &str) -> Result<Option<u32>, Refused> {
    let response = authorized(server)?
        .post(format!("{server}/render/me/presence"))
        .header("X-Render-Worker", crate::bot::worker(name))
        .bearer_auth(token)
        .timeout(Duration::from_secs(4))
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    let text = crate::net::text(status(response)?, 64 * 1024).map_err(Refused::Network)?;
    Ok(serde_json::from_str::<Present>(&text).unwrap_or_default().online)
}

pub fn avatar(server: &str, token: &str, name: &str) -> Result<Vec<u8>, Refused> {
    let response = authorized(server)?
        .get(format!("{server}/render/me/avatar"))
        .header("X-Render-Worker", crate::bot::worker(name))
        .bearer_auth(token)
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    crate::net::body(status(response)?, crate::net::IMAGE_LIMIT).map_err(Refused::Network)
}

type CommunityKey = ([u8; 32], Option<i64>, bool);
type CachedCommunity = (String, std::sync::Arc<crate::community::wire::Community>);

#[derive(Default)]
struct CommunityCache {
    generation: u64,
    values: HashMap<CommunityKey, CachedCommunity>,
}

impl CommunityCache {
    fn forget(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.values.clear();
    }

    fn remember(&mut self, generation: u64, key: CommunityKey, entry: Option<CachedCommunity>) {
        if self.generation != generation { return; }
        if let Some(value) = entry {
            if self.values.len() >= 16 && !self.values.contains_key(&key) { self.values.clear(); }
            self.values.insert(key, value);
        } else {
            self.values.remove(&key);
        }
    }
}

fn kept_community() -> &'static std::sync::Mutex<CommunityCache> {
    static KEPT: std::sync::OnceLock<std::sync::Mutex<CommunityCache>> = std::sync::OnceLock::new();
    KEPT.get_or_init(std::sync::Mutex::default)
}

fn community_key(server: &str, token: &str, chat: Option<i64>, scope: bool) -> CommunityKey {
    use sha2::{Digest, Sha256};
    let digest = Sha256::new().chain_update((server.len() as u64).to_le_bytes())
        .chain_update(server.as_bytes()).chain_update(token.as_bytes()).finalize();
    (digest.into(), chat, scope)
}

pub(crate) fn forget_community() {
    kept_community().lock().unwrap_or_else(std::sync::PoisonError::into_inner).forget();
}

pub fn community(server: &str, token: &str, name: &str, chat: Option<i64>) -> Result<crate::community::wire::Community, Refused> {
    community_scoped(server, token, name, chat, false)
}

pub fn community_scoped(server: &str, token: &str, name: &str, chat: Option<i64>, server_scope: bool) -> Result<crate::community::wire::Community, Refused> {
    let whose = community_key(server, token, chat, server_scope);
    let generation = kept_community().lock().unwrap_or_else(std::sync::PoisonError::into_inner).generation;
    twice(|| {
        let mut request = if token.is_empty() {
            authorized(server)?.get(format!("{server}/render/community/feed"))
        } else {
            authorized(server)?.get(format!("{server}/render/community")).header("X-Render-Worker", crate::bot::worker(name)).bearer_auth(token)
        };
        if server_scope && !token.is_empty() {
            request = request.query(&[("scope", "server")]);
        }
        if let Some(chat) = chat.filter(|_| !token.is_empty()) {
            request = request.query(&[("chat", chat)]);
        }
        let had = kept_community().lock().unwrap_or_else(|poisoned| poisoned.into_inner()).values.get(&whose).cloned();
        if let Some((tag, _)) = &had {
            request = request.header(reqwest::header::IF_NONE_MATCH, tag);
        }
        let response = request.send().map_err(|e| Refused::Network(e.to_string()))?;
        if response.status() == reqwest::StatusCode::NOT_MODIFIED {
            return had.map(|(_, body)| (*body).clone()).ok_or_else(|| Refused::Said("304".to_owned()));
        }
        let tag = response.headers().get(reqwest::header::ETAG).and_then(|tag| tag.to_str().ok()).map(str::to_owned);
        let body: crate::community::wire::Community = crate::net::json(status(response)?).map_err(Refused::Network)?;
        let entry = tag.map(|tag| (tag, std::sync::Arc::new(body.clone())));
        kept_community().lock().unwrap_or_else(std::sync::PoisonError::into_inner)
            .remember(generation, whose, entry);
        Ok(body)
    })
}

#[derive(Debug, Clone, Default, serde::Deserialize)]
struct Rivals {
    #[serde(default)]
    rivals: Vec<JobRival>,
}

pub fn map_by_hash(server: &str, token: &str, name: &str, hash: &str) -> Result<serde_json::Value, Refused> {
    let response = authorized(server)?.get(format!("{server}/render/maps/lookup/{}", crate::net::segment(hash).map_err(Refused::Said)?)).header("X-Render-Worker", crate::bot::worker(name)).bearer_auth(token).send().map_err(|e| Refused::Network(e.to_string()))?;
    crate::net::json(status(response)?).map_err(Refused::Network)
}

pub fn map_rivals(server: &str, token: &str, name: &str, beatmap: u64, from_chat: bool) -> Result<Vec<JobRival>, Refused> {
    let request = authorized(server)?.get(format!("{server}/render/maps/{beatmap}/rivals")).header("X-Render-Worker", crate::bot::worker(name)).bearer_auth(token).query(&[("board", if from_chat { "chat" } else { "global" })]);
    let response = request.send().map_err(|e| Refused::Network(e.to_string()))?;
    let found: Rivals = crate::net::json(status(response)?).map_err(Refused::Network)?;
    Ok(found.rivals)
}

pub fn map_board(server: &str, token: &str, name: &str, chat: Option<i64>, beatmap: u64, fresh: bool) -> Result<crate::community::wire::MapBoard, Refused> {
    let asking = if fresh { long(server, BOARD_PATIENCE)? } else { authorized(server)? };
    let mut request = asking.get(format!("{server}/render/maps/{beatmap}/board")).header("X-Render-Worker", crate::bot::worker(name)).bearer_auth(token).query(&[("sync", if fresh { "1" } else { "0" })]);
    if let Some(chat) = chat {
        request = request.query(&[("chat", chat)]);
    }
    let response = request.send().map_err(|e| Refused::Network(e.to_string()))?;
    crate::net::json(status(response)?).map_err(Refused::Network)
}

pub fn donate(server: &str, token: &str, name: &str, replay: Vec<u8>) -> Result<bool, Refused> {
    let response = long(server, DONATE_PATIENCE)?
        .post(format!("{server}/render/me/replay"))
        .header("X-Render-Worker", crate::bot::worker(name))
        .header("Content-Type", "application/octet-stream")
        .bearer_auth(token)
        .body(replay)
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    let answer: serde_json::Value = crate::net::json(status(response)?).map_err(Refused::Network)?;
    Ok(answer.get("known").and_then(|known| known.as_bool()).unwrap_or(false))
}

pub fn played(server: &str, token: &str, name: &str) -> Result<(), Refused> {
    let response = authorized(server)?
        .post(format!("{server}/render/me/played"))
        .header("X-Render-Worker", crate::bot::worker(name))
        .bearer_auth(token)
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    status(response).map(|_| ())
}

pub fn witnessed(server: &str, token: &str, name: &str, play: &crate::witness::Told) -> Result<(), Refused> {
    let response = authorized(server)?
        .post(format!("{server}/render/me/play"))
        .header("X-Render-Worker", crate::bot::worker(name))
        .bearer_auth(token)
        .json(play)
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    status(response).map(|_| ())
}

pub fn local_scores(server: &str, token: &str, name: &str, scores: &[crate::history::LocalScore]) -> Result<u32, Refused> {
    #[derive(serde::Deserialize)]
    struct Kept {
        kept: u32,
    }
    let response = authorized(server)?
        .post(format!("{server}/render/me/history"))
        .header("X-Render-Worker", crate::bot::worker(name))
        .bearer_auth(token)
        .json(&serde_json::json!({ "scores": scores }))
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    let kept: Kept = crate::net::json(status(response)?).map_err(Refused::Network)?;
    Ok(kept.kept)
}

pub fn send_play(server: &str, token: &str, name: &str, replay: &str, chat: Option<i64>) -> Result<dossier_hud::Sent, Refused> {
    let response = authorized(server)?
        .post(format!("{server}/render/me/play/send"))
        .header("X-Render-Worker", crate::bot::worker(name))
        .bearer_auth(token)
        .json(&serde_json::json!({ "replay": replay, "chat": chat }))
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    crate::net::json(status(response)?).map_err(Refused::Network)
}

pub fn witness_session(server: &str, token: &str, name: &str, sitting: &crate::witness::Sitting) -> Result<(), Refused> {
    let response = authorized(server)?
        .post(format!("{server}/render/me/session"))
        .header("X-Render-Worker", crate::bot::worker(name))
        .bearer_auth(token)
        .json(sitting)
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    status(response).map(|_| ())
}

pub fn wear_title(server: &str, token: &str, name: &str, chat: Option<i64>, code: Option<&str>) -> Result<(), Refused> {
    let response = authorized(server)?
        .post(format!("{server}/render/me/title"))
        .header("X-Render-Worker", crate::bot::worker(name))
        .bearer_auth(token)
        .json(&serde_json::json!({ "chat": chat, "code": code }))
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    status(response).map(|_| ())
}

pub fn card(server: &str, token: &str, name: &str, chat: Option<i64>) -> Result<crate::community::wire::Card, Refused> {
    twice(|| {
        let mut request = authorized(server)?.get(format!("{server}/render/me/card")).header("X-Render-Worker", crate::bot::worker(name)).bearer_auth(token);
        if let Some(chat) = chat {
            request = request.query(&[("chat", chat)]);
        }
        let response = request.send().map_err(|e| Refused::Network(e.to_string()))?;
        crate::net::json(status(response)?).map_err(Refused::Network)
    })
}

pub fn share_card(server: &str, token: &str, name: &str, card: &crate::community::wire::Card) -> Result<(), Refused> {
    let mut payload = serde_json::to_value(card).map_err(|error| Refused::Network(error.to_string()))?;
    if let Some(fields) = payload.as_object_mut() {
        fields.remove("country_rank_samples");
        fields.remove("country_rank_history");
    }
    let response = authorized(server)?
        .post(format!("{server}/render/me/profile"))
        .header("X-Render-Worker", crate::bot::worker(name))
        .bearer_auth(token)
        .json(&payload)
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    status(response).map(|_| ())
}

pub fn person(server: &str, token: &str, name: &str, chat: i64, id: i64) -> Result<crate::community::wire::Me, Refused> {
    twice(|| {
        let response = authorized(server)?
            .get(format!("{server}/render/community/person"))
            .header("X-Render-Worker", crate::bot::worker(name))
            .bearer_auth(token)
            .query(&[("chat", chat), ("id", id)])
            .send()
            .map_err(|e| Refused::Network(e.to_string()))?;
        crate::net::json(status(response)?).map_err(Refused::Network)
    })
}

pub fn players(server: &str, token: &str, name: &str) -> Result<crate::community::wire::Everyone, Refused> {
    twice(|| {
        let response = authorized(server)?
            .get(format!("{server}/render/players"))
            .header("X-Render-Worker", crate::bot::worker(name))
            .bearer_auth(token)
            .send()
            .map_err(|e| Refused::Network(e.to_string()))?;
        crate::net::json(status(response)?).map_err(Refused::Network)
    })
}

pub fn player(server: &str, token: &str, name: &str, id: i64) -> Result<crate::community::wire::Me, Refused> {
    twice(|| {
        let response = authorized(server)?
            .get(format!("{server}/render/players/{id}"))
            .header("X-Render-Worker", crate::bot::worker(name))
            .bearer_auth(token)
            .send()
            .map_err(|e| Refused::Network(e.to_string()))?;
        crate::net::json(status(response)?).map_err(Refused::Network)
    })
}

pub fn pinned(server: &str, token: &str, name: &str) -> Result<crate::community::wire::Pin, Refused> {
    twice(|| {
        let response = authorized(server)?
            .get(format!("{server}/render/me/pin"))
            .header("X-Render-Worker", crate::bot::worker(name))
            .bearer_auth(token)
            .send()
            .map_err(|e| Refused::Network(e.to_string()))?;
        crate::net::json(status(response)?).map_err(Refused::Network)
    })
}

pub fn pin(server: &str, token: &str, name: &str, chat: i64) -> Result<crate::community::wire::Pin, Refused> {
    let response = authorized(server)?
        .post(format!("{server}/render/me/pin"))
        .header("X-Render-Worker", crate::bot::worker(name))
        .bearer_auth(token)
        .json(&serde_json::json!({"chat": chat}))
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    match response.status().as_u16() {
        200..=299 | 409 => crate::net::json(response).map_err(Refused::Network),
        _ => status(response).and_then(|response| crate::net::json(response).map_err(Refused::Network)),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Friends {
    Listed(Vec<crate::community::wire::Friend>),
    Need(String),
}

pub fn friends(server: &str, token: &str, name: &str) -> Result<Friends, Refused> {
    twice(|| {
        let response = authorized(server)?
            .get(format!("{server}/render/me/friends"))
            .header("X-Render-Worker", crate::bot::worker(name))
            .bearer_auth(token)
            .send()
            .map_err(|e| Refused::Network(e.to_string()))?;
        if response.status().as_u16() == 409 {
            let said: serde_json::Value = crate::net::json(response).map_err(Refused::Network)?;
            return Ok(Friends::Need(said.get("need").and_then(|need| need.as_str()).unwrap_or("link").to_owned()));
        }
        let said: crate::community::wire::Friends = crate::net::json(status(response)?).map_err(Refused::Network)?;
        Ok(Friends::Listed(said.friends))
    })
}

struct Counted<R> {
    inner: R,
    done: u64,
    tell: Box<dyn FnMut(u64) + Send>,
}

impl<R: std::io::Read> std::io::Read for Counted<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.done += n as u64;
        (self.tell)(self.done);
        Ok(n)
    }
}

pub const UPLOAD_BROKEN: &str = "connection lost during upload";
const UPLOAD_AGAIN: Duration = Duration::from_secs(3);

fn upload(
    route: &str,
    server: &str,
    token: &str,
    name: &str,
    file: &std::path::Path,
    meta: &serde_json::Value,
    tell: impl FnMut(u64) + Send + 'static,
) -> Result<Sent, Refused> {
    let tell = std::sync::Arc::new(std::sync::Mutex::new(tell));
    let mut tries = 0;
    loop {
        tries += 1;
        let opened = std::fs::File::open(file).map_err(|e| Refused::Network(e.to_string()))?;
        let size = opened.metadata().map_err(|e| Refused::Network(e.to_string()))?.len();
        if route == "send" {
            crate::telegram_video::check_size(size, 0).map_err(Refused::Said)?;
        }
        let told = tell.clone();
        let body = reqwest::blocking::Body::sized(Counted { inner: opened, done: 0, tell: Box::new(move |done| (told.lock().unwrap_or_else(|poisoned| poisoned.into_inner()))(done)) }, size);
        let sent = long(server, Duration::from_secs(1800))?
            .post(format!("{server}/render/{route}"))
            .header("X-Render-Worker", crate::bot::worker(name))
            .header("X-Render-Meta", meta.to_string())
            .header("Content-Type", "video/mp4")
            .bearer_auth(token)
            .body(body)
            .send();
        let response = match sent {
            Ok(response) => response,
            Err(broken) if (broken.is_body() || broken.is_request()) && !broken.is_timeout() => {
                if tries < 2 {
                    std::thread::sleep(UPLOAD_AGAIN);
                    continue;
                }
                return Err(Refused::Network(UPLOAD_BROKEN.to_owned()));
            }
            Err(other) => return Err(Refused::Network(other.to_string())),
        };
        if response.status().as_u16() == 413 {
            return Err(Refused::Said("too large".to_owned()));
        }
        return crate::net::json(status(response)?).map_err(Refused::Network);
    }
}

pub fn send(server: &str, token: &str, name: &str, file: &std::path::Path, meta: &serde_json::Value, tell: impl FnMut(u64) + Send + 'static) -> Result<Sent, Refused> {
    upload("send", server, token, name, file, meta, tell)
}

pub fn share_upload(server: &str, token: &str, name: &str, file: &std::path::Path, meta: &serde_json::Value, tell: impl FnMut(u64) + Send + 'static) -> Result<Sent, Refused> {
    upload("videos", server, token, name, file, meta, tell)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Deserialize)]
pub struct Sent {
    #[serde(default, rename = "message_id")]
    pub message: i64,
    #[serde(default)]
    pub video: Option<u64>,
}

pub fn video_ready(server: &str, token: &str, name: &str, video: u64) -> Result<bool, Refused> {
    let response = long(server, INBOX_PATIENCE)?
        .get(format!("{server}/render/videos/{video}"))
        .header("X-Render-Worker", crate::bot::worker(name))
        .bearer_auth(token)
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    match response.status().as_u16() {
        200 => Ok(true),
        404 | 410 => Ok(false),
        _ => Err(Refused::Said(response.status().to_string())),
    }
}

const INBOX_PATIENCE: Duration = Duration::from_secs(20);
const VIDEO_PATIENCE: Duration = Duration::from_secs(3600);

pub fn receivers(server: &str, token: &str, name: &str) -> Result<Vec<crate::inbox::Face>, Refused> {
    let response = long(server, INBOX_PATIENCE)?
        .get(format!("{server}/render/videos/receivers"))
        .header("X-Render-Worker", crate::bot::worker(name))
        .bearer_auth(token)
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    crate::net::json::<crate::inbox::Receivers>(status(response)?).map(|found| found.people).map_err(Refused::Network)
}

pub fn video_replay(server: &str, token: &str, name: &str, video: u64, replay: Vec<u8>) -> Result<(), Refused> {
    let response = long(server, DONATE_PATIENCE)?
        .put(format!("{server}/render/videos/{video}/replay"))
        .header("X-Render-Worker", crate::bot::worker(name))
        .header("Content-Type", "application/octet-stream")
        .bearer_auth(token)
        .body(replay)
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    status(response).map(|_| ())
}

pub fn share(server: &str, token: &str, name: &str, video: u64, to: &[i64]) -> Result<crate::inbox::Shared, Refused> {
    let response = long(server, INBOX_PATIENCE)?
        .post(format!("{server}/render/videos/{video}/share"))
        .header("X-Render-Worker", crate::bot::worker(name))
        .bearer_auth(token)
        .json(&serde_json::json!({ "to": to }))
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    crate::net::json(status(response)?).map_err(Refused::Network)
}

pub fn inbox(server: &str, token: &str, name: &str) -> Result<crate::inbox::Inbox, Refused> {
    let response = long(server, INBOX_PATIENCE)?
        .get(format!("{server}/render/me/inbox"))
        .header("X-Render-Worker", crate::bot::worker(name))
        .bearer_auth(token)
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    crate::net::json(status(response)?).map_err(Refused::Network)
}

pub fn accept(server: &str, token: &str, name: &str, from: &str) -> Result<String, Refused> {
    let response = long(server, INBOX_PATIENCE)?
        .post(format!("{server}/render/me/accept"))
        .header("X-Render-Worker", crate::bot::worker(name))
        .bearer_auth(token)
        .json(&serde_json::json!({ "from": from }))
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    let answer: serde_json::Value = crate::net::json(status(response)?).map_err(Refused::Network)?;
    Ok(answer.get("accept").and_then(|said| said.as_str()).unwrap_or(from).to_owned())
}

fn inbox_bytes(server: &str, token: &str, name: &str, id: u64, what: &str) -> Result<Vec<u8>, Refused> {
    let response = long(server, DONATE_PATIENCE)?
        .get(format!("{server}/render/inbox/{id}/{what}"))
        .header("X-Render-Worker", crate::bot::worker(name))
        .bearer_auth(token)
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    crate::net::body(status(response)?, if what == "thumb" { crate::net::IMAGE_LIMIT } else { crate::net::REPLAY_LIMIT }).map_err(Refused::Network)
}

pub fn inbox_thumb(server: &str, token: &str, name: &str, id: u64) -> Result<Vec<u8>, Refused> {
    inbox_bytes(server, token, name, id, "thumb")
}

pub fn inbox_replay(server: &str, token: &str, name: &str, id: u64) -> Result<Vec<u8>, Refused> {
    inbox_bytes(server, token, name, id, "replay")
}

pub fn inbox_video(server: &str, token: &str, name: &str, id: u64, into: &std::path::Path, mut tell: impl FnMut(u64, u64) -> bool) -> Result<u64, Refused> {
    use sha2::{Digest, Sha256};

    let mut response = status(
        long(server, VIDEO_PATIENCE)?
            .get(format!("{server}/render/inbox/{id}/video"))
            .header("X-Render-Worker", crate::bot::worker(name))
            .bearer_auth(token)
            .send()
            .map_err(|e| Refused::Network(e.to_string()))?,
    )?;
    let total = response.content_length().unwrap_or(0);
    if total > crate::net::VIDEO_LIMIT { return Err(Refused::Said("too large".to_owned())); }
    let expected = response.headers().get("x-content-sha256").and_then(|value| value.to_str().ok()).unwrap_or("").to_owned();
    if let Some(folder) = into.parent() {
        std::fs::create_dir_all(folder).map_err(|e| Refused::Network(e.to_string()))?;
    }
    let part = into.with_extension("part");
    let copied = (|| {
        use std::io::{Read, Write};
        let mut out = std::fs::File::create(&part).map_err(|e| Refused::Network(e.to_string()))?;
        let mut written = 0u64;
        let mut digest = Sha256::new();
        let mut bytes = vec![0u8; 256 * 1024];
        loop {
            let count = response.read(&mut bytes).map_err(|e| Refused::Network(e.to_string()))?;
            if count == 0 {
                break;
            }
            if written + count as u64 > crate::net::VIDEO_LIMIT {
                return Err(Refused::Said("too large".to_owned()));
            }
            out.write_all(&bytes[..count]).map_err(|e| Refused::Network(e.to_string()))?;
            digest.update(&bytes[..count]);
            written += count as u64;
            if !tell(written, total) {
                return Err(Refused::Said("stopped".to_owned()));
            }
        }
        if written == 0 || (total > 0 && written < total) {
            return Err(Refused::Network("the video came short".to_owned()));
        }
        if !expected.is_empty() && format!("{:x}", digest.finalize()) != expected {
            return Err(Refused::Network("the video checksum does not match".to_owned()));
        }
        out.sync_all().map_err(|e| Refused::Network(e.to_string()))?;
        drop(out);
        std::fs::rename(&part, into).map_err(|e| Refused::Network(e.to_string()))?;
        Ok(written)
    })();
    if copied.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    copied
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct Restore {
    pub state: String,
}

pub fn inbox_restore(server: &str, token: &str, name: &str, id: u64, start: bool) -> Result<Restore, Refused> {
    let request = if start {
        long(server, INBOX_PATIENCE)?.post(format!("{server}/render/inbox/{id}/restore"))
    } else {
        long(server, INBOX_PATIENCE)?.get(format!("{server}/render/inbox/{id}/restore"))
    };
    let response = request.header("X-Render-Worker", crate::bot::worker(name))
        .bearer_auth(token)
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    crate::net::json(status(response)?).map_err(Refused::Network)
}

pub fn replays_state(server: &str, token: &str, name: &str) -> Result<crate::mixed::State, Refused> {
    let response = long(server, INBOX_PATIENCE)?
        .get(format!("{server}/render/me/replays"))
        .header("X-Render-Worker", crate::bot::worker(name))
        .bearer_auth(token)
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    crate::net::json(status(response)?).map_err(Refused::Network)
}

pub fn replays_switch(server: &str, token: &str, name: &str, on: bool) -> Result<crate::mixed::State, Refused> {
    let response = long(server, INBOX_PATIENCE)?
        .post(format!("{server}/render/me/replays"))
        .header("X-Render-Worker", crate::bot::worker(name))
        .bearer_auth(token)
        .json(&serde_json::json!({ "on": on }))
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    crate::net::json(status(response)?).map_err(Refused::Network)
}

pub fn replay_share(server: &str, token: &str, name: &str, replay: Vec<u8>, meta: &serde_json::Value) -> Result<bool, Refused> {
    let response = long(server, DONATE_PATIENCE)?
        .post(format!("{server}/render/replays"))
        .header("X-Render-Worker", crate::bot::worker(name))
        .header("X-Render-Meta", meta.to_string())
        .header("Content-Type", "application/octet-stream")
        .bearer_auth(token)
        .body(replay)
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    let answer: serde_json::Value = crate::net::json(status(response)?).map_err(Refused::Network)?;
    Ok(answer.get("known").and_then(|known| known.as_bool()).unwrap_or(false))
}

pub fn replays_listed(server: &str, token: &str, name: &str, everyone: bool) -> Result<Vec<crate::mixed::Listed>, Refused> {
    let response = long(server, INBOX_PATIENCE)?
        .get(format!("{server}/render/replays"))
        .header("X-Render-Worker", crate::bot::worker(name))
        .bearer_auth(token)
        .query(&[("scope", if everyone { "all" } else { "chat" })])
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    crate::net::json::<crate::mixed::List>(status(response)?).map(|list| list.replays).map_err(Refused::Network)
}

pub fn replay_file(server: &str, token: &str, name: &str, hash: &str) -> Result<Vec<u8>, Refused> {
    let response = long(server, DONATE_PATIENCE)?
        .get(format!("{server}/render/replays/{}", crate::net::segment(hash).map_err(Refused::Said)?))
        .header("X-Render-Worker", crate::bot::worker(name))
        .bearer_auth(token)
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    crate::net::body(status(response)?, crate::net::REPLAY_LIMIT).map_err(Refused::Network)
}

fn inbox_deed(server: &str, token: &str, name: &str, id: u64, what: &str, patience: Duration) -> Result<(), Refused> {
    let response = long(server, patience)?
        .post(format!("{server}/render/inbox/{id}/{what}"))
        .header("X-Render-Worker", crate::bot::worker(name))
        .bearer_auth(token)
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    status(response).map(|_| ())
}

pub fn inbox_telegram(server: &str, token: &str, name: &str, id: u64) -> Result<(), Refused> {
    inbox_deed(server, token, name, id, "telegram", DONATE_PATIENCE)
}

pub fn inbox_seen(server: &str, token: &str, name: &str, id: u64) -> Result<(), Refused> {
    inbox_deed(server, token, name, id, "seen", INBOX_PATIENCE)
}

pub fn inbox_drop(server: &str, token: &str, name: &str, id: u64) -> Result<(), Refused> {
    let response = long(server, INBOX_PATIENCE)?
        .delete(format!("{server}/render/inbox/{id}"))
        .header("X-Render-Worker", crate::bot::worker(name))
        .bearer_auth(token)
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    status(response).map(|_| ())
}

#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
pub struct Job {
    #[serde(deserialize_with = "read_job_id")]
    pub id: String,
    #[serde(default)]
    pub title: String,
    pub beatmap_md5: String,
    #[serde(default)]
    pub beatmapset_id: Option<u64>,
    pub settings: JobLook,
    #[serde(default)]
    pub skin: Option<JobSkin>,
    #[serde(default)]
    pub most: u64,
    #[serde(default)]
    pub leaderboard: Vec<JobRival>,
    #[serde(default)]
    pub upcoming: Vec<QueuedMap>,
}

#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
pub struct JobRival {
    pub name: String,
    pub score: u64,
    #[serde(default)]
    pub stable: Option<u64>,
    #[serde(default)]
    pub standard: Option<u64>,
    #[serde(default)]
    pub accuracy: Option<f64>,
    #[serde(default)]
    pub mods: String,
    #[serde(default)]
    pub avatar: String,
}

#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
pub struct JobLook {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    #[serde(default = "default_volume")]
    pub music: f32,
    #[serde(default = "default_volume")]
    pub hitsounds: f32,
    #[serde(default)]
    pub play: Option<crate::render::Play>,
    #[serde(default)]
    pub pp_counter: Option<bool>,
    #[serde(default)]
    pub strain_graph: Option<bool>,
    #[serde(default)]
    pub leaderboard: Option<bool>,
}

fn default_volume() -> f32 { 0.5 }

#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
pub struct JobSkin {
    pub name: String,
    pub hash: String,
    #[serde(default)]
    pub size: u64,
}

#[derive(Debug, Clone, Default, PartialEq, serde::Deserialize)]
pub struct Farm {
    #[serde(default)]
    pub waiting: u32,
    #[serde(default)]
    pub workers: Vec<FarmWorker>,
    #[serde(default)]
    pub upcoming: Vec<QueuedMap>,
}

#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
pub struct FarmWorker {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub delivered: u32,
    #[serde(default)]
    pub handed_back: u32,
    #[serde(default)]
    pub mine: bool,
}

fn long(server: &str, timeout: Duration) -> Result<reqwest::blocking::Client, Refused> {
    crate::net::server(server).map_err(Refused::Said)?;
    reqwest::blocking::Client::builder().redirect(reqwest::redirect::Policy::none()).timeout(timeout).user_agent(ENGINE).build().map_err(|e| Refused::Network(e.to_string()))
}

pub(crate) fn check_job_id(id: &str) -> Result<(), Refused> {
    if (1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')) {
        Ok(())
    } else {
        Err(Refused::Said("invalid job id".into()))
    }
}

fn read_job_id<'de, D: serde::Deserializer<'de>>(input: D) -> Result<String, D::Error> {
    let id = <String as serde::Deserialize>::deserialize(input)?;
    check_job_id(&id).map_err(serde::de::Error::custom)?;
    Ok(id)
}

pub fn claim(server: &str, token: &str, name: &str, take: bool, wait: Duration) -> Result<Option<Job>, Refused> {
    let response = long(server, wait + Duration::from_secs(15))?
        .post(format!("{server}/render/claim"))
        .header("X-Render-Worker", crate::bot::worker(name))
        .bearer_auth(token)
        .json(&serde_json::json!({"build": BUILD, "take": take, "rulesets": DRAWN_RULESETS, "wait": wait.as_secs_f64()}))
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    if response.status().as_u16() == 204 {
        return Ok(None);
    }
    crate::net::json::<Job>(status(response)?).map(Some).map_err(Refused::Network)
}

pub fn job_file(server: &str, token: &str, name: &str, job: &str, what: &str, into: &std::path::Path) -> Result<u64, Refused> {
    job_file_limited(server, token, name, job, what, into, crate::net::REPLAY_LIMIT)
}

pub fn job_file_limited(server: &str, token: &str, name: &str, job: &str, what: &str, into: &std::path::Path, most: u64) -> Result<u64, Refused> {
    check_job_id(job)?;
    let most = match what {
        "replay" => most.min(crate::net::REPLAY_LIMIT),
        "skin" => most.min(crate::unzip::SKIN.packed),
        _ => return Err(Refused::Said("invalid job file".into())),
    };
    let mut response = long(server, Duration::from_secs(600))?
        .get(format!("{server}/render/job/{job}/{what}"))
        .header("X-Render-Worker", crate::bot::worker(name))
        .bearer_auth(token)
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    if response.status().as_u16() == 409 {
        return Err(Refused::Said("not yours".to_owned()));
    }
    response = status(response)?;
    if response.content_length().is_some_and(|size| size > most) {
        return Err(Refused::Said("the job file is too large".to_owned()));
    }
    if let Some(folder) = into.parent() {
        std::fs::create_dir_all(folder).map_err(|e| Refused::Network(e.to_string()))?;
    }
    let mut part = tempfile::NamedTempFile::new_in(into.parent().unwrap_or(std::path::Path::new(".")))
        .map_err(|e| Refused::Network(e.to_string()))?;
    let written = copy_job_file(&mut response, part.as_file_mut(), most).map_err(|e| Refused::Network(e.to_string()))?;
    part.as_file().sync_all().map_err(|e| Refused::Network(e.to_string()))?;
    part.persist(into).map_err(|e| Refused::Network(e.error.to_string()))?;
    Ok(written)
}

fn copy_job_file(from: &mut impl std::io::Read, into: &mut impl std::io::Write, most: u64) -> std::io::Result<u64> {
    let mut written = 0u64;
    let mut bytes = [0u8; 64 * 1024];
    loop {
        let count = from.read(&mut bytes)?;
        if count == 0 { return Ok(written); }
        written = written.checked_add(count as u64).filter(|size| *size <= most)
            .ok_or_else(|| std::io::Error::other("the job file is too large"))?;
        into.write_all(&bytes[..count])?;
    }
}

pub fn heartbeat(server: &str, token: &str, name: &str, job: &str, progress: &serde_json::Value) -> Result<bool, Refused> {
    check_job_id(job)?;
    let response = authorized(server)?
        .post(format!("{server}/render/job/{job}/heartbeat"))
        .header("X-Render-Worker", crate::bot::worker(name))
        .bearer_auth(token)
        .json(&serde_json::json!({"progress": progress}))
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    match response.status().as_u16() {
        200..=299 => Ok(true),
        409 => Ok(false),
        code => Err(Refused::Said(format!("{code}"))),
    }
}

pub fn deliver(
    server: &str,
    token: &str,
    name: &str,
    job: &Job,
    file: &std::path::Path,
    meta: &serde_json::Value,
    tell: impl FnMut(u64) + Send + 'static,
) -> Result<(), Refused> {
    check_job_id(&job.id)?;
    let opened = std::fs::File::open(file).map_err(|e| Refused::Network(e.to_string()))?;
    let size = opened.metadata().map_err(|e| Refused::Network(e.to_string()))?.len();
    crate::telegram_video::check_size(size, job.most).map_err(Refused::Said)?;
    let body = reqwest::blocking::Body::sized(Counted { inner: opened, done: 0, tell: Box::new(tell) }, size);
    let response = long(server, Duration::from_secs(1800))?
        .post(format!("{server}/render/job/{}/result", job.id))
        .header("X-Render-Worker", crate::bot::worker(name))
        .header("X-Render-Meta", meta.to_string())
        .header("Content-Type", "video/mp4")
        .bearer_auth(token)
        .body(body)
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    match response.status().as_u16() {
        200..=299 => Ok(()),
        413 => Err(Refused::Said("too large".to_owned())),
        409 => Err(Refused::Said("not yours".to_owned())),
        code => Err(Refused::Said(format!("{code}"))),
    }
}

pub fn give_back(server: &str, token: &str, name: &str, job: &str, reason: &str) -> Result<(), Refused> {
    check_job_id(job)?;
    let response = authorized(server)?
        .post(format!("{server}/render/job/{job}/give-back"))
        .header("X-Render-Worker", crate::bot::worker(name))
        .bearer_auth(token)
        .json(&serde_json::json!({"reason": reason}))
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    status(response).map(|_| ())
}

pub fn farm(server: &str, token: &str, name: &str) -> Result<Farm, Refused> {
    let response = authorized(server)?
        .get(format!("{server}/render/farm"))
        .header("X-Render-Worker", crate::bot::worker(name))
        .bearer_auth(token)
        .send()
        .map_err(|e| Refused::Network(e.to_string()))?;
    crate::net::json::<Farm>(status(response)?).map_err(Refused::Network)
}

pub fn pretty(code: &str) -> String {
    let clean: String = code.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    if clean.len() == 8 {
        format!("{}-{}", &clean[..4], &clean[4..])
    } else {
        clean
    }
}

pub fn tidy(code: &str) -> String {
    code.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_device_name_in_any_language_fits_in_the_worker_header() {
        assert_eq!(super::worker("MacBook Pro"), "MacBook Pro");
        assert_eq!(super::worker("дрейк 100%"), "%D0%B4%D1%80%D0%B5%D0%B9%D0%BA 100%25");
        assert!(reqwest::header::HeaderValue::from_str(&super::worker("дрейк старший")).is_ok());
    }

    use super::*;

    #[test]
    fn credentials_and_checkout_email_never_use_plain_http() {
        let insecure = "http://example.org";
        assert!(matches!(me(insecure, "private", "test"), Err(Refused::Said(_))));
        assert!(long(insecure, Duration::from_secs(1)).is_err());
        assert_eq!(checkout(insecure, "private", "test", "plan", "mail@example.org", false).unwrap_err().status, 0);
        assert!(osu_link(insecure, "code").is_empty());
    }

    #[test]
    fn pair_debug_output_never_contains_the_account_token() {
        let linked = Paired::Linked { token: "credential-never-print".into(), who: "player".into() };
        assert!(!format!("{linked:?}").contains("credential-never-print"));
    }

    #[test]
    fn the_community_cache_keys_are_scoped_and_do_not_contain_secrets() {
        let a = community_key("https://a.example", "sensitive", Some(1), false);
        assert_ne!(a, community_key("https://a.example", "other", Some(1), false));
        assert_ne!(a, community_key("https://b.example", "sensitive", Some(1), false));
        assert_ne!(a, community_key("https://a.example", "sensitive", None, false));
        assert!(!format!("{a:?}").contains("sensitive"));
    }

    #[test]
    fn logout_clears_the_feed_and_a_late_response_cannot_restore_it() {
        let mut cache = CommunityCache::default();
        let key = community_key("https://a.example", "old", None, false);
        let started = cache.generation;
        let entry = Some(("etag".into(), Arc::new(Default::default())));
        cache.remember(started, key, entry.clone());
        assert_eq!(cache.values.len(), 1);
        cache.forget();
        assert!(cache.values.is_empty());
        cache.remember(started, key, entry);
        assert!(cache.values.is_empty());
    }

    #[test]
    fn invalid_job_identifiers_are_rejected_on_the_wire_and_before_any_request() {
        for id in ["", ".", "..", "../", "/abs", "a/b", "a\\b", "C:\\", "a?b", "é", "a\n", &"a".repeat(65)] {
            let job = serde_json::json!({"id": id, "beatmap_md5": "a", "settings": {"width": 640, "height": 360, "fps": 30}});
            assert!(serde_json::from_value::<Job>(job).is_err(), "{id:?}");
            assert!(matches!(heartbeat("", "", "", id, &serde_json::Value::Null), Err(Refused::Said(reason)) if reason == "invalid job id"));
            assert!(matches!(give_back("", "", "", id, ""), Err(Refused::Said(reason)) if reason == "invalid job id"));
            assert!(matches!(job_file("", "", "", id, "replay", std::path::Path::new("")), Err(Refused::Said(reason)) if reason == "invalid job id"));
        }
        for id in ["A", "A8_9-ef", &"z".repeat(64)] { check_job_id(id).unwrap(); }
    }

    #[test]
    fn a_job_brings_the_maps_top_and_an_older_job_brings_none() {
        let job: Job = serde_json::from_str(r#"{"id": "j", "beatmap_md5": "a", "settings": {"width": 1920, "height": 1080, "fps": 60}, "leaderboard": [{"name": "mrekk", "score": 52000000, "accuracy": 99.12, "mods": "HD", "avatar": "https://a.ppy.sh/7562902"}, {"name": "lazer", "score": 870000}]}"#).expect("a job");
        assert_eq!(job.leaderboard.len(), 2);
        assert_eq!((job.leaderboard[0].accuracy, job.leaderboard[0].mods.as_str()), (Some(99.12), "HD"));
        assert_eq!((job.leaderboard[1].accuracy, job.leaderboard[1].mods.as_str()), (None, ""));
        assert_eq!((job.leaderboard[0].avatar.as_str(), job.leaderboard[1].avatar.as_str()), ("https://a.ppy.sh/7562902", ""));
        let older: Job = serde_json::from_str(r#"{"id": "j", "beatmap_md5": "a", "settings": {"width": 1920, "height": 1080, "fps": 60}}"#).expect("an older job");
        assert!(older.leaderboard.is_empty());
        assert_eq!((older.settings.music, older.settings.hitsounds), (0.5, 0.5));
        let muted: JobLook = serde_json::from_str(r#"{"width":1920,"height":1080,"fps":60,"music":0,"hitsounds":0.3,"loudness":-16}"#).unwrap();
        assert_eq!((muted.music, muted.hitsounds), (0.0, 0.3));
        assert_eq!((older.settings.pp_counter, older.settings.strain_graph, older.settings.leaderboard), (None, None, None));
        let switched: Job = serde_json::from_str(r#"{"id": "j", "beatmap_md5": "a", "settings": {"width": 1920, "height": 1080, "fps": 60, "pp_counter": true, "strain_graph": true, "leaderboard": false, "play": {"pp_counter": false}}, "upcoming": [{"beatmap_md5": "b", "beatmapset_id": 42}]}"#).expect("switched job");
        assert_eq!((switched.settings.pp_counter, switched.settings.strain_graph, switched.settings.leaderboard), (Some(true), Some(true), Some(false)));
        assert_eq!(switched.settings.play.unwrap().leaderboard, true, "older play blocks without leaderboard default to showing it");
        assert_eq!(switched.upcoming, vec![QueuedMap { beatmap_md5: "b".into(), beatmapset_id: Some(42) }]);
        let hello: Hello = serde_json::from_str(r#"{"waiting": 2, "upcoming": [{"beatmap_md5": "c"}]}"#).expect("hello with upcoming");
        assert_eq!(hello.upcoming, vec![QueuedMap { beatmap_md5: "c".into(), beatmapset_id: None }]);
    }

    #[test]
    fn other_players_badges_are_read_by_player_and_a_broken_answer_gives_none() {
        let worn = worn_of(r#"{"badges": {"7": {"rank": 2, "stage": 3, "title": {"offer": "x", "name": "Комиссар", "rank": 2}}, "9": {"rank": null, "stage": 1, "title": null}, "oops": {"rank": 1}}}"#);
        assert_eq!(worn.len(), 2);
        assert_eq!((worn[&7].rank, worn[&7].stage, worn[&7].title.as_ref().map(|title| title.name.as_str())), (Some(2), 3, Some("Комиссар")));
        assert!(worn[&9].rank.is_none() && worn[&9].title.is_none());
        assert!(worn_of("not json").is_empty());
        let tinted = worn_of(r#"{"badges": {"7": {"rank": 1, "stage": 2}}, "title_tints": {"7": {"rank": 1, "stage": 2}, "11": {"rank": 2, "stage": 4}}}"#);
        assert_eq!((tinted[&7].title_tint, tinted[&7].title_stage), (Some(1), 2));
        assert_eq!((tinted[&11].rank, tinted[&11].title_tint, tinted[&11].title_stage), (None, Some(2), 4));
        let former = worn_of(r#"{"badges": {"15": {"rank": null, "name_rank": 2, "stage": 3, "title": null, "active": false}}}"#);
        assert_eq!(former[&15].rank, None);
        assert_eq!(former[&15].colour_rank(), Some(2));
        assert_eq!(former[&15].stage, 3);
        assert!(former[&15].title.is_none());
    }
    use std::io::{Read, Write};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    const BUSY: &str = "HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
    const EMPTY_LIST: &str = "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n[]";
    const NOT_KNOWN: &str = "HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
    const NO_ONE: &str = "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";

    fn serve(answers: Vec<&'static str>) -> (String, Arc<AtomicUsize>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let count = Arc::new(AtomicUsize::new(0));
        let seen = count.clone();
        std::thread::spawn(move || {
            for answer in answers {
                let Ok((mut stream, _)) = listener.accept() else { return };
                let mut buffer = [0u8; 4096];
                let _ = stream.read(&mut buffer);
                seen.fetch_add(1, Ordering::SeqCst);
                let _ = stream.write_all(answer.as_bytes());
            }
        });
        (address, count)
    }

    #[test]
    fn authorized_requests_stop_at_redirects_for_both_clients() {
        const REDIRECT: &str = "HTTP/1.1 307 Temporary Redirect\r\nLocation: /other\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        let (server, asked) = serve(vec![REDIRECT, REDIRECT]);
        assert_eq!(chats(&server, "token", "device"), Err(Refused::Said("307".into())));
        assert_eq!(asked.load(Ordering::SeqCst), 1);
        assert!(matches!(inbox_thumb(&server, "token", "device", 1), Err(Refused::Said(code)) if code == "307"));
        assert_eq!(asked.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn an_oversized_chunked_replay_is_never_published() {
        let (server, _) = serve(vec!["HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n3\r\nabc\r\n3\r\ndef\r\n0\r\n\r\n"]);
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("play.osr");
        std::fs::write(&file, b"previous").unwrap();
        let why = job_file_limited(&server, "token", "device", "123", "replay", &file, 5).unwrap_err();
        assert!(why.to_string().contains("too large"));
        assert_eq!(std::fs::read(&file).unwrap(), b"previous");
        assert_eq!(std::fs::read_dir(root.path()).unwrap().count(), 1);
    }

    #[test]
    fn presence_accepts_an_empty_acknowledgement_and_does_not_retry_a_failed_beat() {
        let (server, asked) = serve(vec!["HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n"]);
        assert_eq!(presence(&server, "token", "device"), Ok(None));
        assert_eq!(asked.load(Ordering::SeqCst), 1);
        let (server, asked) = serve(vec![BUSY]);
        assert_eq!(presence(&server, "token", "device"), Err(Refused::Said("503".into())));
        assert_eq!(asked.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_busy_server_is_asked_once_more_and_the_second_answer_is_taken() {
        let (server, asked) = serve(vec![BUSY, EMPTY_LIST]);
        let chats = chats(&server, "token", "device").unwrap();
        assert!(chats.is_empty());
        assert_eq!(asked.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_server_that_stays_busy_gives_up_after_the_second_try() {
        let (server, asked) = serve(vec![BUSY, BUSY, EMPTY_LIST]);
        assert_eq!(chats(&server, "token", "device"), Err(Refused::Said("503".into())));
        assert_eq!(asked.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn an_answer_that_will_not_change_is_not_asked_for_again() {
        let (server, asked) = serve(vec![NOT_KNOWN, EMPTY_LIST]);
        assert_eq!(chats(&server, "token", "device"), Err(Refused::Said("401".into())));
        assert_eq!(asked.load(Ordering::SeqCst), 1);
        let (server, asked) = serve(vec![NO_ONE, EMPTY_LIST]);
        assert_eq!(chats(&server, "token", "device"), Err(Refused::NotThere));
        assert_eq!(asked.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn nobody_listening_is_a_network_failure_that_is_tried_twice_and_comes_back_quickly() {
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let server = format!("http://{}", closed.local_addr().unwrap());
        drop(closed);
        let started = std::time::Instant::now();
        assert!(matches!(chats(&server, "token", "device"), Err(Refused::Network(_))));
        assert!(started.elapsed() < Duration::from_secs(9), "two refused connections must not run into the twelve seconds of patience");
    }

    fn serve_seen(answers: Vec<String>) -> (String, Arc<std::sync::Mutex<Vec<String>>>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
        let heard = seen.clone();
        std::thread::spawn(move || {
            for answer in answers {
                let Ok((mut stream, _)) = listener.accept() else { return };
                let mut head = Vec::new();
                let mut buffer = [0u8; 2048];
                while !head.windows(4).any(|window| window == b"\r\n\r\n") {
                    match stream.read(&mut buffer) {
                        Ok(0) | Err(_) => break,
                        Ok(read) => head.extend_from_slice(&buffer[..read]),
                    }
                }
                heard.lock().unwrap().push(String::from_utf8_lossy(&head).to_string());
                let _ = stream.write_all(answer.as_bytes());
            }
        });
        (address, seen)
    }

    #[test]
    fn an_unchanged_feed_is_asked_for_with_its_tag_and_the_kept_body_is_used_on_not_modified() {
        let body = r#"{"week":7,"group":"Osu Squad"}"#;
        let full = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nETag: \"abc\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        let same = "HTTP/1.1 304 Not Modified\r\nETag: \"abc\"\r\nConnection: close\r\n\r\n".to_owned();
        let changed_body = r#"{"week":8,"group":"Osu Squad"}"#;
        let changed = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nETag: \"def\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{changed_body}", changed_body.len());
        let (server, seen) = serve_seen(vec![full, same, changed]);
        let first = community(&server, "token", "device", Some(-100)).unwrap();
        assert_eq!(first.week, 7);
        let second = community(&server, "token", "device", Some(-100)).unwrap();
        assert_eq!(second, first, "a 304 gives back the body that was kept");
        let third = community(&server, "token", "device", Some(-100)).unwrap();
        assert_eq!(third.week, 8);
        let seen = seen.lock().unwrap();
        assert!(!seen[0].to_ascii_lowercase().contains("if-none-match"), "the first ask carries no tag: {}", seen[0]);
        assert!(seen[1].to_ascii_lowercase().contains("if-none-match: \"abc\""), "{}", seen[1]);
        assert!(seen[2].to_ascii_lowercase().contains("if-none-match: \"abc\""), "{}", seen[2]);
    }

    #[test]
    fn the_feed_is_asked_for_compressed_and_read_back_whole() {
        use std::io::Write as _;
        let body = format!(r#"{{"week":9,"group":"{}"}}"#, "Osu Squad ".repeat(400));
        let mut packed = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        packed.write_all(body.as_bytes()).unwrap();
        let packed = packed.finish().unwrap();
        assert!(packed.len() * 10 < body.len());
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let server = format!("http://{}", listener.local_addr().unwrap());
        let asked = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut head = Vec::new();
            let mut buffer = [0u8; 2048];
            while !head.windows(4).any(|window| window == b"\r\n\r\n") {
                match stream.read(&mut buffer) {
                    Ok(0) | Err(_) => break,
                    Ok(read) => head.extend_from_slice(&buffer[..read]),
                }
            }
            let reply = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Encoding: gzip\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", packed.len());
            stream.write_all(reply.as_bytes()).unwrap();
            stream.write_all(&packed).unwrap();
            String::from_utf8_lossy(&head).to_ascii_lowercase()
        });
        let feed = community(&server, "token", "device", Some(-101)).unwrap();
        assert_eq!(feed.week, 9);
        let head = asked.join().unwrap();
        assert!(head.contains("accept-encoding: gzip"), "{head}");
    }

    #[test]
    fn a_tag_kept_for_one_chat_is_not_sent_for_another() {
        let body = r#"{"week":1}"#;
        let full = format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nETag: \"one\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        let (server, seen) = serve_seen(vec![full.clone(), full]);
        community(&server, "token", "device", Some(-1)).unwrap();
        community(&server, "token", "device", Some(-2)).unwrap();
        assert!(!seen.lock().unwrap()[1].to_ascii_lowercase().contains("if-none-match"));
    }

    #[test]
    fn the_link_remembers_the_last_answer_the_last_refusal_and_the_retries() {
        let before = link_state();
        let (server, _) = serve(vec![BUSY, BUSY]);
        let _ = chats(&server, "token", "device");
        let after = link_state();
        assert!(after.retries >= before.retries + 1);
        assert!(after.asked >= before.asked + 1);
        assert!(matches!(after.refused, Some((_, Refused::Said(ref code))) if code == "503"));
        assert!(after.answered.is_some(), "a 503 is still an answer from the server");
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let gone = format!("http://{}", closed.local_addr().unwrap());
        drop(closed);
        let _ = chats(&gone, "token", "device");
        assert!(matches!(link_state().refused, Some((_, Refused::Network(_)))));
    }

    #[test]
    fn the_one_client_answers_request_after_request() {
        let (server, asked) = serve(vec![EMPTY_LIST, EMPTY_LIST, EMPTY_LIST]);
        for _ in 0..3 {
            assert!(chats(&server, "token", "device").unwrap().is_empty());
        }
        assert_eq!(asked.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn job_download_limits_also_apply_without_a_content_length_header() {
        let mut source = std::io::Cursor::new(b"12345");
        let mut output = Vec::new();
        assert!(copy_job_file(&mut source, &mut output, 4).is_err());
        assert!(output.is_empty());
        source.set_position(0);
        assert_eq!(copy_job_file(&mut source, &mut output, 5).unwrap(), 5);
        assert_eq!(output, b"12345");
    }

    #[test]
    fn a_code_is_shown_in_two_halves_and_read_back_as_one() {
        assert_eq!(pretty("K7QNM4XZ"), "K7QN-M4XZ");
        assert_eq!(tidy("k7qn-m4xz "), "K7QNM4XZ");
        assert_eq!(pretty("abc"), "abc");
    }

    #[test]
    fn the_pairing_answer_is_read_the_way_the_bot_writes_it() {
        let waiting: Paired = serde_json::from_str(r#"{"status": "waiting"}"#).unwrap();
        assert_eq!(waiting, Paired::Waiting);
        let linked: Paired = serde_json::from_str(r#"{"status": "linked", "token": "t"}"#).unwrap();
        assert_eq!(linked, Paired::Linked { token: "t".into(), who: String::new() });
        let gone: Paired = serde_json::from_str(r#"{"status": "gone"}"#).unwrap();
        assert_eq!(gone, Paired::Gone);
    }

    #[test]
    fn the_pairing_offer_is_read_the_way_the_bot_writes_it() {
        let offered: Pairing = serde_json::from_str(
            r#"{"code": "BH5D-W8PR", "link": "https://t.me/OneNineEightFourGlobalBot?start=pair-BH5DW8PR", "expires_in": 600}"#,
        )
        .unwrap();
        assert_eq!(offered.code, "BH5D-W8PR");
        assert!(offered.link.ends_with("pair-BH5DW8PR"));
        assert_eq!(offered.expires_in, 600);
    }
}
