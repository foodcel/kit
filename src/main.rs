//! kit: jobs in Roblox Studio for many agents at once. What an agent sees of it is PAGE.md, and nothing else.

#![allow(dead_code)] // until the hub uses all of it

mod answer;
mod cloud;
mod folder;
mod job;
mod line;
mod link;
mod log;
mod play;
mod save;
mod studio;
mod win;
mod window;

fn main() {
    print!("{}", include_str!("../PAGE.md"));
}
