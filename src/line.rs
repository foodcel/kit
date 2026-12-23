//! Who gets the next free Studio, and is there room for one more? Plain functions; `hub.rs` asks them many times a second.
//!
//! The one idea: nobody plans. A Studio that becomes free takes the best job of that moment, and as long as jobs wait and
//! memory and processor last, one more Studio starts. What a job needs is learned from the jobs before it.

use serde_json::Value;
use std::collections::HashMap;

/// A job in the line.
#[derive(Debug, Clone, PartialEq)]
pub struct Wait {
    pub n: u32,
    pub chat: String,
    /// It goes on with this job, whose game may still be held.
    pub after: Option<u32>,
}

/// The place in `waiting` (oldest first) of the job this Studio takes. `held`: the job whose game it holds; then it takes nobody else.
/// `others`: the games that other Studios hold: a job that goes on in one of them is not for us. `chats`: one entry for each job that is played now.
pub fn next(
    waiting: &[Wait],
    held: Option<u32>,
    others: &[u32],
    chats: &[String],
) -> Option<usize> {
    if held.is_some() {
        return waiting.iter().position(|w| w.after == held);
    }
    let free = |w: &&Wait| !w.after.is_some_and(|a| others.contains(&a));
    // The chat with the fewest running jobs goes first; the older job at a tie. So a call with 40 jobs does not shut out the others.
    let best = waiting
        .iter()
        .filter(free)
        .min_by_key(|w| (chats.iter().filter(|c| **c == w.chat).count(), w.n))?;
    waiting.iter().position(|w| w.n == best.n)
}

/// Stays free for everybody else on the PC.
pub const FLOOR: f64 = 6.0;
/// With so much free one job runs all the same, so that the line never stands still.
pub const ONE_RUNS: f64 = 3.0;
/// The part of all processors that our Studios may burn together: above it one more only makes the others slower.
pub const BUSY: f64 = 0.9;

/// The most a Studio held in the last jobs of each sort, out of the lines in `days/`. A sort: the place, `world`, players, with a picture or not.
#[derive(Default)]
pub struct Sizes(HashMap<(String, String, u64, bool), Vec<f64>>);

impl Sizes {
    /// One line of `days/`, oldest first. A job that never had a Studio has no `gb` and teaches nothing.
    pub fn learn(&mut self, line: &Value) {
        let word = |k: &str| line[k].as_str().unwrap_or("").to_string();
        let Some(gb) = line["gb"].as_f64().filter(|gb| *gb > 0.0) else {
            return;
        };
        let players = line["players"].as_u64().unwrap_or(1);
        let sort = (word("place"), word("world"), players, !word("picture").is_empty());
        let last = self.0.entry(sort).or_default();
        last.push(gb);
        if last.len() > 5 {
            last.remove(0);
        }
    }

    /// GB to have ready for a job: the most of the last five of its sort. Never seen: what a 19 MB map needs (F62), and with a window
    /// what one player needs and each one more (F101, F256, F262).
    pub fn need(&self, place: &str, world: &str, players: u64, picture: bool) -> f64 {
        let sort = (place.to_string(), world.to_string(), players, picture);
        match self.0.get(&sort) {
            Some(last) => last.iter().copied().fold(0.0, f64::max),
            None if world == "window" => 4.0 + 1.7 * players.saturating_sub(1) as f64,
            None if picture => 2.1,
            None if world == "game" => 1.5,
            None => 0.8,
        }
    }
}

/// Is there memory for `more` GB? For one more Studio that is what its job needs, for a warm one what its job needs above what it holds.
/// `free`: GB of memory nobody uses; `promise`: GB Windows can still promise (F131: two different walls); `at_work`: those of ours that
/// have a job, what each holds now and what its job will need: one that is only starting holds 0. The answer for the waiting agent when not.
pub fn room(free: f64, promise: f64, at_work: &[(f64, f64)], more: f64) -> Result<(), String> {
    let free = free.min(promise);
    let grow: f64 = at_work.iter().map(|(holds, needs)| (needs - holds).max(0.0)).sum();
    let left = free - FLOOR - grow;
    let alone = at_work.is_empty() && free >= ONE_RUNS.max(more + 1.0);
    if more <= 0.0 || left >= more || alone {
        return Ok(());
    }
    Err(format!(
        "needs {more:.1} GB of memory, {:.1} to give; {} at work",
        left.max(0.0),
        at_work.len()
    ))
}

/// Does one more Studio pay? `burnt`: processors that our `studios` keep busy now, out of `all`. Only ours count: with the PC 98 % full
/// of other programs four Studios still finished 81 % more than two (one run each, lab/fit), because a job mostly waits.
/// shortcut: beside programs that take every processor for hours only the memory stops us; look at what the last start brought when that hurts.
pub fn pays(all: f64, burnt: f64, studios: usize) -> Result<(), String> {
    let one = burnt / studios.max(1) as f64;
    if burnt + one <= all * BUSY {
        return Ok(());
    }
    Err(format!("the processor is full: {studios} Studios burn {burnt:.1} of {all:.0}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn wait(n: u32, chat: &str, after: Option<u32>) -> Wait {
        Wait { n, chat: chat.into(), after }
    }

    #[test]
    fn a_call_with_many_jobs_does_not_shut_out_the_others() {
        let all = [wait(1, "a", None), wait(2, "a", None), wait(3, "b", None)];
        assert_eq!(next(&all, None, &[], &[]), Some(0));
        assert_eq!(next(&all, None, &[], &["a".into()]), Some(2));
        assert_eq!(next(&all, None, &[], &["a".into(), "b".into()]), Some(0));
        assert_eq!(next(&[], None, &[], &[]), None);
    }

    #[test]
    fn a_held_game_waits_for_its_own_next_job_only() {
        let all = [wait(1, "a", None), wait(2, "b", Some(7))];
        assert_eq!(next(&all, Some(7), &[], &[]), Some(1));
        assert_eq!(next(&all, Some(8), &[7], &[]), None);
        assert_eq!(next(&all[1..], None, &[7], &[]), None, "somebody else holds its game");
        assert_eq!(
            next(&all[1..], None, &[], &[]),
            Some(0),
            "that game is gone: anybody plays it again"
        );
    }

    #[test]
    fn a_studio_that_only_starts_counts_with_what_it_will_need() {
        assert!(room(9.3, 40.0, &[(1.6, 1.6)], 1.6).is_ok());
        let why = room(9.3, 40.0, &[(0.4, 2.4)], 1.6).unwrap_err();
        assert_eq!(why, "needs 1.6 GB of memory, 1.3 to give; 1 at work");
        assert!(room(20.0, 7.0, &[(1.0, 1.0)], 1.6).is_err(), "the promise runs out");
        let warm = room(3.0, 40.0, &[(1.0, 1.0)], -0.2);
        assert!(warm.is_ok(), "a warm Studio that holds enough asks for nothing");
    }

    #[test]
    fn one_job_always_runs() {
        assert!(room(3.2, 40.0, &[], 1.6).is_ok());
        assert!(room(3.2, 40.0, &[(1.0, 1.0)], 1.6).is_err(), "the second waits for the 6 GB");
        assert!(room(2.9, 40.0, &[], 0.5).is_err());
        assert!(room(3.2, 40.0, &[], 3.0).is_err(), "it would take all there is");
    }

    #[test]
    fn a_place_teaches_what_its_jobs_need() {
        let mut sizes = Sizes::default();
        assert_eq!(sizes.need("Town.rbxl", "game", 1, false), 1.5);
        for gb in [9.0, 1.0, 1.2, 1.1, 1.0, 0.9] {
            sizes.learn(&json!({"place": "Town.rbxl", "world": "game", "gb": gb}));
        }
        sizes.learn(&json!({"place": "Town.rbxl", "world": "game"}));
        assert_eq!(sizes.need("Town.rbxl", "game", 1, false), 1.2, "9 GB is long ago");
        assert_eq!(sizes.need("Town.rbxl", "game", 1, true), 2.1);
        assert_eq!(sizes.need("Other.rbxl", "edit", 1, false), 0.8);
    }

    #[test]
    fn a_job_with_one_player_teaches_nothing_about_eight() {
        let mut sizes = Sizes::default();
        sizes.learn(&json!({"place": "Town.rbxl", "world": "window", "gb": 3.6}));
        assert_eq!(sizes.need("Town.rbxl", "window", 1, false), 3.6);
        assert!(sizes.need("Town.rbxl", "window", 8, false) > 15.0);
    }

    #[test]
    fn the_same_rule_on_a_bigger_pc() {
        assert!(pays(16.0, 0.0, 0).is_ok(), "the first one always");
        assert!(pays(16.0, 12.0, 8).is_ok());
        assert!(pays(16.0, 13.5, 9).is_err());
        assert!(pays(48.0, 13.5, 9).is_ok());
    }
}
