//! Writes the texture packs Studio already made into a place that names none, so that Studio finds nothing left to make.
//! Called by `withpacks.py`: cargo run --release --example withpacks -- <original> <out> <places saved by Studio, with packs> ...
//! The owner allows ten new files at most. So ten surfaces stay, no more, and Studio can make ten at most even if we are wrong: some keep
//! their maps and get their known pack, some are emptied as `quiet` in place.rs does it. All others become an empty Configuration.

use rbx_dom_weak::types::{ContentType, Variant};
use rbx_dom_weak::{Instance, WeakDom};
use std::collections::HashMap;

const PACK: &str = "TexturePackContent";
const WITH_PACK: usize = 7;
const EMPTIED: usize = 3;

fn read(file: &str) -> WeakDom {
    let file = std::fs::File::open(file).expect(file);
    rbx_binary::from_reader(std::io::BufReader::new(file)).expect("a place in binary form")
}

fn uri(value: &Variant) -> Option<&str> {
    match value {
        Variant::Content(c) => match c.value() {
            ContentType::Uri(u) => Some(u),
            _ => None,
        },
        _ => None,
    }
}

/// The ids of its maps, in a fixed order: what a pack is made of. The number alone counts, not how the address is written.
fn maps(surface: &Instance) -> String {
    let mut ids: Vec<String> = surface
        .properties
        .iter()
        .filter(|(name, _)| name.as_str().ends_with("Content") && name.as_str() != PACK)
        .filter_map(|(name, v)| {
            let id: String = uri(v)?.chars().filter(char::is_ascii_digit).collect();
            Some(format!("{name}={id}"))
        })
        .collect();
    ids.sort();
    ids.join(",")
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut known: HashMap<String, Variant> = HashMap::new();
    for file in &args[2..] {
        for s in read(file).descendants().filter(|i| i.class == "SurfaceAppearance") {
            if let Some((_, pack)) =
                s.properties.iter().find(|(n, v)| n.as_str() == PACK && uri(v).is_some())
            {
                known.entry(maps(s)).or_insert_with(|| pack.clone());
            }
        }
    }
    let mut dom = read(&args[0]);
    let all: Vec<_> = dom
        .descendants()
        .filter(|i| i.class == "SurfaceAppearance" || i.class == "MaterialVariant")
        .map(|i| i.referent())
        .collect();
    let (mut with_pack, mut emptied) = (0, 0);
    for r in &all {
        let s = dom.get_by_ref_mut(*r).expect("just listed");
        match known.get(&maps(s)) {
            Some(pack) if s.class == "SurfaceAppearance" && with_pack < WITH_PACK => {
                s.properties.insert(PACK.into(), pack.clone());
                with_pack += 1;
            }
            Some(_) if s.class == "SurfaceAppearance" && emptied < EMPTIED => {
                s.properties.retain(|name, _| !name.as_str().ends_with("Content"));
                emptied += 1;
            }
            _ => {
                s.class = "Configuration".into();
                s.properties.clear();
            }
        }
    }
    let out = std::fs::File::create(&args[1]).expect("the new file");
    let roots = dom.root().children().to_vec();
    rbx_binary::to_writer(std::io::BufWriter::new(out), &dom, &roots).expect("written");
    println!(
        "{} surfaces: {with_pack} keep their maps and got a known pack, {emptied} are emptied, {} are gone",
        all.len(),
        all.len() - with_pack - emptied
    );
}
