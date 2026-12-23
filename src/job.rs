//! A job's text to its parts. Everything that can be wrong with a call before Studio is asked is found here, and is `BAD`.
//! Called by `main.rs` (to answer BAD at once) and by the hub (to play the job). What agents may write is `PAGE.md`.
//!
//! The one idea: be generous. An option may stand anywhere on its line, also behind `until <Luau>`; quotes are optional
//! where nothing gets unclear; a wrong word gets the nearest right one back. Agents write what looks natural, and every
//! refusal costs them a turn.

use std::path::PathBuf;
use std::time::Duration;

/// One job: a question with a copy of its place, played by one Studio.
#[derive(Debug, Clone, PartialEq)]
pub struct Job {
    /// Its title for the answer and the board: the words behind `--@ job`, else the first comment, else its first line of code.
    pub title: String,
    /// `in=`: another place than the call names.
    pub place: Option<String>,
    /// The parts above the first `--@ job` line come first in every job.
    pub parts: Vec<Part>,
}

/// One part. `R[n]` in later code is the value of the job's n-th part.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub kind: Kind,
    /// The line of the `--@` in the agent's text, from 1. `code` begins one line below it.
    pub line: usize,
    /// The Luau under it, as it was sent.
    pub code: String,
    /// `max=20s`: 30 s when nothing is said, 30 minutes at most.
    pub max: Duration,
    /// `try`: its error does not end the job.
    pub go_on: bool,
    /// `measure`: frame times while it runs.
    pub measure: bool,
    /// `player=2`; 1 when nothing is said.
    pub player: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Edit,
    /// `until`: the Luau that must become true first.
    Server {
        until: Option<String>,
    },
    Client {
        until: Option<String>,
    },
    Game {
        players: u8,
        size: Option<(u32, u32)>,
        web: bool,
    },
    Key {
        key: String,
        hold: Duration,
    },
    Type {
        text: String,
    },
    Click {
        target: Target,
        hover: bool,
    },
    Wait {
        time: Duration,
    },
    Shot {
        name: String,
        of: Vec<String>,
        to: Option<PathBuf>,
        light: bool,
    },
    NoErrors,
    /// `None`: the place file itself.
    Save {
        to: Option<PathBuf>,
    },
    Keep,
    Diff {
        other: PathBuf,
    },
    Test {
        name: Option<String>,
    },
    Pull {
        place: PathBuf,
        dry: bool,
    },
    Publish {
        place: u64,
        draft: bool,
    },
    Cloud {
        place: u64,
    },
    /// Any other tool of Studio's own link.
    Studio {
        tool: String,
        args: serde_json::Value,
    },
}

/// What a click means: words on the screen, or a path from the player's side.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    Words(String),
    Path(String),
}

/// All jobs of a text. An error is one sentence that names the line, what stands there and what would be right.
pub fn read(_text: &str) -> Result<Vec<Job>, String> {
    Err("not built yet".into())
}
