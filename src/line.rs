//! Who gets the next free Studio, and is there room for one more? Plain functions; `hub.rs` asks them many times a second.
//!
//! The one idea: nobody plans. A Studio that becomes free takes the best job of that moment, and as long as jobs wait and
//! memory and processor last, one more Studio starts. What a job needs is learned from the jobs before it.

use crate::hub::Seat;
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;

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
    /// It measures frame times: nothing may take its memory away meanwhile.
    pub measures: bool,
}

/// Of one chat's jobs none is passed by one that was sent so much later (ms), though that one's place lies open. Counted from job to job, not
/// from now: a call with 200 jobs on two maps is older than this soon, and shall still open each map once.
const LATER: u64 = 60_000;

/// Where in `waiting` (oldest first) stands the job that `me` takes? `served`: when a chat's job was taken last, 0 for never.
pub fn next(
    waiting: &[Wait],
    me: &Seat,
    others: &[&Seat],
    served: impl Fn(&str) -> u64,
) -> Option<usize> {
    if me.held.is_some() {
        return waiting.iter().position(|w| w.after == me.held);
    }
    // A job that goes on in a game which another Studio holds is not for us.
    let free = |w: &&Wait| w.after.is_none() || others.iter().all(|o| o.held != w.after);
    // The chat with the fewest running jobs goes first, then the one that was served longest ago, then the oldest job.
    // So a call with 200 jobs does not shut out the others, also with one Studio.
    let runs = |w: &Wait| {
        others.iter().filter(|o| o.job.as_ref().is_some_and(|j| j.chat == w.chat)).count()
    };
    let chat = &waiting.iter().filter(free).min_by_key(|w| (runs(w), served(&w.chat), w.n))?.chat;
    // Of its jobs the one whose place lies open here costs no opening; one that lies open in another Studio is better off there.
    let far = |w: &Wait| (w.place != me.place, others.iter().any(|o| o.place == w.place), w.n);
    let his = waiting.iter().enumerate().filter(|(_, w)| free(w) && w.chat == *chat);
    let last = his.clone().map(|(_, w)| w.sent).min()? + LATER; // the numbers may stand in another order
    his.filter(|(_, w)| w.sent <= last).min_by_key(|(_, w)| far(w)).map(|(at, _)| at)
}

/// GB that stay free for everybody else on the PC.
pub const FLOOR: f64 = 6.0;
/// What stays free when only one job runs, so that the line seldom stands still. Both numbers are the owner's (23 Dec 2026).
pub const FLOOR_OF_ONE: f64 = 3.0;
/// The part of all processors that our Studios may burn together: above it one more only makes the others slower.
pub const BUSY: f64 = 0.9;

/// The place's name and the power of two of its size, `world`, players, with a picture or not. Not its path: of one big place 82 agents had a
/// copy each, and none of them would have learned from the others.
type Sort = (String, u32, String, u64, bool);

fn sort(place: &str, size: u64, world: &str, players: u64, picture: bool) -> Sort {
    let name = Path::new(place).file_name().unwrap_or_default().to_string_lossy();
    (name.into(), size.checked_ilog2().unwrap_or(0), world.into(), players, picture)
}

/// Bytes of the place that the numbers in `Sizes::need` come from.
const KNOWN: u64 = 19_000_000;
/// Up to here the guess is good enough for several jobs at once. A big file with few things in it counts as one of this size (F355).
pub const LIGHT: u64 = 25_000_000;
/// The answer for a waiting agent: see `Sizes::unseen`.
pub const FIRST: &str = "waits for the first job on a big place that kit has not seen yet: what such a job needs shows within a minute";

/// From here on (26 Dec 2026, 03:11:58) a test with several players takes 1.1 GB less (F383). What such tests took before teaches nothing.
/// shortcut: delete this and its line in `learn` after 29 Dec, when no line of before is read any more.
const LIGHTER: u64 = 1_798_272_718_000;

/// The most a Studio held in the last jobs of each sort, out of the lines in `days/`.
#[derive(Default)]
pub struct Sizes(HashMap<Sort, Vec<f64>>);

impl Sizes {
    /// One line of `days/`, oldest first. A job that never had a Studio has no `gb` and teaches nothing. Nor does one whose own loop never ended
    /// and took all there was: the place needs no such thing.
    pub fn learn(&mut self, line: &Value) {
        let word = |k: &str| line[k].as_str().unwrap_or("");
        let ate = word("why").contains("not enough memory");
        let Some(gb) = line["gb"].as_f64().filter(|gb| *gb > 0.0 && !ate) else { return };
        let players = line["players"].as_u64().unwrap_or(1);
        if players > 1 && line["began"].as_u64().is_some_and(|t| t < LIGHTER) {
            return;
        }
        // Empty: it was to take one, and none came
        let (size, picture) = (line["size"].as_u64().unwrap_or(0), !line["picture"].is_null());
        let sort = sort(word("place"), size, word("world"), players, picture);
        let last = self.0.entry(sort).or_default();
        last.push(gb);
        if last.len() > 5 {
            last.remove(0);
        }
    }

    /// What it needs is a guess, for a place bigger than any we know: such jobs begin one by one, so that a wrong guess hurts once.
    pub fn unseen(&self, place: &str, size: u64, world: &str, players: u64, picture: bool) -> bool {
        size > LIGHT && !self.0.contains_key(&sort(place, size, world, players, picture))
    }

    /// GB to have ready for a job: the most of the last five of its sort. Never seen: what a 19 MB map needs (F62). A game with several
    /// players needs one Studio for each and one for the server. Only a test started from Edit holds the first Studio too (F377).
    /// Two such tests of one place are up to 1.2 GB apart, so until five are known they count only above the guess (F394).
    /// Of a bigger file (`size` in bytes) the part that the place itself takes grows with it, the window and the picture do not. A guess.
    pub fn need(&self, place: &str, size: u64, world: &str, players: u64, picture: bool) -> f64 {
        let last = self.0.get(&sort(place, size, world, players, picture));
        let most = last.map_or(0.0, |all| all.iter().copied().fold(0.0, f64::max));
        if last.is_some_and(|all| players < 2 || all.len() == 5) {
            return most;
        }
        let studios = (players + 1) as f64;
        let (all, places) = match () {
            () if world == "direct" => (1.55 * studios + 0.3, 0.8 * studios), // F394
            () if players > 1 => (1.9 * studios + 0.8, 0.8 * studios),
            () if world == "window" => (4.0, 2.2), // F262; one of 53.5 MB on a phone's screen took 7.7 (F331)
            // The 19 MB map with the better light (F307); one of 53.5 MB took 5.9, and 5.1 without a picture (F331)
            () if picture => (1.8, 2.3),
            () if world == "game" && players > 0 => (1.3, 2.1),
            () => (0.8, 0.8),
        };
        (all + places * bigger(size)).max(most)
    }
}

/// How much bigger a place is than what our numbers come from: 0 up to 19 MB, 1 at twice that.
pub fn bigger(size: u64) -> f64 {
    (size as f64 / KNOWN as f64 - 1.0).max(0.0)
}

/// GB of memory, and GB that Windows promises to programs: two walls (F131), each reckoned by itself (F397).
pub type Both = (f64, f64);

/// Is there memory for a job that takes `more`? `free`: what nobody uses, and what Windows can still promise; `floor`: GB that stay free;
/// `at_work`: what each of the others of ours that have a job will still take. The answer for the waiting agent when not.
pub fn room(free: Both, floor: f64, at_work: &[Both], more: Both) -> Result<(), String> {
    let floor = if at_work.is_empty() { FLOOR_OF_ONE.min(floor) } else { floor };
    let wall = |free: f64, more: f64, others: fn(&Both) -> f64, what| {
        // Not all hold their most at the same moment (0.5 GB on average, 1.1 at most): the two biggest steps count in full, the others by half,
        // but no more than 0.5 GB less: what a big place takes above that it keeps, it is no short peak.
        let mut steps: Vec<f64> = at_work.iter().map(others).chain([more]).collect();
        steps.sort_by(|a, b| b.total_cmp(a));
        let (two, others) = steps.split_at(steps.len().min(2));
        let others = others.iter().map(|step| step - (step / 2.0).min(0.5));
        let grow = two.iter().sum::<f64>() + others.sum::<f64>() - more;
        let left = free - grow - floor;
        if left >= more {
            return Ok(());
        }
        Err(format!(
            "needs {more:.1} GB of {what}, {:.1} to give and {floor} stay free; {} at work",
            left.max(0.0),
            at_work.len()
        ))
    };
    wall(free.0, more.0, |b| b.0, "memory")?;
    wall(free.1, more.1, |b| b.1, PROMISED)
}
/// The second wall, for the waiting agent: Windows can refuse memory while much of it is free.
pub const PROMISED: &str = "memory promised by Windows";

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

/// Our Studios stand behind everybody's programs, so that the owner does not feel them. When others take nearly every processor there is
/// nothing left for them there: then they stand beside (F347). There the others keep more than half, and with less they left room for ours
/// behind them, too. `spare`: processors that nobody used just now.
pub fn beside(now: bool, all: f64, spare: f64, ours: f64) -> bool {
    let most = if now { 0.5 } else { 0.85 };
    spare < 0.05 * all && all - spare - ours > most * all
}

/// So many Studios of ours may be open at once. When the PC is ours, three for four processors: one at work burns nearly one, and Windows a fifth
/// of the PC for them. With one for each, games stood still for seconds, and the PC made no more jobs (F351). By day two of three that Roblox lets
/// this PC run (`his`: 12 here, F349): ours do not ask it (`switches` in studio.rs), but the owner's own does, and it and a test of his with two
/// players (4) always find a place.
pub fn most(day: bool, his: usize, processors: usize) -> usize {
    let all = processors * 3 / 4;
    if day { all.min(his * 2 / 3) } else { all }.max(4)
}

/// Why a job that takes so many Studios would wait for ever by the rule of this hour. Only a game with many players does.
pub fn never(studios: usize, most: usize) -> Option<String> {
    let (players, fit) = (studios.saturating_sub(2), most.saturating_sub(2));
    let why = format!(
        "{players} players need {studios} Studios, at this hour kit opens {most} at most. Right: players={fit} or fewer"
    );
    (studios > most).then_some(why)
}

/// Do so many `more` Studios find a place beside `ours`? The answer for the waiting agent when not.
pub fn roof(ours: usize, more: usize, most: usize) -> Result<(), String> {
    let left = most.saturating_sub(ours);
    if more <= left {
        return Ok(());
    }
    let s = if more == 1 { "" } else { "s" };
    Err(format!(
        "needs {more} more Studio{s}, {left} to give: at this hour kit opens {most} at most, {ours} are open"
    ))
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

    /// Red when a call with many jobs shuts out the others: beside running Studios, and with one, where the chats take turns.
    #[test]
    fn the_chats_share() {
        let list = |chats: &str| -> Vec<Wait> {
            (0..).zip(chats.chars()).map(|(n, c)| wait(n, &c.to_string(), None)).collect()
        };
        let (me, a) = (Seat::default(), Seat { job: Some(wait(9, "a", None)), ..Seat::default() });
        assert_eq!(next(&list("aab"), &me, &[&a], never), Some(2));
        let (mut all, mut order) = (list("aaaaaabb"), String::new());
        while !all.is_empty() {
            let served = |c: &str| order.rfind(c).map_or(0, |at| at as u64 + 1);
            let w = all.remove(next(&all, &me, &[], served).unwrap());
            order += &w.chat;
        }
        assert_eq!(order, "ababaaaa");
    }

    /// Red when the owner has to share his processors with us though only we fill them, and when ours starve behind others.
    #[test]
    fn beside_the_others_only_while_they_fill_the_pc() {
        assert!(!beside(false, 16.0, 0.0, 15.0), "we alone fill it");
        assert!(!beside(false, 16.0, 3.0, 0.1), "there is room");
        assert!(beside(false, 16.0, 0.1, 0.5));
        assert!(beside(true, 16.0, 0.1, 6.0), "now ours have their share, and stay");
        assert!(!beside(true, 16.0, 1.0, 6.0), "there is room again");
        assert!(!beside(true, 16.0, 0.1, 15.0), "the others have gone, and we alone fill it");
    }

    #[test]
    fn a_held_game_waits_for_its_own_next_job_only() {
        let holds = |n: u32| Seat { held: Some(n), ..Seat::default() };
        let (all, free) = ([wait(1, "a", None), wait(2, "b", Some(7))], Seat::default());
        assert_eq!(next(&all, &holds(7), &[], never), Some(1));
        assert_eq!(next(&all, &holds(8), &[&holds(7)], never), None);
        assert_eq!(next(&all[1..], &free, &[&holds(7)], never), None, "somebody else holds it");
        assert_eq!(next(&all[1..], &free, &[], never), Some(0), "it is gone: anybody plays it");
    }

    #[test]
    fn two_studios_open_two_maps_twice_in_all() {
        let on = |n: u32| Wait { place: format!("map{}", n / 5), ..wait(n, "a", None) };
        let mut all: Vec<Wait> = (0..10).map(on).collect();
        let (mut two, mut opens) = ([Seat::default(), Seat::default()], 0);
        for turn in 0..10 {
            let (me, other) = (&two[turn % 2], &two[1 - turn % 2]);
            let w = all.remove(next(&all, me, &[other], never).unwrap());
            opens += u32::from(me.place != w.place);
            two[turn % 2] = Seat { place: w.place.clone(), job: Some(w), ..Seat::default() };
        }
        assert_eq!(opens, 2);
    }

    /// Red when a job whose place lies open here passes an older one of its chat again and again: j86 waited 212 s that way.
    #[test]
    fn a_job_is_passed_only_by_those_sent_soon_after_it() {
        let on = |n: u32, place: &str, sent: u64| {
            let place = place.into();
            Wait { place, sent: sent * 1000, ..wait(n, "a", None) }
        };
        let me = Seat { place: "Town".into(), ..Seat::default() };
        let two = |sent| next(&[on(86, "Hill", 183), on(247, "Town", sent)], &me, &[], never);
        assert_eq!(two(184), Some(1), "its place lies open here");
        assert_eq!(two(268), Some(0), "sent 85 s later");
        // Two calls at once: the one sent later has got the lower number
        let swapped = [on(86, "Town", 268), on(247, "Hill", 183)];
        assert_eq!(next(&swapped, &me, &[], never), Some(1));
    }

    /// The owner's rule: one single job may run as long as 3 GB stay free, a second one needs 6 GB.
    #[test]
    fn one_job_alone_leaves_3_gb_and_two_leave_6() {
        let fits =
            |free, at_work: &[Both], holds| room((free, 40.0), FLOOR, at_work, (1.6 - holds, 2.1));
        assert!(fits(4.7, &[], 0.0).is_ok());
        assert!(fits(4.5, &[], 0.0).is_err(), "2.9 GB would stay");
        assert!(fits(4.2, &[], 0.5).is_ok(), "its Studio holds a part of it already");
        assert!(fits(7.7, &[(0.0, 0.0)], 0.0).is_ok());
        assert!(fits(7.5, &[(0.0, 0.0)], 0.0).is_err());
        assert!(fits(6.1, &[(0.0, 0.0)], 1.6).is_ok(), "a warm Studio asks for nothing");
        assert!(fits(5.9, &[(0.0, 0.0)], 1.6).is_err(), "not even a warm Studio");
        // One that only starts counts with what it will need
        let why = fits(9.3, &[(2.0, 2.0)], 0.0).unwrap_err();
        assert_eq!(why, "needs 1.6 GB of memory, 1.3 to give and 6 stay free; 1 at work");
        assert!(fits(12.0, &[(0.6, 0.6); 10], 0.0).is_ok(), "ten do not grow at once");
        let ours = |free, at_work: &[Both]| room((free, 40.0), 2.0, at_work, (1.6, 2.1));
        assert!(ours(3.7, &[(0.0, 0.0)]).is_ok(), "the owner gives us the PC: all but 2 GB");
        assert!(ours(3.5, &[]).is_err());
    }

    #[test]
    fn a_place_teaches_what_its_jobs_need() {
        let mut sizes = Sizes::default();
        const MB: u64 = 1_000_000;
        let need = |s: &Sizes, world, players, picture| {
            s.need("C:/a/Town.rbxl", 5 * MB, world, players, picture)
        };
        assert_eq!(need(&sizes, "game", 1, false), 1.3);
        for gb in [9.0, 1.0, 1.2, 1.1, 1.0, 0.9] {
            let line =
                json!({"place": "C:/b/Town.rbxl", "size": 6 * MB, "world": "game", "gb": gb});
            sizes.learn(&line);
        }
        sizes.learn(&json!({"place": "Town.rbxl", "size": 5 * MB, "world": "game"}));
        let line = json!({"place": "Town.rbxl", "size": 5 * MB, "world": "window", "gb": 3.6});
        sizes.learn(&line);
        assert_eq!(need(&sizes, "game", 1, false), 1.2, "9 GB is long ago");
        let why = "part 8, not enough memory (from line 1542)";
        sizes.learn(
            &json!({"place": "Town.rbxl", "size": 5 * MB, "world": "game", "gb": 5.8, "why": why}),
        );
        assert_eq!(need(&sizes, "game", 1, false), 1.2, "a loop without an end is not the place's");
        assert_eq!(need(&sizes, "game", 1, true), 1.8, "a picture is another sort");
        assert_eq!(need(&sizes, "window", 1, false), 3.6);
        // Red when a job whose picture never came makes the jobs without one look bigger (83 lines up to 27 Dec)
        sizes.learn(&json!({"place": "Town.rbxl", "size": 5 * MB, "world": "game", "gb": 2.3, "picture": ""}));
        assert_eq!([need(&sizes, "game", 1, false), need(&sizes, "game", 1, true)], [1.2, 2.3]);
        let guess = need(&sizes, "direct", 2, true);
        assert!((4.9..5.0).contains(&guess), "{guess}");
        sizes.learn(&json!({"place":"Town.rbxl","size":5*MB,"world":"direct","players":2,"picture":"a.jpg","gb":5.8}));
        assert_eq!(need(&sizes, "direct", 2, true), 5.8);
        // Red when one test that ended early makes the next one of its place look small, or when what tests took before 26 Dec still counts
        let mut teach = |began: u64, gb: f64| {
            sizes.learn(&json!({"place": "Town.rbxl", "size": 5 * MB, "world": "direct", "players": 2, "picture": null, "began": began, "gb": gb}));
            sizes.need("Town.rbxl", 5 * MB, "direct", 2, false)
        };
        assert_eq!(teach(LIGHTER - 1, 7.1), guess);
        (0..4).for_each(|_| assert_eq!(teach(LIGHTER, 4.4), guess));
        assert_eq!(teach(LIGHTER, 4.5), 4.5, "five are known");
        let two = need(&sizes, "window", 2, true);
        assert_eq!((two * 10.0).round(), 65.0, "one player says nothing about two");
        // The same name, but ten times the file: what the small one took says nothing
        let big = |world, players, picture| {
            let gb = sizes.need("Town.rbxl", 57 * MB, world, players, picture);
            (gb * 10.0).round() / 10.0
        };
        let all = [big("edit", 1, false), big("game", 1, false), big("game", 1, true)];
        assert_eq!(all, [2.4, 5.5, 6.4]);
        assert_eq!([big("window", 1, false), big("window", 2, false)], [8.4, 11.3]);
    }

    /// Red when a number of one PC holds on every PC, or when by day the owner's own Studio finds no place.
    #[test]
    fn as_many_studios_as_the_pc_carries_and_by_day_four_places_for_the_owner() {
        assert_eq!([most(true, 12, 16), most(false, 12, 16)], [8, 12], "32 GB, 16 processors");
        assert_eq!([most(true, 12, 48), most(false, 12, 48)], [8, 36], "64 GB, 24 cores");
        assert_eq!([most(true, 12, 6), most(false, 12, 6)], [4, 4], "64 GB, 6 processors");
        assert_eq!([most(true, 3, 4), most(false, 3, 4)], [4, 4], "one test with two players");
        assert!(roof(7, 1, 8).is_ok() && roof(4, 4, 8).is_ok());
        assert_eq!(
            roof(6, 4, 8).unwrap_err(),
            "needs 4 more Studios, 2 to give: at this hour kit opens 8 at most, 6 are open"
        );
        assert_eq!(
            roof(9, 1, 8).unwrap_err(), // the night is over, and they end one by one
            "needs 1 more Studio, 0 to give: at this hour kit opens 8 at most, 9 are open"
        );
    }

    #[test]
    fn a_game_that_never_finds_its_places_hears_so() {
        let why = "8 players need 10 Studios, at this hour kit opens 8 at most. Right: players=6 or fewer";
        assert_eq!(super::never(10, 8).as_deref(), Some(why));
        assert_eq!(
            [super::never(8, 8), super::never(10, 16), super::never(1, 4)],
            [None, None, None]
        );
    }

    #[test]
    fn the_same_rule_on_a_bigger_pc() {
        assert!(pays(16.0, 0.0, 0).is_ok(), "the first one always");
        assert!(pays(16.0, 12.0, 8).is_ok());
        assert!(pays(16.0, 13.5, 9).is_err());
        assert!(pays(48.0, 13.5, 9).is_ok());
    }
}
