//! Requests to Roblox. A cookie only ever goes to roblox.com, and renewed cookies are kept.
use crate::store::Vault;
use serde_json::{Value, json};
use std::{collections::HashMap, sync::Mutex, time::Duration};
use ureq::{Agent, http::{Method, Request}, tls::{RootCerts, TlsConfig, TlsProvider}};

#[derive(Clone, Debug, PartialEq)]
pub enum Fail { SignedOut, Check, Busy(u64), Offline, Other(String) }
impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Self::SignedOut => write!(f, "Signed out by Roblox"),
            Self::Check => write!(f, "Roblox wants an extra check. Sign in again"),
            Self::Busy(_) => write!(f, "Too many requests, wait a minute"),
            Self::Offline => write!(f, "Could not reach Roblox"),
            Self::Other(s) => write!(f, "{s}"),
        }
    }
}
type Res<T> = Result<T, Fail>;

pub struct Me { pub id: u64, pub user: String, pub name: String, pub cookie: String }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Info { pub id: u64, pub name: String, pub playing: u32 }

/// One running public server. The tokens only lead to a small picture of each player, not to who it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Server { pub id: String, pub playing: u32, pub max: u32, pub ping: u32, pub tokens: Vec<String> }

/// Where somebody is right now. `server` is empty if they do not let others join.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Presence { pub kind: Kind, pub place: u64, pub game: u64, pub server: String }
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Kind { #[default] Offline, Online, Playing, Studio }
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Friend { pub id: u64, pub user: String, pub name: String, pub at: Presence }

struct Reply { status: u16, csrf: Option<String>, ticket: Option<String>, check: bool, wait: u64, reset: u64, cookie: Option<String>, body: Vec<u8> }
impl Reply {
    fn json(&self) -> Value { serde_json::from_slice(&self.body).unwrap_or(Value::Null) }
    fn fail(&self) -> Fail {
        match self.status {
            401 => Fail::SignedOut,
            429 => Fail::Busy(self.wait),
            403 if self.check => Fail::Check,
            s => Fail::Other(self.json()["errors"][0]["message"].as_str().filter(|m| !m.is_empty()).map_or(format!("Roblox answered with error {s}"), |m| format!("Roblox says: {}", clean(m)))),
        }
    }
    fn ok(self) -> Res<Self> { if (200..300).contains(&self.status) { Ok(self) } else { Err(self.fail()) } }
}

pub struct Web { agent: Agent, /// Last request token of every account, so not every request needs two tries.
    csrf: Mutex<HashMap<u64, String>>, pub vault: Vault, /// Only tests use this: all requests go to a local stand-in.
    pub base: Option<String> }

impl Web {
    pub fn new(vault: Vault) -> Self {
        let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build();
        let agent = Agent::config_builder().tls_config(tls).http_status_as_error(false).max_redirects(0).max_redirects_will_error(false)
            .timeout_global(Some(Duration::from_secs(20))).user_agent(concat!("TurtleBoot/", env!("CARGO_PKG_VERSION"))).build().new_agent();
        Self { agent, csrf: Mutex::default(), vault, base: None }
    }
    fn send(&self, method: Method, url: &str, cookie: Option<&str>, csrf: &str, body: Option<&str>) -> Res<Reply> {
        let host = url.strip_prefix("https://").and_then(|u| u.split('/').next()).unwrap_or_default();
        if cookie.is_some() && !host.ends_with(".roblox.com") { return Err(Fail::Other("Blocked a request to a strange address".into())); }
        let url = self.base.as_ref().map_or(url.to_owned(), |b| url.replacen("https:/", b, 1));
        let mut r = Request::builder().method(method.clone()).uri(url);
        if let Some(c) = cookie { r = r.header("Cookie", format!(".ROBLOSECURITY={c}")); }
        if method == Method::POST { r = r.header("Content-Type", "application/json").header("Referer", "https://www.roblox.com/").header("Origin", "https://www.roblox.com").header("X-CSRF-TOKEN", csrf); }
        let sent = if method == Method::POST { r.body(body.unwrap_or("{}").to_owned()).map(|r| self.agent.run(r)) } else { r.body(()).map(|r| self.agent.run(r)) };
        let mut a = sent.map_err(|_| Fail::Other("Not a valid request".into()))?.map_err(|_| Fail::Offline)?;
        let h = |n: &str| a.headers().get(n).and_then(|v| v.to_str().ok()).map(str::to_owned);
        let renewed = a.headers().get_all("set-cookie").iter().filter_map(|v| v.to_str().ok()?.strip_prefix(".ROBLOSECURITY=")?.split(';').next()).find(|v| v.len() > 20).map(str::to_owned);
        Ok(Reply {
            status: a.status().as_u16(), csrf: h("x-csrf-token"), ticket: h("rbx-authentication-ticket"), check: h("rblx-challenge-id").is_some(),
            wait: h("retry-after").and_then(|v| v.parse().ok()).unwrap_or(10), reset: h("x-ratelimit-reset").and_then(|v| v.parse().ok()).unwrap_or(0), cookie: renewed,
            body: a.body_mut().with_config().limit(8 << 20).read_to_vec().map_err(|_| Fail::Offline)?,
        })
    }
    fn get(&self, url: &str) -> Res<Value> { Ok(self.send(Method::GET, url, None, "", None)?.ok()?.json()) }
    /// Request as one saved account.
    fn call(&self, id: u64, method: Method, url: &str, body: Option<&str>) -> Res<Reply> {
        let mut csrf = self.csrf.lock().unwrap().get(&id).cloned().unwrap_or_default();
        let (mut waited, mut tried) = (0, 0);
        loop {
            let cookie = self.vault.get(id).ok_or(Fail::SignedOut)?;
            let r = self.send(method.clone(), url, Some(&cookie), &csrf, body)?;
            if let Some(new) = &r.cookie { self.vault.renew(id, &cookie, new); }
            match (r.status, &r.csrf) {
                // Roblox hands out this token with the first refusal and wants to see it again
                (403, Some(t)) if tried < 2 && *t != csrf && !r.check => { tried += 1; csrf.clone_from(t); self.csrf.lock().unwrap().insert(id, csrf.clone()); }
                (429, _) if waited < 2 && r.wait <= 30 => { waited += 1; std::thread::sleep(Duration::from_secs(r.wait.max(1))); }
                _ => return Ok(r),
            }
        }
    }

    // ---------- accounts ----------
    /// Whose cookie this is. The cookie comes back renewed if Roblox sent a new one.
    pub fn whose(&self, cookie: &str) -> Res<Me> {
        let r = self.send(Method::GET, "https://users.roblox.com/v1/users/authenticated", Some(cookie), "", None)?.ok()?;
        let v = r.json();
        let user = v["name"].as_str().unwrap_or_default().to_owned();
        let name = clean(v["displayName"].as_str().unwrap_or_default());
        Ok(Me { id: v["id"].as_u64().ok_or(Fail::Other("Roblox sent an unknown answer".into()))?, name: if name.is_empty() { user.clone() } else { name }, user, cookie: r.cookie.unwrap_or_else(|| cookie.to_owned()) })
    }
    pub fn check(&self, id: u64) -> Res<()> { self.call(id, Method::GET, "https://users.roblox.com/v1/users/authenticated", None)?.ok().map(drop) }
    /// One-time ticket that lets Roblox start as this account.
    pub fn ticket(&self, id: u64) -> Res<String> {
        let r = self.call(id, Method::POST, "https://auth.roblox.com/v1/authentication-ticket", None)?;
        match r.ticket.clone() { Some(t) => Ok(t), None => Err(r.ok().map_or_else(|f| f, |_| Fail::Other("Roblox sent no ticket".into()))) }
    }
    /// Ends the session at Roblox. A session that is already over counts as done.
    pub fn log_out(&self, id: u64) -> Res<()> {
        if !self.vault.has(id) { return Ok(()); }
        match self.call(id, Method::POST, "https://auth.roblox.com/v2/logout", None)?.ok() { Ok(_) | Err(Fail::SignedOut) => Ok(()), Err(f) => Err(f) }
    }
    /// Place and invite code behind a roblox.com/share link.
    pub fn share(&self, id: u64, code: &str, kind: &str) -> Res<(u64, Option<String>)> {
        let body = json!({ "linkId": code, "linkType": kind }).to_string();
        let v = self.call(id, Method::POST, "https://apis.roblox.com/sharelinks/v1/resolve-link", Some(&body))?.ok()?.json();
        let gone = || Fail::Other("This link does not work anymore".into());
        if let Some(p) = v["privateServerInviteData"]["placeId"].as_u64().filter(|p| *p > 0) {
            return Ok((p, Some(v["privateServerInviteData"]["linkCode"].as_str().ok_or_else(gone)?.to_owned())));
        }
        let e = &v["experienceDetailsInviteData"];
        if let Some(p) = e["placeId"].as_u64().filter(|p| *p > 0) { return Ok((p, None)); }
        let u = e["universeId"].as_u64().filter(|u| *u > 0).ok_or_else(gone)?;
        Ok((self.universe(u)?.id, None))
    }

    // ---------- friends ----------
    /// Everybody this account is friends with, by name. Where they are comes later.
    pub fn friends(&self, id: u64) -> Res<Vec<Friend>> {
        let (mut ids, mut from) = (vec![], String::new());
        for _ in 0..40 {
            let v = self.call(id, Method::GET, &format!("https://friends.roblox.com/v1/users/{id}/friends/find?limit=50{from}"), None)?.ok()?.json();
            ids.extend(v["PageItems"].as_array().into_iter().flatten().filter_map(|f| f["id"].as_u64()));
            match v["NextCursor"].as_str().filter(|c| !c.is_empty()) { Some(c) => from = format!("&cursor={}", encode(c)), None => break }
        }
        let mut l: Vec<Friend> = vec![];
        for c in ids.chunks(100) {
            let v = self.call(id, Method::POST, "https://users.roblox.com/v1/users", Some(&json!({ "userIds": c, "excludeBannedUsers": true }).to_string()))?.ok()?.json();
            for u in v["data"].as_array().into_iter().flatten() {
                let (Some(id), user) = (u["id"].as_u64(), u["name"].as_str().unwrap_or_default().to_owned()) else { continue };
                let name = clean(u["displayName"].as_str().unwrap_or_default());
                if !l.iter().any(|f| f.id == id) { l.push(Friend { id, name: if name.is_empty() { user.clone() } else { name }, user, at: Presence::default() }); }
            }
        }
        l.sort_by_key(|f| f.name.to_lowercase());
        Ok(l)
    }
    /// Where these people are, as far as this account may know, and the games they play.
    pub fn presence(&self, id: u64, who: &[u64]) -> Res<(Vec<(u64, Presence)>, Vec<Info>)> {
        let (mut l, mut games) = (vec![], vec![]);
        for c in who.chunks(50) {
            let v = self.call(id, Method::POST, "https://presence.roblox.com/v1/presence/users", Some(&json!({ "userIds": c }).to_string()))?.ok()?.json();
            for p in v["userPresences"].as_array().into_iter().flatten() {
                let Some(id) = p["userId"].as_u64() else { continue };
                let kind = match p["userPresenceType"].as_u64() { Some(1) => Kind::Online, Some(2) => Kind::Playing, Some(3) => Kind::Studio, _ => Kind::Offline };
                let place = p["placeId"].as_u64().unwrap_or(0);
                if let Some(u) = p["universeId"].as_u64().filter(|u| *u > 0 && kind == Kind::Playing && !games.contains(u)) { games.push(u); }
                l.push((id, Presence { kind, place, game: p["rootPlaceId"].as_u64().unwrap_or(place), server: p["gameId"].as_str().filter(|_| place > 0).unwrap_or_default().into() }));
            }
        }
        // only for names and covers, so the list still works without them
        let games = games.chunks(50).filter_map(|c| {
            let v = self.get(&format!("https://games.roblox.com/v1/games?universeIds={}", c.iter().map(u64::to_string).collect::<Vec<_>>().join(","))).ok()?;
            Some(v["data"].as_array()?.iter().filter_map(info).collect::<Vec<_>>())
        }).flatten().collect();
        Ok((l, games))
    }

    // ---------- games ----------
    pub fn popular(&self) -> Res<Vec<Info>> {
        let v = self.get("https://apis.roblox.com/explore-api/v1/get-sorts?sessionId=00000000-0000-4000-8000-000000000001&device=computer&country=all")?;
        let sorts = v["sorts"].as_array().ok_or(Fail::Offline)?;
        let s = sorts.iter().find(|s| s["sortId"] == "top-playing-now").or_else(|| sorts.iter().find(|s| s["games"].as_array().is_some_and(|g| !g.is_empty()))).ok_or(Fail::Offline)?;
        Ok(s["games"].as_array().into_iter().flatten().filter_map(info).take(30).collect())
    }
    pub fn search(&self, q: &str) -> Res<Vec<Info>> {
        let v = self.get(&format!("https://apis.roblox.com/search-api/omni-search?searchQuery={}&pageToken=&sessionId=00000000-0000-4000-8000-000000000001&pageType=all", encode(q)))?;
        Ok(v["searchResults"].as_array().into_iter().flatten().filter(|g| g["contentGroupType"] == "Game")
            .filter_map(|g| g["contents"].as_array()?.first().filter(|c| c["isSponsored"] != true).and_then(info)).take(30).collect())
    }
    /// The game a place belongs to. Its id is the start place.
    pub fn game(&self, place: u64) -> Res<Info> {
        let u = self.get(&format!("https://apis.roblox.com/universes/v1/places/{place}/universe"))?["universeId"].as_u64().ok_or(Fail::Other("There is no game with this link".into()))?;
        self.universe(u)
    }
    fn universe(&self, u: u64) -> Res<Info> { info(&self.get(&format!("https://games.roblox.com/v1/games?universeIds={u}"))?["data"][0]).ok_or(Fail::Other("There is no game with this link".into())) }
    /// One page of public servers and where the next one starts. Roblox shows the players only to somebody who is signed in.
    pub fn servers(&self, id: Option<u64>, place: u64, fewest: bool, room: bool, from: Option<&str>) -> Res<(Vec<Server>, Option<String>)> {
        let url = format!("https://games.roblox.com/v1/games/{place}/servers/Public?sortOrder={}&excludeFullGames={room}&limit=100{}", if fewest { "Asc" } else { "Desc" }, from.map_or(String::new(), |c| format!("&cursor={}", encode(c))));
        let cookie = id.and_then(|i| Some((i, self.vault.get(i)?)));
        let mut r = self.send(Method::GET, &url, cookie.as_ref().map(|c| c.1.as_str()), "", None)?;
        if let Some((i, old)) = &cookie {
            if let Some(new) = &r.cookie { self.vault.renew(*i, old, new); }
            if r.status == 401 { r = self.send(Method::GET, &url, None, "", None)?; }
        }
        if r.status == 429 { return Err(Fail::Busy(r.wait.max(r.reset).clamp(2, 60))); }
        let v = r.ok()?.json();
        let n = |v: &Value| v.as_f64().unwrap_or(0.0).max(0.0) as u32;
        let l = v["data"].as_array().into_iter().flatten().filter_map(|x| {
            let friends = x["players"].as_array().into_iter().flatten().map(|p| &p["playerToken"]);
            let mut tokens: Vec<String> = vec![];
            for t in friends.chain(x["playerTokens"].as_array().into_iter().flatten()).filter_map(Value::as_str) { if !tokens.iter().any(|o| o == t) { tokens.push(t.into()); } }
            Some(Server { id: x["id"].as_str()?.into(), playing: n(&x["playing"]), max: n(&x["maxPlayers"]), ping: n(&x["ping"]), tokens })
        }).collect();
        Ok((l, v["nextPageCursor"].as_str().filter(|c| !c.is_empty()).map(str::to_owned)))
    }
    /// Addresses of the small pictures behind player tokens. Roblox may still be drawing some, so it asks again for those.
    pub fn token_faces(&self, tokens: &[String]) -> Vec<(String, String)> {
        let (mut left, mut l) = (tokens.to_vec(), vec![]);
        for go in 0..3 {
            if go > 0 { std::thread::sleep(Duration::from_millis(1200)); }
            let mut wait = vec![];
            for c in left.chunks(100) {
                let body = Value::Array(c.iter().enumerate().map(|(i, t)| json!({ "requestId": i.to_string(), "token": t, "type": "AvatarHeadShot", "size": "60x60", "format": "Png", "isCircular": false })).collect()).to_string();
                let Ok(v) = self.send(Method::POST, "https://thumbnails.roblox.com/v1/batch", None, "", Some(&body)).and_then(Reply::ok) else { wait.extend_from_slice(c); continue };
                for p in v.json()["data"].as_array().into_iter().flatten() {
                    let Some(t) = p["requestId"].as_str().and_then(|i| c.get(i.parse::<usize>().ok()?)) else { continue };
                    match (p["state"].as_str(), p["imageUrl"].as_str()) { (Some("Completed"), Some(u)) => l.push((t.clone(), u.to_owned())), (Some("Pending"), _) => wait.push(t.clone()), _ => {} }
                }
            }
            left = wait;
            if left.is_empty() { break; }
        }
        l
    }
    /// (id, address) of small pictures: covers of places, or faces of users.
    pub fn pictures(&self, faces: bool, ids: &[u64]) -> Vec<(u64, String)> {
        ids.chunks(50).filter_map(|c| {
            let l = c.iter().map(u64::to_string).collect::<Vec<_>>().join(",");
            let v = self.get(&if faces { format!("https://thumbnails.roblox.com/v1/users/avatar-headshot?userIds={l}&size=150x150&format=Png&isCircular=false") }
                else { format!("https://thumbnails.roblox.com/v1/places/gameicons?placeIds={l}&size=256x256&format=Png&returnPolicy=PlaceHolder") }).ok()?;
            Some(v["data"].as_array()?.iter().filter(|p| p["state"] == "Completed").filter_map(|p| Some((p["targetId"].as_u64()?, p["imageUrl"].as_str()?.to_owned()))).collect::<Vec<_>>())
        }).flatten().collect()
    }
    pub fn download(&self, url: &str) -> Option<Vec<u8>> {
        if !url.strip_prefix("https://")?.split('/').next()?.ends_with(".rbxcdn.com") { return None; }
        Some(self.send(Method::GET, url, None, "", None).ok()?.ok().ok()?.body)
    }
}
fn info(v: &Value) -> Option<Info> {
    let id = v["rootPlaceId"].as_u64()?;
    let name = clean(v["name"].as_str()?);
    Some(Info { id, name: if name.is_empty() { format!("Place {id}") } else { name }, playing: v["playerCount"].as_u64().or(v["playing"].as_u64()).unwrap_or(0) as u32 })
}
/// Game names are full of emoji and our font has none.
pub fn clean(s: &str) -> String {
    let keep: String = s.chars().filter(|c| !matches!(*c as u32, 0x200B..=0x200F | 0x2028..=0x202E | 0x2060..=0x206F | 0x20D0..=0x20FF | 0x2190..=0x2BFF | 0x3030 | 0x303D | 0xE000..=0xF8FF | 0xFE00..=0xFE0F | 0x1F000..) && !c.is_control()).collect();
    keep.replace("[]", " ").replace("()", " ").split_whitespace().collect::<Vec<_>>().join(" ").replace(" ]", "]").replace("[ ", "[")
}
pub fn encode(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
