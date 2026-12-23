//! Who gets the next free Studio, and is there room for one more? Plain functions; `hub.rs` asks them many times a second.
//!
//! The one idea: nobody plans. A Studio that becomes free takes the best job of that moment, and as long as jobs wait and
//! memory and processor last, one more Studio starts. What a job needs is learned from the jobs before it.

use serde_json::Value;
use std::collections::HashMap;

/// A job in the line.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Wait {
    pub n: u32,
    pub chat: String,
    /// It goes on with this job, whose game may still be held.
    pub after: Option<u32>,
    /// When it was sent, in ms.
    pub sent: u64,
    /// Two jobs with the same words here most likely want the same open place.
    pub place: String,
}

/// One Studio, as the line sees it.
#[derive(Debug, Clone, Default)]
pub struct Desk {
    /// The job whose game it holds: then it takes nobody but the one that goes on with it.
    pub held: Option<u32>,
    /// What lies open there, as nobody has changed it. Empty: nothing.
    pub place: String,
    /// Whose job it plays now.
    pub chat: Option<String>,
}

/// Where in `waiting` (oldest first) stands the job that `me` takes? `served`: when a chat's job was taken last, 0 for never.
pub fn next(
    waiting: &[Wait],
    me: &Desk,
    others: &[Desk],
    served: impl Fn(&str) -> u64,
) -> Option<usize> {
    if me.held.is_some() {
        return waiting.iter().position(|w| w.after == me.held);
    }
    // A job that goes on in a game which another Studio holds is not for us.
    let free = |w: &&Wait| w.after.is_none() || others.iter().all(|o| o.held != w.after);
    // The chat with the fewest running jobs goes first, then the one that was served longest ago, then the oldest job.
    // So a call with 200 jobs does not shut out the others, also with one Studio.
    let runs = |w: &Wait| others.iter().filter(|o| o.chat.as_ref() == Some(&w.chat)).count();
    let chat = &waiting.iter().filter(free).min_by_key(|w| (runs(w), served(&w.chat), w.n))?.chat;
    // Of its jobs the one whose place lies open here costs no opening; one that lies open in another Studio is better off there.
    let far = |w: &Wait| match () {
        () if w.place == me.place => 0,
        () => 1 + others.iter().any(|o| o.place == w.place) as u8,
    };
    let best =
        waiting.iter().filter(free).filter(|w| w.chat == *chat).min_by_key(|w| (far(w), w.n))?;
    waiting.iter().position(|w| w.n == best.n)
}

/// GB that stay free for everybody else on the PC.
pub const FLOOR: f64 = 6.0;
/// What stays free when only one job runs, so that the line seldom stands still. Both numbers are the owner's (23 Dec 2026).
pub const FLOOR_OF_ONE: f64 = 3.0;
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
            None if picture => 2.2, // the big map with the better light (F307)
            None if world == "game" && players == 0 => 1.0,
            None if world == "game" => 1.5,
            None => 0.8,
        }
    }
}

/// Is there memory for a job that needs `needs` GB, in a Studio that `holds` so much already (0: a new one)?
/// `free`: GB of memory nobody uses; `promise`: GB Windows can still promise (F131: two different walls); `at_work`: the others of ours that
/// have a job, what each holds now and what its job will need: one that is only starting holds 0. The answer for the waiting agent when not.
pub fn room(
    free: f64,
    promise: f64,
    at_work: &[(f64, f64)],
    holds: f64,
    needs: f64,
) -> Result<(), String> {
    let more = (needs - holds).max(0.0);
    let grow: f64 = at_work.iter().map(|(holds, needs)| (needs - holds).max(0.0)).sum();
    let floor = if at_work.is_empty() { FLOOR_OF_ONE } else { FLOOR };
    let left = free.min(promise) - grow - floor;
    if left >= more {
        return Ok(());
    }
    Err(format!(
        "needs {more:.1} GB of memory, {:.1} to give and {floor} stay free; {} at work",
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
        Wait { n, chat: chat.into(), after, ..Wait::default() }
    }
    fn never(_: &str) -> u64 {
        0
    }
    fn plays(chat: &str) -> Desk {
        Desk { chat: Some(chat.into()), ..Desk::default() }
    }
    fn holds(n: u32) -> Desk {
        Desk { held: Some(n), ..Desk::default() }
    }

    #[test]
    fn a_call_with_many_jobs_does_not_shut_out_the_others() {
        let (all, me) =
            ([wait(1, "a", None), wait(2, "a", None), wait(3, "b", None)], Desk::default());
        assert_eq!(next(&all, &me, &[], never), Some(0));
        assert_eq!(next(&all, &me, &[plays("a")], never), Some(2));
        assert_eq!(next(&all, &me, &[plays("a"), plays("b")], never), Some(0));
        assert_eq!(next(&[], &me, &[], never), None);
    }

    #[test]
    fn with_one_studio_the_chats_take_turns() {
        let mut all: Vec<Wait> = (0..6)
            .map(|n| wait(n, "a", None))
            .chain([wait(6, "b", None), wait(7, "b", None)])
            .collect();
        let (mut served, mut order) = (std::collections::HashMap::new(), String::new());
        for turn in 1..=8 {
            let w = all.remove(
                next(&all, &Desk::default(), &[], |c| *served.get(c).unwrap_or(&0)).unwrap(),
            );
            served.insert(w.chat.clone(), turn);
            order += &w.chat;
        }
        assert_eq!(order, "ababaaaa");
    }

    #[test]
    fn a_held_game_waits_for_its_own_next_job_only() {
        let all = [wait(1, "a", None), wait(2, "b", Some(7))];
        assert_eq!(next(&all, &holds(7), &[], never), Some(1));
        assert_eq!(next(&all, &holds(8), &[holds(7)], never), None);
        assert_eq!(
            next(&all[1..], &Desk::default(), &[holds(7)], never),
            None,
            "somebody else holds its game"
        );
        assert_eq!(
            next(&all[1..], &Desk::default(), &[], never),
            Some(0),
            "that game is gone: anybody plays it again"
        );
    }

    #[test]
    fn two_studios_open_two_maps_twice_in_all() {
        let on = |n: u32| Wait { place: format!("map{}", n / 5), ..wait(n, "a", None) };
        let mut all: Vec<Wait> = (0..10).map(on).collect();
        let (mut two, mut opens) = ([Desk::default(), Desk::default()], 0);
        for turn in 0..10 {
            let [one, other] = &two;
            let (me, others) = if turn % 2 == 0 { (one, other) } else { (other, one) };
            let w = all.remove(next(&all, me, std::slice::from_ref(others), never).unwrap());
            opens += (me.place != w.place) as u32;
            two[turn % 2] = Desk { place: w.place, ..plays("a") };
        }
        assert_eq!(opens, 2);
    }

    #[test]
    fn a_studio_that_only_starts_counts_with_what_it_will_need() {
        assert!(room(9.3, 40.0, &[(1.6, 1.6)], 0.0, 1.6).is_ok());
        let why = room(9.3, 40.0, &[(0.4, 2.4)], 0.0, 1.6).unwrap_err();
        assert_eq!(why, "needs 1.6 GB of memory, 1.3 to give and 6 stay free; 1 at work");
        assert!(room(20.0, 7.0, &[(1.0, 1.0)], 0.0, 1.6).is_err(), "the promise runs out");
        assert!(room(6.1, 40.0, &[(1.0, 1.0)], 1.0, 0.8).is_ok(), "a warm Studio asks for nothing");
    }

    /// The owner's rule: one single job may run as long as 3 GB stay free, a second one needs 6 GB.
    #[test]
    fn one_job_alone_leaves_3_gb_and_two_leave_6() {
        assert!(room(4.7, 40.0, &[], 0.0, 1.6).is_ok());
        assert!(room(4.5, 40.0, &[], 0.0, 1.6).is_err(), "2.9 GB would stay");
        assert!(room(4.2, 40.0, &[], 0.5, 1.6).is_ok(), "its Studio holds a part of it already");
        assert!(room(4.7, 40.0, &[(1.0, 1.0)], 0.0, 1.6).is_err());
        assert!(room(5.9, 40.0, &[(1.0, 1.0)], 1.0, 0.8).is_err(), "not even a warm Studio");
        assert!(room(7.7, 40.0, &[(1.0, 1.0)], 0.0, 1.6).is_ok());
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
        assert_eq!(sizes.need("Town.rbxl", "game", 1, true), 2.2);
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
