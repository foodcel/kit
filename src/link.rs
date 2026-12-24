//! Studio's own link: the helper `StudioMCP.exe`, one line of JSON in, one line back. `studio.rs` sends everything through it.
//! One helper carries all Studios of the hub (F236). A trip is sent once and never again, because it may have changed a place;
//! who waits for one can look into Studio's log meanwhile, which is often quicker (F274).

use crate::win;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, PipeWriter, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

type Waiting = Arc<Mutex<HashMap<u64, Sender<Value>>>>;

pub struct Link {
    input: Sender<String>,
    waiting: Waiting,
    next: AtomicU64,
    helper: Mutex<Child>,
}

/// A trip on its way. What comes back is the `result` of the call.
pub struct Trip {
    way: Receiver<Value>,
    answer: Option<Value>,
}

/// Where Studios and helpers meet.
pub const PORT: u16 = 13469;
pub const ENDED: &str = "Studio's link helper has ended";

/// So begins the error of a trip that nobody answered.
pub const SILENT: &str = "Studio gave no answer";

impl Trip {
    pub fn is_there(&mut self) -> Result<bool, String> {
        if self.answer.is_none() {
            self.answer = match self.way.try_recv() {
                Err(TryRecvError::Disconnected) => return Err(ENDED.into()),
                said => said.ok(),
            };
        }
        Ok(self.answer.is_some())
    }

    pub fn take(&mut self) -> Option<Value> {
        self.answer.take()
    }

    /// An answer that is an error comes as one.
    pub fn wait(&mut self, limit: Duration) -> Result<Value, String> {
        match self.take().map_or_else(|| self.way.recv_timeout(limit), Ok) {
            Ok(v) if v["isError"] == true => Err(text(&v)),
            Ok(v) => Ok(v),
            Err(RecvTimeoutError::Timeout) => Err(format!("{SILENT} in {limit:?}")),
            Err(RecvTimeoutError::Disconnected) => Err(ENDED.into()),
        }
    }
}

pub fn text(answer: &Value) -> String {
    let parts = answer["content"].as_array().into_iter().flatten();
    parts.filter_map(|p| p["text"].as_str()).collect()
}

static ONE: Mutex<Option<Arc<Link>>> = Mutex::new(None);

/// The hub's one helper. Is it gone, the next Studio starts a new one; the Studios of the old one end with their next trip.
pub fn shared(studio: &Path) -> Result<Arc<Link>, String> {
    let mut one = ONE.lock().unwrap();
    let lives = |l: &&Arc<Link>| matches!(l.helper.lock().unwrap().try_wait(), Ok(None));
    if one.as_ref().filter(lives).is_none() {
        *one = Some(Arc::new(Link::start(studio)?));
    }
    Ok(one.clone().expect("it was there, or has just been made"))
}

/// The next Studio gets a new helper; this one ends with the last Studio that uses it.
pub fn forget() {
    let old = ONE.lock().unwrap().take();
    drop(old);
}

impl Drop for Link {
    /// All Studios of the PC hang on the one that listens (F254, F266): is it ours, it stays, and `studio::clean` ends it one day.
    fn drop(&mut self) {
        let helper = self.helper.get_mut().unwrap_or_else(|e| e.into_inner());
        if win::listener(PORT).is_some_and(|host| host != helper.id()) {
            let _ = helper.kill();
        }
    }
}

impl Link {
    /// The helper gets the writing end of its own input, too, so it outlives us: Studios of others may hang on it, and they would
    /// lose their link with it (F266). `studio::clean` ends it when nobody needs it.
    fn start(studio: &Path) -> Result<Link, String> {
        let no = |e: std::io::Error| format!("Studio's link helper does not start: {e}");
        let (reader, writer) = std::io::pipe().map_err(no)?;
        win::inherited(&writer).map_err(no)?;
        let mut command = Command::new(studio.join("StudioMCP.exe"));
        command.arg("--stdio").stdin(reader).stdout(Stdio::piped()).stderr(Stdio::null());
        let mut helper = win::no_window(&mut command).spawn().map_err(no)?;
        let out = BufReader::new(helper.stdout.take().ok_or("the link helper has no output")?);
        let waiting = Waiting::default();
        let list = waiting.clone();
        std::thread::spawn(move || {
            for line in out.lines().map_while(Result::ok) {
                let mut v: Value = serde_json::from_str(&line).unwrap_or_default();
                let who = v["id"].as_u64().and_then(|n| list.lock().unwrap().remove(&n));
                let no = v["error"]["message"].as_str().map(|e| format!("the link refuses: {e}"));
                let no = no.map(|no| json!({"isError": true, "content": [{"text": no}]}));
                let answer = no.unwrap_or_else(|| v["result"].take());
                who.map(|who| who.send(answer));
            }
            list.lock().unwrap().clear(); // whoever still waits hears of the end at once
        });
        let link = Link::on(writer, waiting, helper);
        let us = json!({"name": "kit", "version": env!("CARGO_PKG_VERSION")});
        let hello = json!({"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": us});
        link.ask("initialize", hello)?.wait(Duration::from_secs(20))?;
        link.write(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))?;
        Ok(link)
    }

    /// A thread of its own writes: who sends may hold the PC's lock of the starts, and a helper that reads no more would keep it for ever.
    fn on(mut pipe: PipeWriter, waiting: Waiting, helper: Child) -> Link {
        let ((input, lines), list) = (channel::<String>(), waiting.clone());
        std::thread::spawn(move || {
            let _ = lines.iter().try_for_each(|line| pipe.write_all(line.as_bytes()));
            drop(lines); // from here on nobody can send
            list.lock().unwrap().clear();
        });
        Link { input, waiting, next: AtomicU64::new(1), helper: Mutex::new(helper) }
    }

    pub fn send(&self, tool: &str, arguments: Value) -> Result<Trip, String> {
        self.ask("tools/call", json!({"name": tool, "arguments": arguments}))
    }

    fn ask(&self, method: &str, params: Value) -> Result<Trip, String> {
        let n = self.next.fetch_add(1, Ordering::Relaxed);
        let (tell, hear) = channel();
        self.waiting.lock().unwrap().insert(n, tell);
        self.write(&json!({"jsonrpc": "2.0", "id": n, "method": method, "params": params}))?;
        Ok(Trip { way: hear, answer: None })
    }

    fn write(&self, v: &Value) -> Result<(), String> {
        self.input.send(format!("{v}\n")).map_err(|_| ENDED.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Link {
        /// A link without Studio: `answer` hears each call, its tool and its arguments, and gives the text that comes back.
        pub fn stand_in(answer: impl Fn(&str, &Value) -> String + Send + 'static) -> Link {
            let (reader, writer) = std::io::pipe().unwrap();
            let waiting = Waiting::default();
            let list = waiting.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(reader).lines().map_while(Result::ok) {
                    let v: Value = serde_json::from_str(&line).unwrap();
                    let call = &v["params"];
                    let text = answer(call["name"].as_str().unwrap(), &call["arguments"]);
                    let who = list.lock().unwrap().remove(&v["id"].as_u64().unwrap()).unwrap();
                    let _ = who.send(json!({"content": [{"text": text}]}));
                }
            });
            Link::on(writer, waiting, nobody())
        }
    }

    fn nobody() -> Child {
        let exe = std::env::current_exe().unwrap();
        Command::new(exe).arg("--list").stdout(Stdio::null()).spawn().unwrap()
    }

    /// Red when the sender waits until the helper has read: it would wait for ever, and no Studio of the PC could start.
    #[test]
    fn a_helper_that_reads_no_more_holds_nobody_up() {
        let (_deaf, pipe) = std::io::pipe().unwrap();
        let (tell, hear) = channel();
        std::thread::spawn(move || {
            let link = Link::on(pipe, Waiting::default(), nobody());
            let mut trip = link.send("execute_luau", json!({"code": "x".repeat(1 << 20)})).unwrap();
            tell.send(trip.wait(Duration::from_millis(100)))
        });
        let said = hear.recv_timeout(Duration::from_secs(5)).expect("the sender hangs");
        assert!(said.unwrap_err().starts_with(SILENT));
    }
}
