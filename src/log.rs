//! Studio's own log, read while it grows. It is the way back of every job: a line stands there 5 to 45 ms after it was said, long before
//! the link knows of it (F274). `studio.rs` waits here for "signed in", "open" and "closed", `play.rs` for the values of the parts.
//! The log also holds the account's name: only what games print may leave this file (F27).

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

pub struct Log {
    file: File,
    rest: Vec<u8>,
    /// Does the last head belong to something a game said? Then lines without a head go on with it.
    said: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Line {
    SignedIn,
    /// The place of this file is open, under this number on the link.
    Opened {
        file: String,
        id: String,
    },
    Closed(String),
    /// The game has ended: said a second before the link answers.
    Stopped,
    /// Studio could not open a file; the text ends with its name.
    Refused(String),
    Print(String),
    Warning(String),
    Error(String),
    /// The print, warning or error before goes on: it has more than one line.
    More(String),
    /// Studio about itself, in the middle of what games say.
    Noise,
    /// Studio tries to send something to the owner's account by itself (F271). An alarm, not the guard: that is the copy it opens.
    Upload,
}

impl Log {
    /// From its present end, or from its start for a log that was just born.
    pub fn follow(path: &Path, from_start: bool) -> Result<Log, String> {
        let no = |e| format!("Studio's log can not be read: {e}");
        let mut file = File::open(path).map_err(no)?;
        if !from_start {
            file.seek(SeekFrom::End(0)).map_err(no)?;
        }
        Ok(Log { file, rest: vec![], said: false })
    }

    /// What has been said since the last look.
    pub fn more(&mut self) -> Vec<Line> {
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
        self.said = matches!(line, Some(Line::Print(_) | Line::Warning(_) | Line::Error(_)));
        line
    }
}

/// `2026-12-23T15:41:36.372Z,0.372715,647c,6 [FLog::Output] ...`
fn is_head(l: &str) -> bool {
    let b = l.as_bytes();
    b.len() > 25 && b[4] == b'-' && b[10] == b'T' && b[23] == b'Z' && b[24] == b','
}

fn line(l: &str) -> Option<Line> {
    let (kind, text) = l.split_once('[')?.1.split_once("] ")?;
    if kind.starts_with("FLog::Creator") {
        return Some(said(kind, text));
    }
    match kind {
        "FLog::LoginController" => {
            text.contains("Login ready to enter User scope").then_some(Line::SignedIn)
        }
        "FLog::AssetsUploadApiFlow" => Some(Line::Upload),
        "FLog::HeadlessMcp" => {
            if let Some(id) = text.strip_prefix("Closed headless session ") {
                return Some(Line::Closed(id.trim().into()));
            }
            if text.starts_with("Stopped the playtest of") {
                return Some(Line::Stopped);
            }
            if text.starts_with("Couldn't open the file") {
                return Some(Line::Refused(text.into()));
            }
            let (file, id) = text.strip_prefix("Opened ")?.split_once(" in headless session ")?;
            Some(Line::Opened { file: file.into(), id: id.trim().into() })
        }
        _ => None,
    }
}

/// `text` begins with a word for its kind, except what `print` says.
fn said(kind: &str, text: &str) -> Line {
    let bare = |word: &str| text.strip_prefix(word).unwrap_or(text).to_string();
    let of_studio = [
        "Info: Stack ",
        "Info: Script '",
        "Error: [Roblox][",
        "Warning: [Roblox][",
        "Disconnect from 127.0.0.1|",
        "Loading Lua Ribbon",
    ];
    if text.contains("Failed to upload TexturePack") && kind != "FLog::CreatorOutput" {
        Line::Upload
    } else if of_studio.iter().any(|s| text.starts_with(s)) {
        Line::Noise
    } else {
        match kind {
            "FLog::CreatorError" => Line::Error(bare("Error: ")),
            "FLog::CreatorWarning" => Line::Warning(bare("Warning: ")),
            _ => Line::Print(text.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// Red when a line is taken before its end is written, or when the second half of a print gets lost between two looks.
    #[test]
    fn a_log_that_grows_in_bad_places() {
        let path = std::env::temp_dir().join(format!("kit-test-log-{}", std::process::id()));
        let mut out = File::create(&path).unwrap();
        let mut log = Log::follow(&path, true).unwrap();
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
        let stack = format!("{head},Info [FLog::CreatorOutput] Info: Stack Begin\r\n");
        assert_eq!(
            say(error + &stack),
            vec![Line::Error("Workspace.Shop:4: nil".into()), Line::Noise]
        );
        let open = format!(
            "{head},Info [FLog::HeadlessMcp] Opened C:\\a b\\1.rbxl in headless session 1D-2\r\n"
        );
        let opened = Line::Opened { file: "C:\\a b\\1.rbxl".into(), id: "1D-2".into() };
        assert_eq!(say(open), vec![opened]);
        let no = "Couldn't open the file: there is no file there (C:\\no\\7-0.rbxl)";
        assert_eq!(
            say(format!("{head},Info [FLog::HeadlessMcp] {no}\n")),
            vec![Line::Refused(no.into())]
        );
        let pack = format!(
            "{head},Warning [FLog::CreatorWarning] Warning: Failed to upload TexturePack\r\n"
        );
        assert_eq!(say(pack), vec![Line::Upload]);
        std::fs::remove_file(path).unwrap();
    }
}
