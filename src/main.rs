//! kit: jobs in Roblox Studio for many agents at once. What an agent sees of it is PAGE.md, and nothing else.

#[allow(dead_code)] // until the hub uses it
mod cloud;
#[allow(dead_code)] // until the hub uses it
mod job;

fn main() {
    print!("{}", include_str!("../PAGE.md"));
}
