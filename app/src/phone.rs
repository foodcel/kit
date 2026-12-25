//! The iPhone's way in: this program serves its own page as a web app, behind a login, to this PC only.
//! Tailscale's `serve` stands before it and brings https (app/phone.md). Off until the owner switches it on.
use crate::data;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{ErrorKind, Read, Seek, SeekFrom, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, mpsc};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const HEAD: usize = 8 << 10;
const BODY: usize = 4 << 10;
/// Requests at a time. The next one waits at the door, it is not turned away.
const MOST: usize = 16;
const ARRIVE: Duration = Duration::from_secs(10);
/// A big picture over a slow net takes longer than a request.
const LEAVE: Duration = Duration::from_secs(60);
const MINUTE: i64 = 60_000;
const KEEP: i64 = 180 * 24 * 60 * MINUTE;
const TRIES: u32 = 5;

type Answer = Result<Value, String>;
fn say(e: impl ToString) -> String {
    e.to_string()
}
/// The window must not end because one request did.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

// ---- What the window calls

/// Dropping it ends it.
pub struct Phone {
    all: Arc<All>,
    port: u16,
    door: Option<JoinHandle<()>>,
}
/// A phone that is signed in. `id` is also when it signed in.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub id: u64,
    pub name: String,
    pub last: i64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub port: u16,
    pub origin: String,
    /// Without https the phone may only look.
    pub https: bool,
    /// The code that is valid now, and until when. It goes when it is used, old or tried too often.
    pub code: Option<(String, i64)>,
}

/// `origin`: what the phone opens, `https://pc.name.ts.net`.
pub fn start(home: PathBuf, port: u16, origin: &str) -> Result<Phone, String> {
    let own = std::env::var_os("LOCALAPPDATA").filter(|d| !d.is_empty());
    let store = PathBuf::from(own.ok_or("LOCALAPPDATA is not set")?).join("studio-kit");
    let clock = || {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        t.map_or(0, |d| d.as_millis() as i64)
    };
    start_in(store, home, port, origin, ARRIVE, Box::new(clock))
}

fn start_in(
    store: PathBuf,
    home: PathBuf,
    port: u16,
    origin: &str,
    wait: Duration,
    clock: Clock,
) -> Result<Phone, String> {
    let origin = origin.trim_end_matches('/').to_lowercase();
    let host = origin.strip_prefix("https://").or_else(|| origin.strip_prefix("http://"));
    let host = host.filter(|h| {
        !h.is_empty() && h.bytes().all(|b| b.is_ascii_alphanumeric() || b"-.:".contains(&b))
    });
    let host = host.ok_or("the address must look like https://pc.name.ts.net")?.to_string();
    // The page forbids everything itself; on the phone the server says it, as it also allows the web app's own files.
    let cut = PAGE.split_once("<meta http-equiv=\"Content-Security-Policy\"");
    let (top, rest) = cut.and_then(|(a, b)| Some((a, b.split_once('>')?.1))).ok_or("no page")?;
    let page = format!("{top}{}{rest}", include_str!("../phone/head.html"));

    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).map_err(say)?;
    let port = listener.local_addr().map_err(say)?.port();
    let all = Arc::new(All {
        who: Mutex::new(Who { phones: load(&store)?, code: None, once: vec![] }),
        rules: (rules(&page)?, rules(CODE)?),
        https: origin.starts_with("https://"),
        stop: AtomicBool::new(false),
        busy: Mutex::new(0),
        free: Condvar::new(),
        store,
        home,
        origin,
        host,
        page,
        wait,
        clock,
    });
    let a = all.clone();
    let door = thread::Builder::new().spawn(move || a.door(listener)).map_err(say)?;
    Ok(Phone { all, port, door: Some(door) })
}

impl Phone {
    /// A new code; the one before it is dead.
    pub fn code(&self) -> Result<(String, i64), String> {
        let [a, b, c, d, ..] = random()?;
        let text = format!("{:06}", u32::from_le_bytes([a, b, c, d]) % 1_000_000);
        let until = (self.all.clock)() + 3 * MINUTE;
        lock(&self.all.who).code = Some(Code { text: text.clone(), until, left: TRIES });
        Ok((text, until))
    }
    pub fn phones(&self) -> Vec<Seen> {
        lock(&self.all.who).phones.iter().map(|p| p.seen.clone()).collect()
    }
    /// Out at once. An error: the disk did not take it, and the phone would be back after a new start.
    pub fn forget(&self, id: u64) -> Result<(), String> {
        let mut who = lock(&self.all.who);
        who.phones.retain(|p| p.seen.id != id);
        who.once.retain(|o| o.phone != id);
        save(&self.all.store, &who.phones)
    }
    pub fn state(&self) -> State {
        let (all, now) = (&self.all, (self.all.clock)());
        let code =
            lock(&all.who).code.as_ref().filter(|c| c.good(now)).map(|c| (c.text.clone(), c.until));
        State { port: self.port, origin: all.origin.clone(), https: all.https, code }
    }
}
impl Drop for Phone {
    fn drop(&mut self) {
        self.all.stop.store(true, SeqCst);
        drop(lock(&self.all.busy)); // the door either waits by now, or sees `stop`
        self.all.free.notify_all();
        // The door stands in `accept`: one more guest wakes it.
        let door = SocketAddr::from((Ipv4Addr::LOCALHOST, self.port));
        let _ = TcpStream::connect_timeout(&door, Duration::from_secs(1));
        let _ = self.door.take().map(JoinHandle::join);
    }
}

// ---- Who is signed in

type Clock = Box<dyn Fn() -> i64 + Send + Sync>;
struct Code {
    text: String,
    until: i64,
    left: u32,
}
impl Code {
    fn good(&self, now: i64) -> bool {
        self.left > 0 && now <= self.until
    }
}
struct Known {
    seen: Seen,
    /// SHA-256 of its secret, in hex. The secret itself is only on the phone.
    hash: String,
}
/// Good for one change, by this phone, for 30 s.
struct Once {
    value: String,
    phone: u64,
    until: i64,
}
struct Who {
    phones: Vec<Known>,
    code: Option<Code>,
    once: Vec<Once>,
}

/// No file, or a damaged one: nobody is signed in. One that cannot be read stops the start, else the next save would empty it.
fn load(store: &Path) -> Result<Vec<Known>, String> {
    let all: Value = match fs::read(store.join("phones.json")) {
        Ok(b) => serde_json::from_slice(&b).unwrap_or_default(),
        Err(e) if e.kind() == ErrorKind::NotFound => Value::Null,
        Err(e) => return Err(format!("phones.json: {e}")),
    };
    let one = |p: &Value| {
        let hash = p["hash"].as_str().filter(|h| h.len() == 64)?.to_string();
        let name = p["name"].as_str()?.to_string();
        Some(Known { seen: Seen { id: p["id"].as_u64()?, name, last: p["last"].as_i64()? }, hash })
    };
    Ok(all.as_array().into_iter().flatten().filter_map(one).collect())
}
fn save(store: &Path, phones: &[Known]) -> Result<(), String> {
    let one = |p: &Known| json!({ "id": p.seen.id, "name": p.seen.name, "last": p.seen.last, "hash": p.hash });
    let (part, all) = (store.join("phones.part"), phones.iter().map(one).collect::<Value>());
    fs::create_dir_all(store).map_err(say)?;
    fs::write(&part, all.to_string()).map_err(say)?;
    fs::rename(part, store.join("phones.json")).map_err(say)
}

/// Takes as long for a wrong one as for a right one.
fn same(a: &str, b: &str) -> bool {
    let differ = a.bytes().zip(b.bytes()).fold(0, |n, (x, y)| std::hint::black_box(n | (x ^ y)));
    a.len() == b.len() && differ == 0
}
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(windows)]
fn random() -> Result<[u8; 32], String> {
    use windows::Win32::Security::Cryptography::*;
    let mut out = [0; 32];
    let done = unsafe { BCryptGenRandom(None, &mut out, BCRYPT_USE_SYSTEM_PREFERRED_RNG) };
    done.ok().map_err(say).map(|()| out)
}
#[cfg(windows)]
fn sha256(text: &str) -> Result<[u8; 32], String> {
    use windows::Win32::Security::Cryptography::*;
    let mut out = [0; 32];
    let done = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, text.as_bytes(), &mut out) };
    done.ok().map_err(say).map(|()| out)
}
#[cfg(not(windows))]
fn random() -> Result<[u8; 32], String> {
    let mut out = [0; 32];
    File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut out)).map_err(say)?;
    Ok(out)
}
/// Only for the tests on Linux: no SHA-256 at all, but another text gives another one.
#[cfg(not(windows))]
fn sha256(text: &str) -> Result<[u8; 32], String> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut out = [0; 32];
    for (i, eight) in out.chunks_mut(8).enumerate() {
        let mut h = DefaultHasher::new();
        (i, text).hash(&mut h);
        eight.copy_from_slice(&h.finish().to_le_bytes());
    }
    Ok(out)
}

// ---- The server

struct All {
    home: PathBuf,
    store: PathBuf,
    origin: String,
    host: String,
    https: bool,
    page: String,
    /// What the page and the code page may load and run.
    rules: (String, String),
    wait: Duration,
    clock: Clock,
    stop: AtomicBool,
    busy: Mutex<usize>,
    free: Condvar,
    who: Mutex<Who>,
}

const PAGE: &str = include_str!(concat!(env!("OUT_DIR"), "/page.html"));
const CODE: &str = include_str!("../phone/code.html");

/// Only this very script runs.
fn rules(page: &str) -> Result<String, String> {
    let script = page.find("<script").and_then(|i| page[i..].split_once('>'));
    let script = script.and_then(|(_, s)| Some(&s[..s.rfind("</script>")?])).ok_or("no script")?;
    let hash = base64(&sha256(script)?);
    Ok(format!(
        "default-src 'none'; script-src 'self' 'sha256-{hash}'; style-src 'unsafe-inline'; img-src 'self' data: blob:; connect-src 'self'; manifest-src 'self'; worker-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'"
    ))
}

/// A whole request; whatever is not plain is none.
struct Ask {
    post: bool,
    path: String,
    more: HashMap<String, String>,
    body: String,
}
impl Ask {
    fn is(&self, name: &str) -> &str {
        self.more.get(name).map_or("", |v| v)
    }
}
struct Reply {
    status: u16,
    kind: &'static str,
    /// Whole header lines.
    more: String,
    body: Vec<u8>,
}
fn reply(status: u16, kind: &'static str, body: impl Into<Vec<u8>>) -> Reply {
    Reply { status, kind, more: String::new(), body: body.into() }
}
fn no(status: u16) -> Reply {
    reply(status, "text/plain", "")
}

/// Reads one request until `until`. An error is the status to refuse it with.
fn arrive(s: &mut TcpStream, until: Instant) -> Result<Ask, u16> {
    let mut got = Vec::new();
    let mut more = |got: &mut Vec<u8>| {
        let (left, mut some) = (until.saturating_duration_since(Instant::now()), [0; 2048]);
        s.set_read_timeout(Some(left)).map_err(|_| 408u16)?; // none left is an error too
        match s.read(&mut some) {
            Ok(n) if n > 0 => got.extend_from_slice(&some[..n]),
            _ => return Err(408),
        }
        Ok(())
    };
    let end = loop {
        match got.windows(4).position(|w| w == b"\r\n\r\n") {
            Some(end) if end <= HEAD => break end,
            None if got.len() <= HEAD => more(&mut got)?,
            _ => return Err(431),
        }
    };
    let head = String::from_utf8(got[..end].to_vec()).map_err(|_| 400u16)?;
    let mut lines = head.split("\r\n");
    let first: Vec<_> = lines.next().unwrap_or("").split(' ').collect();
    let (post, path) = match first[..] {
        [how @ ("GET" | "POST"), path, "HTTP/1.1"] => (how == "POST", path.to_string()),
        _ => return Err(400),
    };
    let mut named = HashMap::new();
    for line in lines {
        let (name, value) = line.split_once(':').ok_or(400u16)?;
        let plain = |b: u8| b.is_ascii_alphanumeric() || b == b'-' || b == b'_';
        if name.is_empty()
            || !name.bytes().all(plain)
            || value.chars().any(|c| c.is_control() && c != '\t')
        {
            return Err(400);
        }
        // Said twice, two readers could take a different one of them.
        if named.insert(name.to_ascii_lowercase(), value.trim().to_string()).is_some() {
            return Err(400);
        }
    }
    let long = named.get("content-length").map_or("0", |v| v);
    if named.contains_key("transfer-encoding")
        || long.is_empty()
        || !long.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(400);
    }
    let long = long.parse::<usize>().ok().filter(|n| *n <= BODY).ok_or(413u16)?;
    let begin = end + 4;
    while got.len() < begin + long {
        more(&mut got)?;
    }
    // One request a connection: whatever follows it was hidden behind it.
    if got.len() > begin + long || (!post && long > 0) {
        return Err(400);
    }
    let body = String::from_utf8(got.split_off(begin)).map_err(|_| 400u16)?;
    Ok(Ask { post, path, more: named, body })
}

impl All {
    fn stopped(&self) -> bool {
        self.stop.load(SeqCst)
    }

    fn door(self: Arc<Self>, listener: TcpListener) {
        for guest in listener.incoming() {
            let mut n = lock(&self.busy);
            while *n >= MOST && !self.stopped() {
                n = self.free.wait(n).unwrap_or_else(|e| e.into_inner());
            }
            if self.stopped() {
                return;
            }
            let Ok(guest) = guest else {
                drop(n);
                thread::sleep(Duration::from_millis(50));
                continue;
            };
            *n += 1;
            drop(n);
            let a = self.clone();
            let went = thread::Builder::new().spawn(move || {
                a.meet(guest);
                a.left();
            });
            if went.is_err() {
                self.left();
            }
        }
    }
    fn left(&self) {
        *lock(&self.busy) -= 1;
        self.free.notify_all();
    }

    fn meet(&self, mut s: TcpStream) {
        let asked = arrive(&mut s, Instant::now() + self.wait);
        if self.stopped() {
            return;
        }
        let r = asked.map_or_else(no, |a| self.answer(&a));
        let mut out = format!(
            "HTTP/1.1 {} -\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\n{}\r\n",
            r.status, r.kind, r.body.len(), r.more
        ).into_bytes();
        out.extend(r.body);
        let until = Instant::now() + LEAVE;
        let mut left = &out[..];
        while !left.is_empty() {
            let time = until.saturating_duration_since(Instant::now());
            if s.set_write_timeout(Some(time)).is_err() {
                return;
            }
            match s.write(&left[..left.len().min(64 << 10)]) {
                Ok(n) if n > 0 => left = &left[n..],
                _ => return,
            }
        }
    }

    fn answer(&self, a: &Ask) -> Reply {
        // Another name that leads here (a foreign page can point its own at this PC), or Tailscale's door to the whole internet.
        if a.is("host") != self.host || a.more.contains_key("tailscale-funnel-request") {
            return no(421);
        }
        if a.post && a.is("origin") != self.origin {
            return no(403);
        }
        if a.post && a.path == "/pair" {
            return self.sign_in(a);
        }
        let Some((phone, secret)) = self.known(a) else {
            if a.post || a.path != "/" {
                return no(401);
            }
            return self.html(CODE.into(), &self.rules.1);
        };
        let day = day((self.clock)());
        let mut r = match (a.post, &*a.path) {
            (false, "/") => {
                let mut r = self.html(self.page.replacen("0000-00-00", &day, 1), &self.rules.0);
                r.more += &self.cookie(&secret); // 180 more days
                r
            }
            (false, "/sw.js") => reply(200, "text/javascript", include_str!("../phone/sw.js")),
            (false, "/icon.png") => reply(200, "image/png", include_bytes!("../phone/icon.png")),
            (false, "/manifest.webmanifest") => reply(
                200,
                "application/manifest+json",
                include_str!("../phone/manifest.webmanifest"),
            ),
            (true, "/ask") => match serde_json::from_str(&a.body) {
                Ok(Value::Array(all)) => {
                    said(all.iter().map(|q| told(read(&self.home, q, &day))).collect())
                }
                _ => no(400),
            },
            // Without https the login travels readable: whoever listens in could publish.
            (true, "/once" | "/do") if !self.https => no(403),
            (true, "/once") => self.once(phone),
            (true, "/do") if !self.fresh(phone, a.is("x-once")) || self.stopped() => no(403),
            (true, "/do") => match serde_json::from_str(&a.body) {
                Ok(q) => said(told(change(&self.home, &q))),
                Err(_) => no(400),
            },
            _ => no(404),
        };
        r.more += &format!("X-Day: {day}\r\n");
        r
    }

    fn html(&self, page: String, rules: &str) -> Reply {
        let mut r = reply(200, "text/html; charset=utf-8", page);
        r.more = format!("Content-Security-Policy: {rules}\r\n");
        r
    }
    fn cookie(&self, secret: &str) -> String {
        let (secure, age) = (if self.https { "; Secure" } else { "" }, KEEP / 1000);
        format!(
            "Set-Cookie: kit={secret}; Path=/; Max-Age={age}; HttpOnly; SameSite=Strict{secure}\r\n"
        )
    }

    fn sign_in(&self, a: &Ask) -> Reply {
        let sorry = |text: &str| reply(403, "text/plain", text);
        let q: Value = serde_json::from_str(&a.body).unwrap_or_default();
        let (now, mut who) = ((self.clock)(), lock(&self.who));
        let Some(code) = who.code.as_mut().filter(|c| c.good(now)) else {
            return sorry("No code is valid now. Ask the PC for a new one.");
        };
        code.left -= 1;
        if !same(q["code"].as_str().unwrap_or(""), &code.text) {
            return sorry(if code.left > 0 {
                "That is not the code."
            } else {
                "Too many tries. Ask the PC for a new code."
            });
        }
        who.code = None;
        let made = random().and_then(|r| Ok((hex(&r), hex(&sha256(&hex(&r))?))));
        let Ok((secret, hash)) = made else { return no(500) };
        let agent = a.is("user-agent");
        let what = ["iPhone", "iPad", "Android"].into_iter().find(|n| agent.contains(n));
        let place = if q["app"] == true { "Home Screen" } else { "browser" };
        let id = who.phones.iter().map(|p| p.seen.id + 1).fold(now.max(1) as u64, u64::max);
        let name = format!("{}, {place}", what.unwrap_or("Computer"));
        who.phones.retain(|p| now - p.seen.last <= KEEP);
        who.phones.push(Known { seen: Seen { id, name, last: now }, hash });
        if save(&self.store, &who.phones).is_err() {
            who.phones.pop();
            return no(500);
        }
        let mut r = said(Value::Null);
        r.more = self.cookie(&secret);
        r
    }

    /// Which phone this is, by the secret in its cookie.
    fn known(&self, a: &Ask) -> Option<(u64, String)> {
        let secret = a.is("cookie").split("; ").find_map(|c| c.strip_prefix("kit="))?;
        let hash = hex(&sha256(secret).ok()?);
        let (now, mut who) = ((self.clock)(), lock(&self.who));
        let p = who.phones.iter_mut().find(|p| same(&p.hash, &hash))?;
        let before = p.seen.last;
        if now - before > KEEP {
            return None;
        }
        p.seen.last = now;
        let id = p.seen.id;
        if now / (10 * MINUTE) != before / (10 * MINUTE) {
            let _ = save(&self.store, &who.phones); // the next one tries again
        }
        Some((id, secret.to_string()))
    }

    fn once(&self, phone: u64) -> Reply {
        let Ok(value) = random().map(|r| hex(&r)) else { return no(500) };
        let (now, mut who) = ((self.clock)(), lock(&self.who));
        who.once.retain(|o| now <= o.until);
        who.once.push(Once { value: value.clone(), phone, until: now + MINUTE / 2 });
        said(value.into())
    }
    /// Used up by this look, whatever comes of it.
    fn fresh(&self, phone: u64, value: &str) -> bool {
        let (now, mut who) = ((self.clock)(), lock(&self.who));
        let Some(i) = who.once.iter().position(|o| same(&o.value, value)) else { return false };
        let o = who.once.swap_remove(i);
        o.phone == phone && now <= o.until
    }
}

fn said(v: Value) -> Reply {
    reply(200, "application/json", v.to_string())
}
fn told(a: Answer) -> Value {
    a.map_or_else(|e| json!({ "error": e }), |ok| json!({ "ok": ok }))
}

/// Which day it is here: the phone may be in another time zone.
fn day(now: i64) -> String {
    #[cfg(windows)]
    {
        let _ = now;
        let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
        format!("{}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay)
    }
    #[cfg(not(windows))]
    data::date(now)
}

// ---- What a phone may read (from host.rs, without its writing)

fn read(home: &Path, q: &Value, day: &str) -> Answer {
    let text = |k: &str| q[k].as_str().ok_or(format!("no {k}"));
    match text("what")? {
        "list" => {
            let all = fs::read_dir(shown(home, text("path")?)?).map_err(say)?.flatten();
            Ok(all.map(|f| f.file_name().to_string_lossy().into_owned()).collect())
        }
        "stat" => {
            let size = fs::metadata(shown(home, text("path")?)?).map_err(say)?.len();
            Ok(json!({ "size": size }))
        }
        "read" => {
            let (from, most) =
                (q["from"].as_u64().ok_or("no from")?, q["most"].as_u64().ok_or("no most")?);
            let mut file = File::open(shown(home, text("path")?)?).map_err(say)?;
            let mut out = vec![];
            file.seek(SeekFrom::Start(from)).map_err(say)?;
            file.take(most.min(4_000_000)).read_to_end(&mut out).map_err(say)?;
            Ok(base64(&out).into())
        }
        "picture" => picture(home, text("path")?, day),
        "pc" => pc(),
        "chat" => {
            let id = text("chat")?;
            let fine = |r: &str| !r.is_empty() && r.bytes().all(|b| b.is_ascii_alphanumeric());
            if !id.strip_prefix("thr_").is_some_and(fine) {
                return Err("no chat's number".into());
            }
            let chat = room(&["thread", "show", id, "--json"])?;
            // A chat without a list is a chat all the same.
            let todos = room(&["composer", "todos", "get", "--thread", id, "--json"]);
            let todos = todos.unwrap_or_default()["todos"].as_array().cloned().unwrap_or_default();
            let chat = &chat["thread"];
            Ok(json!({ "title": chat["title"], "project": chat["projectId"], "todos": todos }))
        }
        "projects" => {
            let all = room(&["project", "list", "--json"])?;
            let named = |p: &Value| Some((p["id"].as_str()?.to_owned(), p["name"].clone()));
            Ok(Value::Object(all.as_array().into_iter().flatten().filter_map(named).collect()))
        }
        _ => Err("not for the phone".into()),
    }
}

/// The names in kit's folder that the page reads, and nothing else in there; nor may a link lead out of it.
fn shown(home: &Path, path: &str) -> Result<PathBuf, String> {
    let job = |n: &str| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
    let fine = match path.split('/').collect::<Vec<_>>()[..] {
        ["now.json" | "pause" | "line" | "days" | "jobs"] | ["days", _] => true,
        ["jobs", n] | ["jobs", n, _] => job(n),
        _ => false,
    };
    if !fine || path.contains('\\') {
        return Err("not for the phone".into());
    }
    let real = fs::canonicalize(inside(home, path)?).map_err(say)?;
    if real.starts_with(fs::canonicalize(home).map_err(say)?) {
        Ok(real)
    } else {
        Err("not for the phone".into())
    }
}

/// A path in kit's folder and nowhere else. The hub's token is nobody's to read; "token." and "token " are the same file to Windows.
fn inside(home: &Path, path: &str) -> Result<PathBuf, String> {
    let fine = Path::new(path).components().all(|c| match c {
        Component::Normal(name) => {
            let name = name.to_string_lossy();
            !name.contains(':') && !name.trim_end_matches(['.', ' ']).eq_ignore_ascii_case("token")
        }
        _ => false,
    });
    if fine { Ok(home.join(path)) } else { Err("not in kit's folder".into()) }
}

fn picture(home: &Path, name: &str, day: &str) -> Answer {
    // A job may put its pictures anywhere on this PC: such a one only if kit's own list of today names it, or a phone
    // could ask for every picture there is. Never one on another PC: Windows would send that one a sign-in.
    let here =
        if cfg!(windows) { name.as_bytes().get(1) == Some(&b':') } else { name.starts_with('/') };
    let file = if here {
        let today = fs::read(shown(home, &format!("days/{day}.jsonl"))?).map_err(say)?;
        let names = |l: &[u8]| {
            serde_json::from_slice::<Value>(l).is_ok_and(|v| v["picture"].as_str() == Some(name))
        };
        if !today.split(|b| *b == b'\n').any(names) {
            return Err("no picture".into());
        }
        PathBuf::from(name)
    } else {
        shown(home, name)?
    };
    let kind = file.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    if !["jpg", "jpeg", "png"].contains(&&*kind) || !fs::metadata(&file).is_ok_and(|m| m.is_file())
    {
        return Err("no picture".into());
    }
    // Its first bytes and its size say the same as its name, or the phone gets nothing of it.
    let (mut file, mut out) = (File::open(file).map_err(say)?, vec![]);
    (&mut file).take(3).read_to_end(&mut out).map_err(say)?;
    let real = out == [0xff, 0xd8, 0xff] || out == *b"\x89PN";
    if !real || file.metadata().map_err(say)?.len() > 40 << 20 {
        return Err("no picture".into());
    }
    file.take(40 << 20).read_to_end(&mut out).map_err(say)?;
    Ok(base64(&out).into())
}

fn room(args: &[&str]) -> Answer {
    // Four that hang are enough: the names stay away then, everything else goes on.
    serde_json::from_str(&run("room-cli.cmd", args, 4)?).map_err(say)
}

/// A program without a window of its own: what it printed, or what it complained about. After 20 s it is left alone;
/// `most`: no further one while so many still run.
fn run(program: &str, args: &[&str], most: usize) -> Result<String, String> {
    static RUN: AtomicUsize = AtomicUsize::new(0);
    let mut c = Command::new(program);
    c.args(args).stdin(Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); // CREATE_NO_WINDOW
    if RUN.fetch_add(1, SeqCst) >= most {
        RUN.fetch_sub(1, SeqCst);
        return Err("too much at once".into());
    }
    let (tell, told) = mpsc::channel();
    let went = thread::Builder::new().spawn(move || {
        let out = c.output();
        RUN.fetch_sub(1, SeqCst);
        let _ = tell.send(out);
    });
    if went.is_err() {
        RUN.fetch_sub(1, SeqCst);
    }
    let out = told.recv_timeout(Duration::from_secs(20)).map_err(|_| "no answer in 20 s")?;
    let out = out.map_err(say)?;
    let text = |b: &[u8]| String::from_utf8_lossy(b).trim().to_string();
    if out.status.success() {
        return Ok(text(&out.stdout));
    }
    let said = [text(&out.stderr), text(&out.stdout)].into_iter().find(|t| !t.is_empty());
    Err(said.unwrap_or("it failed".into()))
}

/// Memory in GB, and the processors' time since the start of Windows: two of them make a share.
#[cfg(windows)]
fn pc() -> Answer {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    use windows::Win32::System::Threading::GetSystemTimes;
    let mut m =
        MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    let [mut idle, mut kernel, mut user] = [FILETIME::default(); 3];
    unsafe {
        GlobalMemoryStatusEx(&mut m).map_err(say)?;
        GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).map_err(say)?;
    }
    let gb = |b: u64| b as f64 / (1u64 << 30) as f64;
    let ticks = |t: FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
    let all = ticks(kernel) + ticks(user); // the kernel's time holds the idle time
    let cores = thread::available_parallelism().map_err(say)?.get();
    Ok(
        json!({ "total": gb(m.ullTotalPhys), "free": gb(m.ullAvailPhys), "busy": all - ticks(idle), "all": all, "cores": cores }),
    )
}
#[cfg(not(windows))]
fn pc() -> Answer {
    Ok(json!({ "total": 64, "free": 32, "busy": 1, "all": 2, "cores": 8 }))
}

fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for three in bytes.chunks(3) {
        let n = three.iter().fold(0, |n, b| n << 8 | u32::from(*b)) << (8 * (3 - three.len()));
        for i in 0..4 {
            out.push(if i <= three.len() {
                ABC[(n >> (18 - 6 * i) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
    out
}

// ---- What a phone may change: these three, each whole in one request

fn change(home: &Path, q: &Value) -> Answer {
    let job = || q["job"].as_u64().filter(|n| *n > 0).ok_or("no job".to_string());
    let text = |k: &str| q[k].as_str().map(String::from).ok_or(format!("no {k}"));
    match q["what"].as_str().unwrap_or("") {
        "answer" => {
            let place = q["place"].as_i64().ok_or("no place")?;
            let shown = Shown { what: text("asks")?, place, file: text("file")? };
            respond(home, job()?, q["yes"].as_bool().ok_or("yes or no")?, &shown)?;
        }
        "pause" => {
            let file = home.join("pause");
            if q["on"].as_bool().ok_or("on or off")? {
                fs::write(file, "").map_err(say)?;
            } else if let Err(e) = fs::remove_file(file)
                && e.kind() != ErrorKind::NotFound
            {
                return Err(say(e));
            }
        }
        "stop" => {
            // By the very program that runs the jobs: another kit on this PC may keep another folder.
            let now = fs::read(home.join("now.json")).map_err(say)?;
            let now: Value = serde_json::from_slice(&now).map_err(say)?;
            let kit = now["exe"].as_str().filter(|p| Path::new(p).is_absolute());
            run(kit.ok_or("kit does not run")?, &["stop", &format!("j{}", job()?)], 8)?;
        }
        _ => return Err("not for the phone".into()),
    }
    Ok(Value::Null)
}

// >>>> STAND-IN: `Shown` and `respond` come from data.rs. Then this block goes, and `use crate::data::{Shown, respond}` comes.
struct Shown {
    what: String,
    place: i64,
    file: String,
}
fn respond(home: &Path, job: u64, yes: bool, shown: &Shown) -> Result<(), String> {
    let dir = home.join("jobs").join(job.to_string());
    let answered = || dir.join("yes").exists() || dir.join("no").exists();
    let asks: Value = serde_json::from_slice(&fs::read(dir.join("asks")).unwrap_or_default())
        .map_err(|_| "the job no longer asks")?;
    if answered() {
        return Err("this was answered already".into());
    }
    let (what, place, file) =
        (asks["what"].as_str(), asks["place"].as_i64(), asks["file"].as_str());
    if shown.file.is_empty()
        || (what, place, file) != (Some(&shown.what), Some(shown.place), Some(&shown.file))
    {
        return Err("the job asks for something else now, look again".into());
    }
    let part = dir.join("answer.part");
    let mut f = File::options().write(true).create_new(true).open(&part).map_err(say)?;
    let done = f.write_all(shown.file.as_bytes()).map_err(say).and_then(|()| {
        if answered() {
            return Err("this was answered already".into());
        }
        fs::hard_link(&part, dir.join(if yes { "yes" } else { "no" })).map_err(say)
    });
    fs::remove_file(part).map_err(say).and(done)
}
// <<<< STAND-IN
