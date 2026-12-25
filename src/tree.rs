//! `--@ tree`: what is in a place, from its file. `finish.rs` asks for it, the child of `place.rs` runs it.
//!
//! The one idea: a thing speaks if an agent may have to name it in code: a script, a value, a gui, a remote, a prompt, or what
//! has attributes or tags. What speaks is shown one by one, and folded only with what says the very same; all else is counted.
//! From the top down each branch is opened while there is room, and a shut one says what is in it.

use crate::place::{default_of, hash, in_eight, item, read, short, write_file};
use rbx_dom_weak::types::{Ref, Variant};
use rbx_dom_weak::{Instance, WeakDom, ustr};
use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::Path;

struct Note {
    /// What it says of itself behind its name and class.
    says: String,
    /// Does it speak, or anything in it?
    speaks: bool,
    /// One number for all that it and its inside say.
    sum: u64,
}

struct Tree<'a> {
    dom: &'a WeakDom,
    notes: HashMap<Ref, Note>,
}

/// One line: things that are alike, the first of them, what is in them.
type Row = (String, Ref, String);

/// Writes `tree.txt` and `code/` into `dir` and answers the text for the agent, `room` letters at most.
pub fn tree(file: &Path, dir: &Path, room: usize) -> Result<String, String> {
    let dom = &read(file)?;
    let mut all = Tree { dom, notes: HashMap::new() };
    let things: Vec<&Instance> = dom.descendants().skip(1).collect();
    for i in things.iter().rev() {
        let (says, mut speaks) = all.say(i);
        let mut sum = vec![hash((i.class.as_str(), &says, source(i)))];
        for r in i.children() {
            speaks |= all.notes[r].speaks;
            sum.push(hash((&item(dom, *r).name, all.notes[r].sum)));
        }
        all.notes.insert(i.referent(), Note { says, speaks, sum: hash(sum) });
    }
    let line = |i: &&Instance| {
        let round = |v: [f32; 3]| v.map(|n| (f64::from(n) * 100.0).round() / 100.0);
        let at = match (get(i, "CFrame"), get(i, "Size")) {
            (Some(Variant::CFrame(c)), Some(Variant::Vector3(s))) => {
                let at = round([c.position.x, c.position.y, c.position.z]);
                format!(" at {at:?} size {:?}", round([s.x, s.y, s.z]))
            }
            _ => String::new(),
        };
        format!("{} {}{}{at}\n", all.path(i, ".", one_line), i.class, all.notes[&i.referent()].says)
    };
    let mut lines: Vec<String> = things.iter().map(line).collect();
    lines.sort();
    write_file(&dir.join("tree.txt"), lines.concat().as_bytes())?;

    let mut taken = HashSet::new();
    let mut code: Vec<(String, &str)> = vec![];
    for i in &things {
        let Some(source) = source(i) else { continue };
        let context = get(i, "RunContext").map(|v| short("Script", "RunContext", v));
        let kind = match i.class.as_str() {
            "ModuleScript" => "",
            "Script" if context.as_deref() != Some("Client") => ".server",
            _ => ".client",
        };
        let mut file = format!("code/{}{kind}.luau", all.path(i, "/", file_name));
        while !taken.insert(file.to_lowercase()) {
            file = file.replace(".luau", "~.luau"); // a namesake
        }
        code.push((file, source));
    }
    code.sort();
    make_dirs(dir, &code, |folder| {
        std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))
    })?;
    in_eight(&code, |(name, source)| write_file(&dir.join(name), source.as_bytes()))?;

    let end = format!(
        "\nevery thing with its whole path and value, parts with position and size to 0.01: {0}/tree.txt ({1} lines)\n{2} scripts, {3} lines: {0}/code",
        dir.display().to_string().replace('\\', "/"),
        lines.len(),
        code.len(),
        code.iter().map(|(_, s)| s.lines().count()).sum::<usize>()
    );
    let mut out = all.folded(room.saturating_sub(end.len()).min(6000)) + &end;
    let room = room.saturating_sub(out.chars().count());
    if code.iter().map(|(name, _)| name.len()).sum::<usize>() < room {
        let mut same: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        code.iter().for_each(|(name, source)| same.entry(source).or_default().push(name));
        let mut own: Vec<_> = same.iter().map(|(s, of)| (of.join(", "), s.trim_end())).collect();
        own.sort();
        let own: String = own.iter().map(|(of, s)| format!("\n--- {of}\n{s}")).collect();
        out += if own.chars().count() < room { &own } else { "" };
    }
    Ok(out)
}

/// Makes each parent folder of `code` once, before the eight writer threads start.
fn make_dirs(
    dir: &Path,
    code: &[(String, &str)],
    mut make: impl FnMut(&Path) -> Result<(), String>,
) -> Result<(), String> {
    let dirs: HashSet<&Path> = code.iter().filter_map(|(n, _)| Path::new(n).parent()).collect();
    dirs.into_iter().try_for_each(|d| make(&dir.join(d)))
}

/// What the file says, or what it leaves out because it is at its default.
fn get<'a>(i: &'a Instance, name: &str) -> Option<&'a Variant> {
    i.properties.get(&ustr(name)).or_else(|| default_of(&i.class, name))
}

fn source(i: &Instance) -> Option<&str> {
    let is = matches!(i.class.as_str(), "Script" | "LocalScript" | "ModuleScript");
    let text = i.properties.get(&ustr("Source"));
    is.then(|| if let Some(Variant::String(text)) = text { text } else { "" })
}

fn one_line(name: &str) -> String {
    name.replace(char::is_control, " ")
}

/// Windows drops dots and spaces at the end of a name; `..` must not lead out of the folder.
fn file_name(name: &str) -> String {
    let bad = |c: char| c.is_control() || "<>:\"/\\|?*".contains(c);
    let name: String = name.replace(bad, "_").chars().take(60).collect();
    let end = name.trim_end_matches(['.', ' ']);
    if end.is_empty() { "_".into() } else { end.into() }
}

impl Tree<'_> {
    fn say(&self, i: &Instance) -> (String, bool) {
        let db = rbx_reflection_database::get_bundled();
        let mut above =
            db.classes.get(i.class.as_str()).into_iter().flat_map(|c| db.superclasses_iter(c));
        let kind = above.find(|c| matches!(c.name, "GuiBase2d" | "ValueBase")).map(|c| c.name);
        let get = |name| get(i, name);
        let is = |name, value| get(name) == Some(&Variant::Bool(value));
        let show = |name: &str, value: &Variant| match value {
            Variant::Ref(r) => {
                self.dom.get_by_ref(*r).map_or("nil".into(), |i| self.path(i, ".", one_line))
            }
            _ => short(&i.class, name, value),
        };
        let asks = matches!(i.class.as_str(), "ProximityPrompt" | "ClickDetector");
        let calls = ["RemoteEvent", "RemoteFunction", "BindableEvent", "BindableFunction"];
        let mut speaks = kind.is_some() || asks || calls.iter().any(|c| i.class.ends_with(c));
        let mut out = String::new();
        if let Some(source) = source(i) {
            speaks = true;
            out = format!(", {} lines", source.lines().count());
        } else if kind == Some("ValueBase") {
            out = format!(" = {}", get("Value").map_or("nil".into(), |v| show("Value", v)));
        } else if speaks {
            let texts = ["Text", "PlaceholderText", "ActionText", "ObjectText"];
            let texts = texts.iter().filter_map(|name| Some(show(name, get(name)?)));
            out.extend(texts.filter(|t| t != "\"\"").map(|t| format!(" {t}")));
        }
        if speaks && (is("Enabled", false) || is("Disabled", true)) {
            out += " (off)";
        }
        if speaks && is("Visible", false) {
            out += " (hidden)";
        }
        if let Some(Variant::Attributes(all)) = get("Attributes") {
            let own = all.iter().filter(|(name, _)| !name.starts_with("RBX"));
            out.extend(own.map(|(name, v)| format!(" [{name} = {}]", show("", v))));
        }
        if let Some(Variant::Tags(all)) = get("Tags") {
            out.extend(all.iter().map(|tag| format!(" #{tag}")));
        }
        let speaks = speaks || !out.is_empty();
        (out, speaks)
    }

    fn path(&self, i: &Instance, between: &str, name: fn(&str) -> String) -> String {
        let up = |i: &&Instance| self.dom.get_by_ref(i.parent()).filter(|p| p.parent().is_some());
        let mut names: Vec<_> = std::iter::successors(Some(i), up).map(|i| name(&i.name)).collect();
        names.reverse();
        names.join(between)
    }

    /// The things right in `of`. Alike are those that say the same, and silent ones of one class with one name but for numbers.
    fn rows(&self, of: Ref) -> Vec<Row> {
        let mut groups: Vec<Vec<&Instance>> = vec![];
        let mut at = HashMap::new();
        for i in item(self.dom, of).children().iter().map(|r| item(self.dom, *r)) {
            let note = &self.notes[&i.referent()];
            let service = i.parent() == self.dom.root_ref();
            if service && !note.speaks && i.children().is_empty() {
                continue;
            }
            let like = if i.children().is_empty() {
                ""
            } else {
                i.name.trim_end_matches(|c: char| c.is_ascii_digit())
            };
            let sum =
                if note.speaks || service { note.sum } else { hash((i.class.as_str(), like)) };
            let new = groups.len();
            let at = *at.entry((note.speaks, sum)).or_insert(new);
            if at == new {
                groups.push(vec![]);
            }
            groups[at].push(i);
        }
        let row = |all: &Vec<&Instance>| {
            let (class, Note { says, speaks, .. }) =
                (all[0].class, &self.notes[&all[0].referent()]);
            let mut text = names(all, !speaks);
            if text != class.as_str() {
                let many = if all.len() > 1 { format!(": {}", all.len()) } else { String::new() };
                text += &format!("{many} {class}");
            }
            (text + says, all[0].referent(), self.inside(all))
        };
        let mut rows: Vec<Row> = groups.iter().map(row).collect();
        rows.sort_by_key(|(text, ..)| of == self.dom.root_ref() && text != "Workspace");
        rows
    }

    /// `: 5200 things (4100 Part, 900 MeshPart)`, first what speaks.
    fn inside(&self, of: &[&Instance]) -> String {
        let mut count: BTreeMap<_, i64> = BTreeMap::new();
        for i in of.iter().flat_map(|i| self.dom.descendants_of(i.referent()).skip(1)) {
            *count.entry((!self.notes[&i.referent()].speaks, i.class.as_str())).or_default() -= 1;
        }
        let sum: i64 = count.values().sum();
        let mut all: Vec<_> = count.iter().map(|((quiet, class), n)| (quiet, n, class)).collect();
        all.sort();
        if all.is_empty() {
            return String::new();
        }
        let more = if all.len() > 8 { ", and more classes" } else { "" };
        let first = all.iter().take(8).map(|(_, n, class)| format!("{} {class}", -**n));
        format!(": {} things ({}{more})", -sum, first.collect::<Vec<_>>().join(", "))
    }

    /// The tree to read. What speaks is opened first, level by level; the names of the rest get half of the room.
    fn folded(&self, room: usize) -> String {
        let root = self.dom.root_ref();
        let (mut open, mut used): (HashMap<Ref, Vec<Row>>, _) = (HashMap::new(), 0);
        for (quiet, room) in [(false, room), (true, room / 2)] {
            let mut next = VecDeque::from([(root, 0)]);
            while let Some((r, depth)) = next.pop_front() {
                if let Entry::Vacant(shut) = open.entry(r) {
                    let rows = self.rows(r);
                    let size = |row: &Row| 2 * depth + 1 + row.0.chars().count() + row.2.len();
                    let size: usize = rows.iter().map(size).sum();
                    if r != root && used + size > room {
                        continue;
                    }
                    used += size;
                    shut.insert(rows);
                }
                let more = open[&r].iter().filter(|(_, r, inside)| {
                    !inside.is_empty() && (quiet || depth == 0 || self.notes[r].speaks)
                });
                next.extend(more.map(|row| (row.1, depth + 1)));
            }
        }
        print(&open, root, 0)
    }
}

fn print(open: &HashMap<Ref, Vec<Row>>, of: Ref, depth: usize) -> String {
    let line = |(text, first, inside): &Row| {
        let inside = if open.contains_key(first) { "" } else { inside };
        format!("{}{text}{inside}\n{}", "  ".repeat(depth), print(open, *first, depth + 1))
    };
    open.get(&of).into_iter().flatten().map(line).collect()
}

/// `Block60` is `Block` and 60.
type Name = (String, Option<u64>);

/// `Floor, Shop, Block1 to Block60, Wall x4`. `silent`: gaps in the numbers do not count, and ten of these are enough.
fn names(all: &[&Instance], silent: bool) -> String {
    let cut = |i: &&Instance| {
        let text = i.name.trim_end_matches(|c: char| c.is_ascii_digit());
        let digits = &i.name[text.len()..];
        // `07` and what is longer than a number belong to the text.
        let number = digits.parse::<u64>().ok().filter(|n| n.to_string() == digits);
        (number.map_or(&*i.name, |_| text).to_owned(), number)
    };
    let mut names: Vec<Name> = all.iter().map(cut).collect();
    names.sort();
    let word = |(text, n): &Name| one_line(text) + &n.map_or(String::new(), |n| n.to_string());
    let next =
        |a: &Name, b: &Name| a.0 == b.0 && (silent || a.1 == b.1 || a.1.map(|n| n + 1) == b.1);
    let piece = |run: &[Name]| match (&run[0], &run[run.len() - 1]) {
        (a, b) if a == b && run.len() > 1 => format!("{} x{}", word(a), run.len()),
        (a, b) if run.len() > 2 => format!("{} to {}", word(a), word(b)),
        _ => run.iter().map(word).collect::<Vec<_>>().join(", "),
    };
    let mut out: Vec<String> = names.chunk_by(next).map(piece).collect();
    if silent && out.len() > 10 {
        out.splice(9.., [format!("and {} more names", out.len() - 9)]);
    }
    out.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// Red when `tree` calls `create_dir_all` once per script instead of once per unique parent folder.
    #[test]
    fn each_script_folder_is_made_once() {
        let mut code = Vec::new();
        for dir in ["code/A", "code/B/C", "code/D"] {
            for i in 0..40 {
                code.push((format!("{dir}/s{i}.luau"), ""));
            }
        }
        let mut made = Vec::new();
        make_dirs(Path::new("root"), &code, |p| {
            made.push(p.to_path_buf());
            Ok(())
        })
        .unwrap();
        assert_eq!(made.len(), 3, "expected 3 unique folders, got {}", made.len());
        made.sort();
        let wanted = ["root/code/A", "root/code/B/C", "root/code/D"].map(PathBuf::from);
        assert_eq!(made, wanted);
        // Empty script list creates no folder; a creation error is propagated.
        let mut empty = 0;
        make_dirs(Path::new("root"), &[], |_| {
            empty += 1;
            Ok(())
        })
        .unwrap();
        assert_eq!(empty, 0);
        assert_eq!(
            make_dirs(Path::new("root"), &code[..1], |_| Err("denied".into())).unwrap_err(),
            "denied"
        );
    }
}
