//! Who gets the next free Studio, and is there room for one more? Plain functions; `hub.rs` asks them many times a second.
//!
//! The one idea: nobody plans. A Studio that becomes free takes the best job of that moment, and as long as jobs wait and
//! memory lasts, one more Studio starts.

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

/// What a Studio with a small game holds; a real map more (F62, F236). shortcut: one number for every place, until the days/ lines teach sizes.
pub const ONE: f64 = 1.6;
/// Stays free for everybody else on the PC.
pub const FLOOR: f64 = 6.0;

/// May one more Studio start? `free`: GB of memory nobody uses; `promise`: GB Windows can still promise (F131: two different walls);
/// `studios`: what each of ours holds now, 0 for one that is only starting. The answer for the waiting agent when not.
pub fn room(free: f64, promise: f64, studios: &[f64]) -> Result<(), String> {
    let grow: f64 = studios.iter().map(|gb| (ONE - gb).max(0.0)).sum();
    let left = free.min(promise) - FLOOR - grow;
    if left >= ONE {
        return Ok(());
    }
    Err(format!(
        "one more Studio needs {ONE} GB of memory, {:.1} to give; {} work",
        left.max(0.0),
        studios.len()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wait(n: u32, chat: &str, after: Option<u32>) -> Wait {
        Wait {
            n,
            chat: chat.into(),
            after,
        }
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
        assert_eq!(
            next(&all[1..], None, &[7], &[]),
            None,
            "somebody else holds its game"
        );
        assert_eq!(
            next(&all[1..], None, &[], &[]),
            Some(0),
            "that game is gone: anybody plays it again"
        );
    }

    #[test]
    fn a_studio_that_only_starts_counts_with_what_it_will_need() {
        assert!(room(7.7, 40.0, &[]).is_ok());
        assert!(
            room(7.7, 40.0, &[0.4])
                .unwrap_err()
                .contains("0.5 to give; 1 work")
        );
        assert!(room(20.0, 7.0, &[]).is_err(), "the promise runs out first");
        assert!(room(9.4, 40.0, &[2.9, 1.6]).is_ok());
    }
}
