//! Reads Roblox place files: `diff` (what a person would call different), `facts` (what to know before
//! Studio opens one), `tidy` (a copy without Studio's own noise). Others call `ask`, never the readers.
//! The idea: a damaged file makes the readers take 17 GB or die (F118), so the work runs in a short
//! child of this same exe with a cap on its memory, and only the child dies.
//! Measured (4 cores, Linux, 20,000 items, with the child's start): `facts` 0.09 s, `diff` of two 0.21 s.

use crate::win;
use rbx_dom_weak::types::{Ref, Variant};
use rbx_dom_weak::{Instance, Ustr, WeakDom, ustr};
use serde_json::{Value, json};
use std::alloc::{GlobalAlloc, Layout, System};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher, Hash};
use std::path::Path;
use std::sync::atomic::{AtomicIsize, Ordering::Relaxed};

/// Counts the bytes in use. Over the cap, which only the child sets, there are no more: it ends.
struct Capped;
#[global_allocator]
static MEMORY: Capped = Capped;
static CAP: AtomicIsize = AtomicIsize::new(isize::MAX);
static USED: AtomicIsize = AtomicIsize::new(0);

fn take(bytes: isize, get: impl FnOnce() -> *mut u8) -> *mut u8 {
    if USED.fetch_add(bytes, Relaxed) + bytes <= CAP.load(Relaxed) {
        return get();
    }
    USED.fetch_sub(bytes, Relaxed);
    std::ptr::null_mut()
}

// SAFETY: each call goes to the system unchanged or answers null, which the trait allows.
unsafe impl GlobalAlloc for Capped {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        take(l.size() as isize, || unsafe { System.alloc(l) })
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, new: usize) -> *mut u8 {
        take(new as isize - l.size() as isize, || unsafe { System.realloc(p, l, new) })
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        USED.fetch_sub(l.size() as isize, Relaxed);
        unsafe { System.dealloc(p, l) }
    }
}

/// Asks a child: `facts file`, `diff old new` (a sentence for each item) or `tidy file base out` (what it took for nobody's
/// edit without being sure).
pub fn ask(op: &str, paths: &[&Path]) -> Result<Value, String> {
    let exe = std::env::current_exe().map_err(|e| format!("kit cannot find its own exe: {e}"))?;
    let mut command = std::process::Command::new(exe);
    let run = win::no_window(command.args(["_file", op]).args(paths)).output();
    let run = run.map_err(|e| format!("kit cannot start its file reader: {e}"))?;
    if let Ok(mut answer) = serde_json::from_slice::<Value>(&run.stdout) {
        let error = answer["error"].as_str().map(str::to_owned);
        return error.map_or_else(|| Ok(answer["ok"].take()), Err);
    }
    let full = String::from_utf8_lossy(&run.stderr).contains("memory allocation of");
    let why = if full { "takes more than 3 GB of memory" } else { "makes the reader crash" };
    let names: Vec<_> =
        paths.iter().filter(|p| p.exists()).map(|p| p.display().to_string()).collect();
    let names = names.join(" or ");
    Err(format!("{names} is damaged or far too large: reading it {why}"))
}

/// `ask`, for the answers that are a list: `diff` and `tidy`.
pub fn list(op: &str, paths: &[&Path]) -> Result<Vec<String>, String> {
    let list = ask(op, paths)?;
    let list = list.as_array().into_iter().flatten();
    Ok(list.filter_map(|v| Some(v.as_str()?.to_owned())).collect())
}

/// The child's side of `ask`.
pub fn answer(op: &str, paths: &[&Path]) -> Result<Value, String> {
    CAP.store(3_000_000_000, Relaxed);
    match (op, paths) {
        ("facts", [path]) => facts(path),
        ("unread", [path]) => {
            Ok(json!(unread(path, &stored(&read(path)?))?.keys().collect::<Vec<_>>()))
        }
        ("diff", [old, new]) => compare(old, new).map(|sentences| json!(sentences)),
        ("tidy", [path, base, out]) => write_tidy(path, base, out).map(|unsure| json!(unsure)),
        _ => Err(format!("_file does not know `{op}` like that")),
    }
}

fn read(path: &Path) -> Result<WeakDom, String> {
    let bytes = std::fs::read(path);
    let bytes = bytes.map_err(|e| format!("{} cannot be read: {e}", path.display()))?;
    let bad = |why: &str| Err(format!("{} {why}", path.display()));
    // XML may begin with a mark and spaces (F128).
    let text = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    let text = text.trim_ascii_start();
    let binary = bytes.starts_with(b"<roblox!");
    if bytes.is_empty() {
        return bad("is empty");
    } else if bytes.starts_with(b"PK") {
        return bad("is a new .rbx archive, which kit cannot read yet: save it as .rbxl");
    } else if !binary && !text.starts_with(b"<roblox") && !text.starts_with(b"<?xml") {
        return bad("is no Roblox file: it does not begin like one");
    }
    let ending = path.extension().unwrap_or_default().to_ascii_lowercase();
    match ending.to_str() {
        Some("rbxl") if !binary => return bad("holds XML: its name must end in .rbxlx"),
        Some("rbxlx") if binary => return bad("is binary: its name must end in .rbxl"),
        Some("rbxl" | "rbxlx") => {}
        _ => return bad("must end in .rbxl or .rbxlx"),
    }
    let dom = if binary {
        rbx_binary::from_reader(bytes.as_slice()).map_err(|e| e.to_string())
    } else {
        let unknown = rbx_xml::DecodePropertyBehavior::ReadUnknown;
        let options = rbx_xml::DecodeOptions::new().property_behavior(unknown);
        rbx_xml::from_reader(text, options).map_err(|e| e.to_string())
    };
    dom.or_else(|e| bad(&format!("is damaged: {}", e.replace('\n', " "))))
}

fn facts(path: &Path) -> Result<Value, String> {
    let dom = read(path)?;
    let of = |class, name| {
        let value = service(&dom, class)?.properties.get(&ustr(name))?;
        Some(short(class, name, value))
    };
    Ok(json!({
        "items": dom.descendants().count() - 1,
        "NextGenerationReplication": of("Workspace", "NextGenerationReplication"),
        "HttpEnabled": of("HttpService", "HttpEnabled").is_some_and(|v| v == "true"),
    }))
}

// ---- small helpers around the class list

fn item(dom: &WeakDom, r: Ref) -> &Instance {
    dom.get_by_ref(r).expect("a listed item is there")
}

fn service<'a>(dom: &'a WeakDom, class: &str) -> Option<&'a Instance> {
    let mut all = dom.root().children().iter().map(|r| item(dom, *r));
    all.find(|i| i.class == class)
}

fn has_tag(class: &str, tag: &str) -> bool {
    let class = rbx_reflection_database::get_bundled().classes.get(class);
    class.is_some_and(|c| c.tags.iter().any(|t| format!("{t:?}") == tag))
}

fn default_of(class: &str, name: &str) -> Option<&'static Variant> {
    let db = rbx_reflection_database::get_bundled();
    db.find_default_property(db.classes.get(class)?, name)
}

fn is_nothing(value: &Variant) -> bool {
    match value {
        Variant::Ref(r) => r.is_none(),
        Variant::String(s) => s.is_empty(),
        Variant::BinaryString(b) => AsRef::<[u8]>::as_ref(b).is_empty(),
        Variant::SharedString(s) => s.data().is_empty(),
        _ => false,
    }
}

// ---- what is no edit

/// Each class with the names of the properties that the file stores for it.
fn stored(dom: &WeakDom) -> HashSet<(Ustr, Ustr)> {
    dom.descendants().flat_map(|i| i.properties.keys().map(|name| (i.class, *name))).collect()
}

/// Takes out what a save by Studio writes though nobody edited it (F120, `lab/saved.rbxl`). `other`
/// is what the place it is compared with stores. Answers what might have been an edit all the same.
fn tidy(dom: &mut WeakDom, other: &HashSet<(Ustr, Ustr)>) -> BTreeSet<String> {
    let mut unsure = BTreeSet::new();
    const NOISE: [&str; 5] =
        ["UniqueId", "HistoryId", "ScriptGuid", "NeedsPivotMigration", "CurrentCamera"];
    let stamps = service(dom, "InsertService").map_or(&[][..], |s| s.children());
    let stamps = stamps.iter().filter(|r| item(dom, **r).name == "InsertionHash");
    let mut drop: Vec<Ref> = stamps.copied().collect();
    let camera = service(dom, "Workspace").map(|w| w.properties.get(&ustr("CurrentCamera")));
    // Where the editor's camera stands is no edit. What somebody keeps inside it is.
    if let Some(Some(&Variant::Ref(r))) = camera
        && let Some(camera) = dom.get_by_ref_mut(r)
    {
        camera.properties.clear();
        drop.extend(camera.children().is_empty().then_some(r));
    }
    drop.into_iter().for_each(|r| dom.destroy(r));
    let all: Vec<Ref> = dom.descendants().map(Instance::referent).collect();
    for r in all {
        let i = dom.get_by_ref_mut(r).expect("a listed item is there");
        let class = i.class;
        i.properties.retain(|name, value| {
            if let Variant::Attributes(list) = value {
                let all = std::mem::take(list).into_iter();
                *list = all.filter(|(k, _)| !k.starts_with("RBX")).collect();
            }
            // A property newer than our class list (F122): Studio stores its default, mostly `false`.
            // If the other place stores it too, somebody may have switched it off.
            let lone = !other.contains(&(class, *name));
            let new = lone && default_of(&class, name).is_none();
            let off = new && *value == Variant::Bool(false);
            if off {
                unsure.insert(format!("{class}.{name}"));
            }
            // So Studio opens a file that says nothing about its light.
            let light = match name.as_str() {
                "Brightness" => *value == Variant::Float32(1.0),
                "Technology" => short("Lighting", name, value) == "Compatibility",
                _ => false,
            };
            !(NOISE.contains(&name.as_str())
                || class == "Workspace" && name == "WorldPivotData"
                || lone && class == "Lighting" && light
                || off
                || new && is_nothing(value))
        });
    }
    unsure
}

fn write_tidy(path: &Path, base: &Path, out: &Path) -> Result<BTreeSet<String>, String> {
    let base = stored(&read(base)?); // one place in memory at a time
    let mut dom = read(path)?;
    let unsure = tidy(&mut dom, &base);
    let mut bytes = Vec::new();
    let done = rbx_binary::to_writer(&mut bytes, &dom, dom.root().children());
    done.map_err(|e| format!("{} cannot be written again: {e}", path.display()))?;
    let done = std::fs::write(out, bytes).map(|()| unsure);
    done.map_err(|e| format!("{} cannot be written: {e}", out.display()))
}

// ---- what the reader cannot hold

/// The properties that lie in the file but that the reader leaves out without a word: a kind of value newer than the
/// library, or a name it skips. `Terrain.Voxels` with a number for the bytes, so that an edit can be seen. `held` is what
/// the reader gave. shortcut: XML is not looked at, Studio saves it only when asked to.
fn unread(path: &Path, held: &HashSet<(Ustr, Ustr)>) -> Result<BTreeMap<String, u64>, String> {
    let bytes =
        std::fs::read(path).map_err(|e| format!("{} cannot be read: {e}", path.display()))?;
    let (mut classes, mut out) = (HashMap::new(), BTreeMap::new());
    let mut rest = bytes.strip_prefix(b"<roblox!").and_then(|b| b.get(24..)).unwrap_or_default();
    while let Some((kind, data)) = chunk(&mut rest) {
        // INST: number of the class, its name. PROP: number of the class, name of the property, type, values.
        let text = (kind == b"INST" || kind == b"PROP").then(|| data.get(8..8 + number(&data, 4)?));
        let Some(name) = text.flatten().and_then(|t| str::from_utf8(t).ok()) else { continue };
        let class = number(&data, 0).unwrap_or_default();
        if kind == b"INST" {
            classes.insert(class, ustr(name));
        } else if let Some(&class) = classes.get(&class)
            && name != "Name"
            && !read_as(&class, name).iter().any(|name| held.contains(&(class, ustr(name))))
        {
            out.insert(format!("{class}.{name}"), hash(&data[4..]));
        }
    }
    Ok(out)
}

/// The next chunk: four letters, packed length (0: not packed), length, nothing, the data (F113: Studio packs with zstd).
fn chunk<'a>(rest: &mut &'a [u8]) -> Option<(&'a [u8], Cow<'a, [u8]>)> {
    let (head, tail) = rest.split_at_checked(16)?;
    let (packed, plain) = (number(head, 4)?, number(head, 8)?);
    let (data, tail) = tail.split_at_checked(if packed == 0 { plain } else { packed })?;
    *rest = tail;
    let data = match data {
        _ if packed == 0 => data.into(),
        [0x28, 0xB5, 0x2F, 0xFD, ..] => zstd::bulk::decompress(data, plain).ok()?.into(),
        _ => lz4_flex::block::decompress(data, plain).ok()?.into(),
    };
    Some((&head[..4], data))
}

fn number(bytes: &[u8], at: usize) -> Option<usize> {
    Some(u32::from_le_bytes(*bytes.get(at..)?.first_chunk()?) as usize)
}

/// All names under which the reader may give back a property: `BrickColor` comes as `Color` (F119).
fn read_as(class: &str, name: &str) -> Vec<String> {
    let db = rbx_reflection_database::get_bundled();
    let class = db.classes.get(class);
    let mut names = vec![name.to_owned()];
    let mut next = 0;
    while let (Some(class), Some(name)) = (class, names.get(next)) {
        let known = db.superclasses_iter(class).find_map(|c| c.properties.get(name.as_str()));
        // `Alias { alias_for: "Color" }`: what stands in quotes is another name.
        let kind = known.map(|p| format!("{:?}", p.kind)).unwrap_or_default();
        let new = kind.split('"').skip(1).step_by(2).filter(|n| !names.iter().any(|m| m == n));
        let new: Vec<String> = new.map(str::to_owned).collect();
        names.extend(new);
        next += 1;
    }
    names
}

// ---- the comparison

/// One place, with what the comparison needs to know about each item.
struct Side<'a> {
    dom: &'a WeakDom,
    /// All it says: properties that are not at their default, attributes, tags.
    says: HashMap<Ref, BTreeMap<Cow<'a, str>, &'a Variant>>,
    /// A number for all it says and holds, but its name.
    whole: HashMap<Ref, u64>,
    /// Which one of its namesakes it is, from 1. It is missing here if it has none.
    nth: HashMap<Ref, usize>,
}

fn says(i: &Instance) -> BTreeMap<Cow<'_, str>, &Variant> {
    let mut all = BTreeMap::new();
    for (name, value) in &i.properties {
        match value {
            Variant::Attributes(a) => {
                // Rojo's own marks for links: new ones each time.
                let own = a.iter().filter(|(k, _)| !k.starts_with("Rojo_"));
                all.extend(own.map(|(k, v)| (format!("attribute {k}").into(), v)));
            }
            Variant::Tags(t) => {
                let all_tags = t.iter().map(|t| format!("tag {t}").into());
                all.extend(all_tags.map(|t| (t, &Variant::Bool(true))));
            }
            _ if is_nothing(value) || default_of(&i.class, name) == Some(value) => {}
            _ => _ = all.insert(name.as_str().into(), value),
        }
    }
    all
}

pub fn hash(value: impl Hash) -> u64 {
    BuildHasherDefault::<DefaultHasher>::default().hash_one(value)
}

/// As text, NaN is the same as NaN (F127). Links count as one: who is who is not known yet.
fn hash_value(value: &Variant) -> u64 {
    match value {
        Variant::Ref(_) => 0,
        Variant::BinaryString(b) => hash(AsRef::<[u8]>::as_ref(b)),
        Variant::SharedString(s) => hash(s.data()),
        _ => hash(format!("{value:?}")),
    }
}

impl<'a> Side<'a> {
    fn new(dom: &'a WeakDom) -> Side<'a> {
        let mut side =
            Side { dom, says: HashMap::new(), whole: HashMap::new(), nth: HashMap::new() };
        let all: Vec<&Instance> = dom.descendants().collect();
        for i in all.into_iter().rev() {
            let mut names: HashMap<&str, Vec<Ref>> = HashMap::new();
            let mut whole = 0u64; // a sum: the order of children says nothing
            for &child in i.children() {
                let name = item(dom, child).name.as_str();
                names.entry(name).or_default().push(child);
                whole = whole.wrapping_add(hash((name, side.whole[&child])));
            }
            for namesakes in names.into_values().filter(|n| n.len() > 1) {
                side.nth.extend(namesakes.into_iter().zip(1..));
            }
            let says = says(i);
            for (name, value) in &says {
                whole = whole.wrapping_add(hash((name, hash_value(value), "own")));
            }
            side.whole.insert(i.referent(), whole);
            side.says.insert(i.referent(), says);
        }
        side
    }

    /// `Workspace.Town.Door[2]`; a name with dots stands in `["..."]` (F121).
    fn path(&self, mut r: Ref) -> String {
        let mut path = String::new();
        while let Some(i) = self.dom.get_by_ref(r).filter(|i| i.parent().is_some()) {
            let plain = |c: char| c.is_alphanumeric() || " _-".contains(c);
            let bare = !i.name.is_empty() && i.name.chars().all(plain);
            let name = if bare { format!(".{}", i.name) } else { format!("[{:?}]", i.name) };
            let nth = self.nth.get(&r).map_or(String::new(), |n| format!("[{n}]"));
            path = name + &nth + &path;
            r = i.parent();
        }
        path.trim_start_matches('.').to_owned()
    }

    /// How to name an item that only this place has.
    fn lone(&self, word: &str, r: Ref, out: &mut Vec<String>) {
        let (i, path) = (item(self.dom, r), self.path(r));
        let fixed = match self.dom.get_by_ref(i.parent()).map_or("", |p| &p.class) {
            "StarterPlayer" | "TextChatService" => has_tag(&i.class, "NotCreatable"),
            _ => i.class == "Terrain" || i.parent() == self.dom.root_ref(),
        };
        if !fixed {
            let inside = self.dom.descendants_of(r).count() - 1;
            return out.push(format!("{path}: {word} {}, {inside} items inside", i.class));
        }
        // Roblox makes these itself, a file may leave them out: only what they say and hold counts.
        let say = |(name, v): (&Cow<str>, &&Variant)| format!("{name} {}", self.show(i, name, v));
        let says: Vec<String> = self.says[&r].iter().map(say).collect();
        if !says.is_empty() {
            out.push(format!("{path}: {word} {}", says.join(", ")));
        }
        i.children().iter().for_each(|r| self.lone(word, *r, out));
    }

    fn show(&self, i: &Instance, name: &str, value: &Variant) -> String {
        if let Variant::Ref(r) = value { self.path(*r) } else { short(&i.class, name, value) }
    }
}

fn compare(old_file: &Path, new_file: &Path) -> Result<Vec<String>, String> {
    let (mut old, mut new) = (read(old_file)?, read(new_file)?); // two threads were slower
    let (in_old, in_new) = (stored(&old), stored(&new));
    let (x, y) = (unread(old_file, &in_old)?, unread(new_file, &in_new)?);
    let names = x.keys().chain(y.keys()).filter(|name| x.get(*name) != y.get(*name));
    let cannot = |name| format!("{name}: differs, but kit cannot read it: look at it in Studio");
    let mut out: Vec<String> = names.collect::<BTreeSet<_>>().into_iter().map(cannot).collect();
    tidy(&mut old, &in_new);
    tidy(&mut new, &in_old);
    let (a, b) = (Side::new(&old), Side::new(&new));
    let (mut pairs, mut next) = (vec![(old.root_ref(), new.root_ref())], 0);
    while let Some(&(old, new)) = pairs.get(next) {
        let [gone, new] = pair(&a, &b, old, new, &mut pairs);
        gone.iter().for_each(|r| a.lone("gone", *r, &mut out));
        new.iter().for_each(|r| b.lone("new", *r, &mut out));
        next += 1;
    }
    let same: HashMap<Ref, Ref> = pairs.iter().copied().collect();
    for (old, new) in pairs {
        let words = changes(&a, &b, old, new, &same);
        if !words.is_empty() {
            out.push(format!("{}: {}", b.path(new), words.join(", ")));
        }
    }
    out.sort();
    std::mem::forget((a.says, b.says)); // the child ends now anyway
    Ok(out)
}

/// Finds who is who among the children of two items that belong together, the surest first: nothing
/// changed; stands where it stood; has the same name; is the same but for its name. Answers the rest.
fn pair(a: &Side, b: &Side, old: Ref, new: Ref, pairs: &mut Vec<(Ref, Ref)>) -> [Vec<Ref>; 2] {
    let key = |side: &Side, r: Ref, step: u8| {
        let i = item(side.dom, r);
        // There is one of each service, whatever its name (F124).
        let is_service = i.parent() == side.dom.root_ref();
        let name = if is_service { "" } else { &i.name };
        let place = || i.properties.get(&ustr("CFrame")).map(hash_value);
        match step {
            0 => hash((i.class.as_str(), name, side.whole[&r])),
            1 => hash((i.class.as_str(), name, place())),
            2 => hash((i.class.as_str(), name)),
            _ => hash((i.class.as_str(), side.whole[&r])),
        }
    };
    let mut left = item(a.dom, old).children().to_vec();
    let mut right = item(b.dom, new).children().to_vec();
    for step in 0..4 {
        let mut free: HashMap<u64, VecDeque<Ref>> = HashMap::new();
        for &r in right.iter().filter(|_| !left.is_empty()) {
            free.entry(key(b, r, step)).or_default().push_back(r);
        }
        left.retain(|&l| {
            let twin = free.get_mut(&key(a, l, step)).and_then(VecDeque::pop_front);
            pairs.extend(twin.map(|r| (l, r)));
            twin.is_none()
        });
        if !free.is_empty() {
            let rest: HashSet<Ref> = free.into_values().flatten().collect();
            right.retain(|r| rest.contains(r));
        }
    }
    [left, right]
}

fn changes(a: &Side, b: &Side, old: Ref, new: Ref, same: &HashMap<Ref, Ref>) -> Vec<String> {
    let (i, j) = (item(a.dom, old), item(b.dom, new));
    let mut out = Vec::new();
    if i.name != j.name && i.parent().is_some() {
        out.push(format!("renamed, was {:?}", i.name));
    }
    let (x, y) = (&a.says[&old], &b.says[&new]);
    for name in x.keys().chain(y.keys()).collect::<BTreeSet<_>>() {
        let default = default_of(&i.class, name);
        let (from, to) = (x.get(name).copied().or(default), y.get(name).copied().or(default));
        let show = |s: &Side, v: Option<&Variant>| v.map_or("unset".into(), |v| s.show(i, name, v));
        match (from, to) {
            _ if from == to => {}
            (Some(Variant::Ref(f)), Some(Variant::Ref(t))) if same.get(f) == Some(t) => {}
            (Some(Variant::String(f)), Some(Variant::String(t))) if name == "Source" => {
                out.extend(script(f, t));
            }
            _ => match (show(a, from), show(b, to)) {
                (from, to) if from != to => out.push(format!("{name} {from} -> {to}")),
                (_, to) if to.ends_with("...") || to.ends_with(" bytes") => {
                    out.push(format!("{name} changed, still {to}"));
                }
                _ => {} // NaN, or a link to a new item at the same path
            },
        }
    }
    out
}

/// `0.45`, `Neon`, `Vector3 { x: 1.0, ...`: at most 400 letters, enough for a `CFrame`, for an agent may have to type it in.
fn short(class: &str, name: &str, value: &Variant) -> String {
    let bytes = |b: &[u8]| match str::from_utf8(b) {
        Ok(text) => format!("{text:?}"), // an attribute is text or not, the file does not say (F127)
        Err(_) => format!("{} bytes", b.len()),
    };
    let text = match value {
        Variant::BinaryString(b) => bytes(b.as_ref()),
        Variant::SharedString(s) => bytes(s.data()),
        Variant::Enum(n) if let Some(text) = enum_name(class, name, n.to_u32()) => text.to_owned(),
        _ => format!("{value:?}"), // `Float32(0.45)`: the type goes
    };
    let inner = text.split_once('(').filter(|(kind, _)| kind.chars().all(char::is_alphanumeric));
    let text = inner.and_then(|(_, t)| t.strip_suffix(')')).unwrap_or(&text);
    let cut = text.char_indices().nth(400);
    cut.map_or(text.to_owned(), |(cut, _)| format!("{}...", &text[..cut]))
}

fn enum_name(class: &str, name: &str, number: u32) -> Option<&'static str> {
    let db = rbx_reflection_database::get_bundled();
    let mut classes = db.superclasses_iter(db.classes.get(class)?);
    let property = classes.find_map(|c| c.properties.get(name))?;
    let kind = format!("{:?}", property.data_type);
    let kind = kind.strip_prefix("Enum(\"")?.strip_suffix("\")")?;
    let mut items = db.enums.get(kind)?.items.iter();
    items.find(|(_, n)| **n == number).map(|(text, _)| *text)
}

/// How many lines of a script changed, and the first of them.
fn script(old: &str, new: &str) -> Option<String> {
    let (old, new) = (old.replace("\r\n", "\n"), new.replace("\r\n", "\n"));
    let (x, y): (Vec<_>, Vec<_>) = (old.split('\n').collect(), new.split('\n').collect());
    let missing = |from: &[&str], other: &[&str]| {
        let other: HashSet<&str> = other.iter().copied().collect();
        from.iter().filter(|line| !other.contains(*line)).count()
    };
    let lines = missing(&x, &y).max(missing(&y, &x));
    let lines = lines.max(x.len().abs_diff(y.len())).max(1);
    let first = x.iter().zip(&y).take_while(|(x, y)| x == y).count();
    let text: String = y.get(first).unwrap_or(&"").chars().take(80).collect();
    let first = first + 1;
    (old != new).then(|| format!("Source {lines} lines changed, first line {first}: {text}"))
}
