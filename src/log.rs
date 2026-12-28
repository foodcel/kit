//! Studio's own log, read while it grows. It is the way back of every job: a line stands there 5 to 45 ms after it was said, long before
//! the link knows of it (F274). `studio.rs` waits here for "signed in", "open" and "closed", `play.rs` for the values of the parts.
//! The log also holds the account's name: only what games print may leave this file (F27).

use crate::win;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::time::{Duration, Instant};

pub const SIGNED_IN: &str = "Login ready to enter User scope";
pub const SIGNED_OUT: &str = "show login dialog [start]";

pub struct Log {
    file: File,
    /// The Studio that writes it.
    pub pid: u32,
    rest: Vec<u8>,
    /// Does the last head belong to something a game said? Then lines without a head go on with it.
    said: bool,
    /// When Studio last took a message of the link, which asks it every 5 s, and what it had used of the processor by then. Connection 0 is
    /// Roblox's own: that one lives on in a frozen Studio.
    pub pulse: Option<(Instant, f64)>,
    /// When we last looked.
    looked: Instant,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Line {
    SignedIn,
    /// It shows its login page: only the owner can sign in there. None of 578 good starts did (F401).
    SignedOut,
    /// The place of this file is open, under this number on the link.
    Opened {
        file: String,
        id: String,
    },
    Closed(String),
    /// The game has ended: said a second before the link answers.
    Stopped,
    /// Something has come in from the link; what it was is not said.
    Message,
    Print(String),
    Warning(String),
    Error(String),
    /// The print, warning or error before goes on: it has more than one line.
    More(String),
    /// Where a script stood when Studio warned of it or ended it: `TestService.Shop', Line 4`. The innermost comes first.
    Stack(String),
    /// Studio about itself, in the middle of what games say.
    Noise,
    /// Studio tries to send something to the owner's account by itself (F271). An alarm, not the guard: that is the copy it opens.
    Upload,
}

impl Log {
    pub fn follow(path: &Path, pid: u32) -> Result<Log, String> {
        let file = File::open(path).map_err(|e| format!("Studio's log can not be read: {e}"))?;
        Ok(Log { file, pid, rest: vec![], said: false, pulse: None, looked: Instant::now() })
    }

    fn beats(&mut self) {
        self.pulse = win::burnt(self.pid).map(|cpu| (Instant::now(), cpu));
    }

    pub fn more(&mut self) -> Vec<Line> {
        // Have we stood still ourselves, or slept with the whole PC, that says nothing of Studio: its silence begins anew
        let before = std::mem::replace(&mut self.looked, Instant::now());
        if self.pulse.is_some() && before.elapsed() > Duration::from_secs(10) {
            self.beats();
        }
        let _ = self.file.read_to_end(&mut self.rest); // what a failed read misses comes with the next one
        let whole = self.rest.iter().rposition(|b| *b == b'\n').map_or(0, |end| end + 1);
        let bytes: Vec<u8> = self.rest.drain(..whole).collect();
        let text = String::from_utf8_lossy(&bytes);
        text.lines().filter_map(|l| self.read(l)).collect()
    }

    /// Also the line that is only half written yet belongs to what was before.
    pub fn cut(&mut self) {
        self.rest.clear();
        self.said = false;
    }

    fn read(&mut self, l: &str) -> Option<Line> {
        if !is_head(l) {
            return self.said.then(|| Line::More(l.into()));
        }
        let line = line(l);
        if line == Some(Line::Message) && !l.contains(" ws: 0 ") {
            self.beats();
        }
        self.said = matches!(line, Some(Line::Print(_) | Line::Warning(_) | Line::Error(_)));
        line
    }
}

/// `2026-12-23T15:41:36.372Z,0.372715,647c,6 [FLog::Output] ...`
pub fn is_head(l: &str) -> bool {
    let b = l.as_bytes();
    b.len() > 25 && b[4] == b'-' && b[10] == b'T' && b[23] == b'Z' && b[24] == b','
}

fn line(l: &str) -> Option<Line> {
    let (kind, text) = l.split_once('[')?.1.split_once("] ")?;
    match kind {
        "FLog::LoginController" => text.contains(SIGNED_IN).then_some(Line::SignedIn),
        "FLog::StudioKeyEvents" => text.contains(SIGNED_OUT).then_some(Line::SignedOut),
        "FLog::AssetsUploadApiFlow" => Some(Line::Upload),
        "DFLog::WebSocketTrace" => text.contains("received").then_some(Line::Message),
        "FLog::HeadlessMcp" => {
            if let Some(id) = text.strip_prefix("Closed headless session ") {
                return Some(Line::Closed(id.trim().into()));
            }
            if text.starts_with("Stopped the playtest of") {
                return Some(Line::Stopped);
            }
            let (file, id) = text.strip_prefix("Opened ")?.split_once(" in headless session ")?;
            Some(Line::Opened { file: file.into(), id: id.trim().into() })
        }
        _ => kind.starts_with("FLog::Creator").then(|| said(kind, text)),
    }
}

/// `text` begins with a word for its kind, except what `print` says.
fn said(kind: &str, text: &str) -> Line {
    const OF_STUDIO: [&str; 5] = [
        "Info: Stack ",
        "Error: [Roblox][",
        "Warning: [Roblox][",
        "Disconnect from 127.0.0.1|",
        "Loading Lua Ribbon",
    ];
    let bare = |word: &str| text.strip_prefix(word).unwrap_or(text).to_string();
    let packs = ["Failed to upload TexturePack", "TexturePack property set failed to upload"];
    if kind != "FLog::CreatorOutput" && packs.iter().any(|p| text.contains(p)) {
        return Line::Upload;
    }
    if let Some(place) = text.strip_prefix("Info: Script '") {
        return Line::Stack(place.into());
    }
    match kind {
        _ if OF_STUDIO.iter().any(|s| text.starts_with(s)) => Line::Noise,
        "FLog::CreatorError" => Line::Error(bare("Error: ")),
        "FLog::CreatorWarning" => Line::Warning(bare("Warning: ")),
        _ => Line::Print(text.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// Red when a line is taken before its end is written, or when the second half of a print gets lost between two looks. And when Roblox's own
    /// connection counts as the link's: it goes on in a Studio that stands still. And when a PC that wakes up calls every Studio silent.
    #[test]
    fn a_log_that_grows_in_bad_places() {
        let path = std::env::temp_dir().join(format!("kit-test-log-{}", std::process::id()));
        let mut out = File::create(&path).unwrap();
        let mut log = Log::follow(&path, std::process::id()).unwrap();
        let head = "2026-12-23T15:41:36.372Z,0.372715,647c,6";
        let mut say = |t: String| {
            out.write_all(t.as_bytes()).unwrap();
            log.more()
        };
        let own = format!("{head},Info [FLog::Output] the account's name\r\nits second line\r\n");
        assert_eq!(say(own), vec![], "nothing but what games say leaves the log");
        assert_eq!(say(format!("{head} [FLog::CreatorOutput] KIT7|1|o")), vec![]);
        assert_eq!(say("k|\r\n".into()), vec![Line::Print("KIT7|1|ok|".into())]);
        assert_eq!(say("and more\r\n".into()), vec![Line::More("and more".into())]);
        let error = format!("{head},Error [FLog::CreatorError] Error: Workspace.Shop:4: nil\r\n");
        let stack = format!(
            "{head},Info [FLog::CreatorOutput] Info: Stack Begin\r\n\
            {head},Info [FLog::CreatorOutput] Info: Script 'Workspace.Shop', Line 4\r\n"
        );
        let at = Line::Stack("Workspace.Shop', Line 4".into());
        assert_eq!(
            say(error + &stack),
            vec![Line::Error("Workspace.Shop:4: nil".into()), Line::Noise, at]
        );
        let open = format!(
            "{head},Info [FLog::HeadlessMcp] Opened C:\\a b\\1.rbxl in headless session 1D-2\r\n"
        );
        let opened = Line::Opened { file: "C:\\a b\\1.rbxl".into(), id: "1D-2".into() };
        assert_eq!(say(open), vec![opened]);
        let message = format!("{head},7 [DFLog::WebSocketTrace] ws: 1 received type: 2\n");
        assert_eq!(say(message.repeat(2)), vec![Line::Message, Line::Message]);
        let page = format!("{head},6 [FLog::StudioKeyEvents] show login dialog [start]\r\n");
        assert_eq!(say(page.replace("show ", "") + &page), vec![Line::SignedOut]);
        let pack = format!(
            "{head},Warning [FLog::CreatorWarning] Warning: Failed to upload TexturePack\r\n\
            {head},Warning [FLog::CreatorWarning] Warning: TexturePack property set failed to upload: 429\r\n"
        );
        assert_eq!(say(pack), vec![Line::Upload, Line::Upload]);
        assert!(log.pulse.take().is_some());
        out.write_all(message.replace("ws: 1", "ws: 0").as_bytes()).unwrap();
        assert_eq!((log.more(), log.pulse), (vec![Line::Message], None));
        let long_ago = Instant::now() - Duration::from_secs(20);
        (log.looked, log.pulse) = (long_ago, Some((long_ago, 0.0)));
        assert!(log.more().is_empty() && log.pulse.is_some_and(|(at, _)| at > long_ago));
        std::fs::remove_file(path).unwrap();
    }
}
