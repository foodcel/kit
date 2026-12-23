//! Reads Roblox place files: `diff` (what a person would call different), `facts` (what to know before
//! Studio opens one), `tidy` (a copy without Studio's own noise). Others call `ask`, never the readers.
//! The idea: a damaged file makes the readers take 17 GB or die (F118), so the work runs in a short
//! child of this same exe with a cap on its memory, and only the child dies.
//! `quiet` and `put_back` hide the maps of surfaces from Studio and bring them back, `unread` names what the reader
//! drops: these three look at the raw chunks, for there nothing gets lost.
//! Measured on the owner's PC, others at work, with the child's start: `diff` of two places of 4.5 MB 0.15 s, of two of
//! 346 MB 3.4 s and 1.7 GB; `quiet` and `put_back` of 19 MB with 151 surfaces 0.10 s each.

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
        ("quiet", [path, out, packs]) => write_quiet(path, out, packs).map(|n| json!(n)),
        ("put_back", [path, out]) => {
            write_file(out, &put_back(&bytes_of(path)?)?).map(|()| json!(null))
        }
        _ => Err(format!("_file does not know `{op}` like that")),
    }
}

fn read(path: &Path) -> Result<WeakDom, String> {
    let bytes = bytes_of(path)?;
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

/// Is it what Roblox puts there itself? An empty text is an edit where the default is `Label`.
fn is_default(class: &str, name: &str, value: &Variant) -> bool {
    default_of(class, name)
        .map_or(is_nothing(value), |d| d == value || is_nothing(d) && is_nothing(value))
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
            let lone = !other.contains(&(class, *name));
            // So Studio opens a file that says nothing about these.
            let silent = match (class.as_str(), name.as_str()) {
                ("Lighting", "Brightness") => *value == Variant::Float32(1.0),
                ("Lighting", "Technology") => short(&class, name, value) == "Compatibility",
                ("StarterGui", "CopyWithoutCharacter") => *value == Variant::Bool(false),
                ("Workspace", "UseNewLuauTypeSolver") => short(&class, name, value) == "Disabled",
                _ => false,
            };
            // A property newer than our class list (F122): Studio stores its default, mostly `false`.
            // If the other place stores it too, somebody may have switched it off.
            let off = *value == Variant::Bool(false) && default_of(&class, name).is_none();
            if lone && off && !silent {
                unsure.insert(format!("{class}.{name}"));
            }
            // Studio writes every property out. Rojo's class list is older and takes the defaults it
            // does not know for edits: a file of its own for each script.
            !(NOISE.contains(&name.as_str())
                || class == "Workspace" && name == "WorldPivotData"
                || lone && (off || silent || is_default(&class, name, value)))
        });
    }
    unsure
}

fn write_tidy(path: &Path, base: &Path, out: &Path) -> Result<BTreeSet<String>, String> {
    let base = stored(&read(base)?); // one place in memory at a time
    let mut dom = read(path)?;
    let unsure = tidy(&mut dom, &base);
    write_file(out, &binary_of(&dom, path)?).map(|()| unsure)
}

fn binary_of(dom: &WeakDom, path: &Path) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    let done = rbx_binary::to_writer(&mut bytes, dom, dom.root().children());
    done.map_err(|e| format!("{} cannot be written again: {e}", path.display()))?;
    Ok(bytes)
}

fn write_file(out: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(out, bytes).map_err(|e| format!("{} cannot be written: {e}", out.display()))
}

// ---- what the reader cannot hold

/// The properties that lie in the file but that the reader leaves out without a word: a kind of value newer than the
/// library, or a name it skips. `Terrain.Voxels` with a number for the bytes, so that an edit can be seen. `held` is what
/// the reader gave. shortcut: XML is not looked at, Studio saves it only when asked to.
fn unread(path: &Path, held: &HashSet<(Ustr, Ustr)>) -> Result<BTreeMap<String, u64>, String> {
    let bytes = bytes_of(path)?;
    let (mut classes, mut out) = (HashMap::new(), BTreeMap::new());
    if !bytes.starts_with(b"<roblox!") {
        return Ok(out);
    }
    for chunk in chunks(&bytes)? {
        let data = if is(chunk, b"INST") || is(chunk, b"PROP") { unpack(chunk)? } else { continue };
        let (class, name, _) = head(&data)?;
        if is(chunk, b"INST") {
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

fn bytes_of(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("{} cannot be read: {e}", path.display()))
}

const TORN: &str = "this place is damaged: a chunk of it ends too early";

/// The chunks of a binary place as they lie there, each with its 16 bytes before the data: four letters, packed length (0:
/// not packed), length, nothing.
fn chunks(bytes: &[u8]) -> Result<Vec<&[u8]>, String> {
    let (mut all, mut rest) = (Vec::new(), bytes.get(32..).ok_or(TORN)?);
    while !rest.is_empty() {
        let (packed, plain) = (number(rest, 4)?, number(rest, 8)?);
        let len = 16 + if packed == 0 { plain } else { packed };
        let (chunk, next) = rest.split_at_checked(len).ok_or(TORN)?;
        all.push(chunk);
        rest = next;
    }
    Ok(all)
}

fn is(chunk: &[u8], kind: &[u8]) -> bool {
    chunk.starts_with(kind)
}

fn unpack(chunk: &[u8]) -> Result<Cow<'_, [u8]>, String> {
    let (packed, plain, data) = (number(chunk, 4)?, number(chunk, 8)?, &chunk[16..]);
    let bad = |e: String| format!("this place is damaged: {e}");
    Ok(match data {
        _ if packed == 0 => data.into(),
        // So Studio packs, Rojo the other way.
        [0x28, 0xB5, 0x2F, 0xFD, ..] => {
            zstd::bulk::decompress(data, plain).map_err(|e| bad(e.to_string()))?.into()
        }
        _ => lz4_flex::block::decompress(data, plain).map_err(|e| bad(e.to_string()))?.into(),
    })
}

/// INST: number of the class, its name, a sign, how many. PROP: number of the class, name of the property, kind, values.
fn head(data: &[u8]) -> Result<(usize, &str, &[u8]), String> {
    let (name, rest) = text(data.get(4..).ok_or(TORN)?)?;
    Ok((number(data, 0)?, str::from_utf8(name).map_err(|_| TORN)?, rest))
}

/// A text with its length before it, and what comes after it.
fn text(bytes: &[u8]) -> Result<(&[u8], &[u8]), String> {
    let len = number(bytes, 0)?;
    Ok(bytes[4..].split_at_checked(len).ok_or(TORN)?)
}

fn number(bytes: &[u8], at: usize) -> Result<usize, String> {
    let four = bytes.get(at..).and_then(|b| b.first_chunk()).ok_or(TORN)?;
    Ok(u32::from_le_bytes(*four) as usize)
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

// ---- surfaces: Studio must not see their maps

/// For each of these with maps and without a pack Studio makes an asset on the owner's account, at each open (F271).
const SURFACES: [&str; 2] = ["SurfaceAppearance", "MaterialVariant"];
/// Newer files put `Content` at the end of these names. The pack is made of the others.
const MAPS: [&str; 5] = ["ColorMap", "EmissiveMask", "MetalnessMap", "NormalMap", "RoughnessMap"];
const PACK: &str = "TexturePack";
const PACK_NOW: &str = "TexturePackContent";
const NOTE: &str = "kit_maps";
const ATTRIBUTES: &str = "AttributesSerialize";
/// Off until the owner's test has shown that Studio makes nothing for a surface that names its pack. On: those keep
/// their maps, and one whose pack another file told gets it.
const TRUST_PACKS: bool = false;

/// Maps -> pack, from every place that went through here. `<home>/packs.json`.
type Packs = BTreeMap<String, String>;

/// One property of all surfaces of one class.
struct Column {
    /// The chunk it stands in. A new one has none yet.
    at: Option<usize>,
    kind: u8,
    values: Vec<Vec<u8>>,
}

/// The surfaces of a place with their maps, packs and attributes; everything else stays as it lies there.
struct Surfaces<'a> {
    bytes: &'a [u8],
    chunks: Vec<&'a [u8]>,
    count: BTreeMap<usize, usize>,
    columns: BTreeMap<(usize, String), Column>,
}

fn is_map(name: &str) -> bool {
    MAPS.contains(&name.trim_end_matches("Content"))
}

fn is_pack(name: &str) -> bool {
    name.trim_end_matches("Content") == PACK
}

impl<'a> Surfaces<'a> {
    /// `None`: the place has none. The class list alone says so, nothing else is unpacked.
    fn find(bytes: &'a [u8], look_anyway: bool) -> Result<Option<Surfaces<'a>>, String> {
        let chunks = chunks(bytes)?;
        let mut found =
            Surfaces { bytes, chunks, count: BTreeMap::new(), columns: BTreeMap::new() };
        for chunk in found.chunks.iter().filter(|c| is(c, b"INST")) {
            let data = unpack(chunk)?;
            let (class, name, rest) = head(&data)?;
            if SURFACES.contains(&name) {
                found.count.insert(class, number(rest, 1)?);
            }
        }
        if found.count.is_empty() && !look_anyway {
            return Ok(None);
        }
        for (at, chunk) in found.chunks.iter().enumerate().filter(|(_, c)| is(c, b"PROP")) {
            let data = unpack(chunk)?;
            let (class, name, rest) = head(&data)?;
            let Some(&count) = found.count.get(&class) else {
                if name == ATTRIBUTES && note(rest).is_some() {
                    return Err(format!(
                        "something that is no surface has the attribute `{NOTE}`, which belongs to kit: \
                        take it away, copy attributes without it"
                    ));
                }
                continue;
            };
            if is_map(name) || is_pack(name) || name == ATTRIBUTES {
                let (&kind, rest) = rest.split_first().ok_or(TORN)?;
                let values =
                    values(kind, rest, count).map_err(|e| format!("{name} of a surface: {e}"))?;
                found
                    .columns
                    .insert((class, name.to_owned()), Column { at: Some(at), kind, values });
            }
        }
        Ok(Some(found))
    }

    /// Each surface: the number of its class and its own in there.
    fn each(&self) -> Vec<(usize, usize)> {
        self.count.iter().flat_map(|(class, n)| (0..*n).map(|i| (*class, i))).collect()
    }

    /// What of its properties is not empty, by name.
    fn has(&self, class: usize, i: usize, which: fn(&str) -> bool) -> BTreeMap<String, String> {
        let all = self.columns.range((class, String::new())..(class + 1, String::new()));
        let all = all.filter(|((_, name), c)| which(name) && !c.values[i].is_empty());
        all.map(|((_, name), c)| (name.clone(), String::from_utf8_lossy(&c.values[i]).into()))
            .collect()
    }

    fn value(&mut self, class: usize, i: usize, name: &str) -> &mut Vec<u8> {
        let kind = if name.ends_with("Content") { CONTENT } else { TEXT };
        let count = self.count[&class];
        let new = || Column { at: None, kind, values: vec![vec![]; count] };
        &mut self.columns.entry((class, name.to_owned())).or_insert_with(new).values[i]
    }

    /// The same place with these columns. A new one stands before the list of parents, as all properties do.
    fn write(self) -> Vec<u8> {
        let chunk = |((class, name), c): (&(usize, String), &Column)| {
            let mut data = (*class as u32).to_le_bytes().to_vec();
            put_text(&mut data, name.as_bytes());
            data.push(c.kind);
            put_values(&mut data, c);
            let len = (data.len() as u32).to_le_bytes();
            [b"PROP\0\0\0\0", &len[..], &[0; 4], &data].concat()
        };
        let (old, new): (Vec<_>, Vec<_>) = self.columns.iter().partition(|(_, c)| c.at.is_some());
        let old: HashMap<_, _> = old.into_iter().map(|c| (c.1.at, chunk(c))).collect();
        let new = new.into_iter().map(chunk).collect::<Vec<_>>().concat();
        let mut out = self.bytes[..32].to_vec();
        for (at, chunk) in self.chunks.iter().enumerate() {
            if is(chunk, b"PRNT") {
                out.extend(&new);
            }
            out.extend(old.get(&Some(at)).map_or(*chunk, |c| c));
        }
        out
    }
}

const TEXT: u8 = 0x01;
const CONTENT: u8 = 0x22;

/// Texts stand one after the other. `Content` has a list of kinds first (0 nothing, 1 an address), then the addresses.
fn values(kind: u8, bytes: &[u8], count: usize) -> Result<Vec<Vec<u8>>, String> {
    let (kinds, mut rest) = match kind {
        TEXT => (vec![1; count], bytes),
        CONTENT => {
            let (kinds, rest) = bytes.split_at_checked(4 * count).ok_or(TORN)?;
            // Four rows of bytes, the lowest last, and each number doubled.
            let (high, low) = kinds.split_at(3 * count);
            if high.iter().any(|b| *b != 0) || low.iter().any(|b| *b > 2) {
                return Err("kit knows only maps with an address".into());
            }
            (low.iter().map(|b| b / 2).collect(), rest.get(4..).ok_or(TORN)?)
        }
        _ => return Err(format!("a kind of value kit does not know ({kind})")),
    };
    let mut one = |kind: u8| -> Result<Vec<u8>, String> {
        if kind == 0 {
            return Ok(vec![]);
        }
        let (value, next) = text(rest)?;
        rest = next;
        Ok(value.to_vec())
    };
    let all = kinds.into_iter().map(&mut one).collect::<Result<_, _>>()?;
    let end: &[u8] = if kind == CONTENT { &[0; 8] } else { &[] }; // no objects, neither inside nor outside of the file
    if rest == end { Ok(all) } else { Err("it holds more than kit knows".into()) }
}

fn put_values(out: &mut Vec<u8>, column: &Column) {
    let all = &column.values;
    if column.kind == TEXT {
        return all.iter().for_each(|v| put_text(out, v));
    }
    out.extend(vec![0; 3 * all.len()]);
    out.extend(all.iter().map(|v| if v.is_empty() { 0 } else { 2 }));
    let full: Vec<_> = all.iter().filter(|v| !v.is_empty()).collect();
    out.extend((full.len() as u32).to_le_bytes());
    full.into_iter().for_each(|v| put_text(out, v));
    out.extend([0; 8]);
}

fn put_text(out: &mut Vec<u8>, text: &[u8]) {
    out.extend((text.len() as u32).to_le_bytes());
    out.extend(text);
}

/// The note among the attributes of an item: how many, then name, kind (2 is a text) and value of each. Found by its
/// bytes, so the others may be of kinds we do not know. Answers where it begins, its text and where it ends.
fn note(attributes: &[u8]) -> Option<(usize, &[u8], usize)> {
    let sign = [&[8, 0, 0, 0], NOTE.as_bytes(), &[2]].concat();
    let start = attributes.windows(sign.len()).position(|w| w == sign)?;
    let (value, _) = text(&attributes[start + sign.len()..]).ok()?;
    Some((start, value, start + sign.len() + 4 + value.len()))
}

/// The place Studio may see: the maps and packs of each surface are empty and stand in a note among its attributes, so they
/// go with it wherever it is moved or cloned. And how many it were; with 0 it is the same place.
pub fn quiet(bytes: &[u8], packs: &Packs) -> Result<(Vec<u8>, usize), String> {
    let Some(mut all) = Surfaces::find(bytes, false)? else { return Ok((bytes.to_vec(), 0)) };
    let mut quieted = 0;
    for (class, i) in all.each() {
        let maps = all.has(class, i, is_map);
        let pack = all.has(class, i, is_pack);
        if maps.is_empty() {
            continue; // nothing to make a pack of
        }
        if note(all.value(class, i, ATTRIBUTES)).is_some() {
            return Err(format!(
                "a surface has the attribute `{NOTE}` already: this is a copy kit made for Studio, \
                take the place itself"
            ));
        }
        let known = pack.values().next().or(packs.get(&key(&maps))).filter(|_| TRUST_PACKS);
        if let Some(known) = known.cloned() {
            *all.value(class, i, PACK_NOW) = known.into();
            continue;
        }
        let old: BTreeMap<_, _> = maps.into_iter().chain(pack).collect();
        old.keys().for_each(|name| all.value(class, i, name).clear());
        let attributes = all.value(class, i, ATTRIBUTES);
        let count = if attributes.is_empty() { 0 } else { number(attributes, 0)? as u32 };
        let mut new = (count + 1).to_le_bytes().to_vec();
        new.extend(attributes.get(4..).unwrap_or_default());
        put_text(&mut new, NOTE.as_bytes());
        new.push(2);
        put_text(&mut new, json!(old).to_string().as_bytes());
        *attributes = new;
        quieted += 1;
    }
    if quieted == 0 && !TRUST_PACKS {
        return Ok((bytes.to_vec(), 0));
    }
    Ok((all.write(), quieted))
}

/// What Studio saved of a quiet place, with the maps in it again. A map that was set anew meanwhile stays, and then the
/// old pack is wrong and stays away. An error means: do not save.
pub fn put_back(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut all = Surfaces::find(bytes, true)?.expect("it looked anyway");
    for (class, i) in all.each() {
        let attributes = all.value(class, i, ATTRIBUTES);
        let Some((start, old, end)) = note(attributes) else { continue };
        let old: BTreeMap<String, String> = serde_json::from_slice(old).map_err(|_| {
            format!(
                "the attribute `{NOTE}` of a surface was changed, so kit cannot put its maps back"
            )
        })?;
        let count = number(attributes, 0)? as u32 - 1;
        let rest = [&attributes[4..start], &attributes[end..]].concat();
        *attributes = if count == 0 { vec![] } else { [&count.to_le_bytes()[..], &rest].concat() };
        let new = all.has(class, i, is_map);
        let set = |name: &str| new.keys().any(|n| n.trim_end_matches("Content") == name);
        for (name, value) in old {
            let short = name.trim_end_matches("Content");
            if set(short) || short == PACK && !new.is_empty() {
                continue;
            }
            // Studio may have saved it under the newer name.
            let other = format!("{short}Content");
            let there = |name: &String| all.columns.contains_key(&(class, name.clone()));
            let name = if !there(&name) && there(&other) { other } else { name };
            *all.value(class, i, &name) = value.into();
        }
    }
    Ok(all.write())
}

/// The numbers of its maps: what a pack is made of, however the address is written.
fn key(maps: &BTreeMap<String, String>) -> String {
    let id = |uri: &str| uri.chars().filter(char::is_ascii_digit).collect::<String>();
    let all =
        maps.iter().map(|(name, uri)| format!("{}={}", name.trim_end_matches("Content"), id(uri)));
    all.collect::<Vec<_>>().join(",")
}

/// Could `quiet` have anything to hide? Asked in the hub itself, for most places have no surfaces and a child costs 40 to 100 ms. In doubt yes.
pub fn surfaces(path: &Path) -> bool {
    let small = std::fs::metadata(path).is_ok_and(|m| m.len() < 100 << 20);
    let Ok(bytes) = std::fs::read(if small { path } else { "".as_ref() }) else { return true };
    if !bytes.starts_with(b"<roblox!") {
        let says = |s: &&str| bytes.windows(s.len()).any(|w| w == s.as_bytes());
        return SURFACES.iter().any(says);
    }
    let named = |chunk: &&[u8]| match number(chunk, 8) {
        Ok(plain) if plain < 50 << 20 => {
            unpack(chunk).and_then(|data| Ok(SURFACES.contains(&head(&data)?.1))).unwrap_or(true)
        }
        _ => true, // a damaged one may ask for gigabytes
    };
    chunks(&bytes).map_or(true, |all| all.iter().filter(|c| is(c, b"INST")).any(named))
}

/// The child's side: `quiet` writes `out` only if there is something to quiet, or if the place is XML. Answers how many.
fn write_quiet(path: &Path, out: &Path, packs: &Path) -> Result<usize, String> {
    let mut bytes = bytes_of(path)?;
    let binary = bytes.starts_with(b"<roblox!");
    if !binary {
        bytes = binary_of(&read(path)?, path)?;
    }
    // Only a help: a broken file of packs is as good as none.
    let old = std::fs::read(packs).ok().and_then(|b| serde_json::from_slice::<Packs>(&b).ok());
    let mut known = old.clone().unwrap_or_default();
    if let Some(all) = Surfaces::find(&bytes, false)? {
        for (class, i) in all.each() {
            let (maps, pack) = (all.has(class, i, is_map), all.has(class, i, is_pack));
            if let (false, Some(pack)) = (maps.is_empty(), pack.into_values().next()) {
                known.insert(key(&maps), pack);
            }
        }
    }
    if !known.is_empty() && old.as_ref() != Some(&known) {
        let new = packs.with_extension(format!("{}", std::process::id()));
        let _ = std::fs::write(&new, json!(known).to_string());
        let _ = std::fs::rename(&new, packs);
    }
    let (quiet, count) = quiet(&bytes, &known)?;
    if count > 0 || !binary {
        write_file(out, &quiet)?;
    }
    Ok(count)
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
            _ if is_default(&i.class, name, value) => {}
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

#[cfg(test)]
mod tests {
    use super::*;
    use rbx_dom_weak::InstanceBuilder;

    /// Red when a place with surfaces is taken for one without: Studio would see the maps and upload packs of them.
    #[test]
    fn a_place_with_surfaces_is_known_without_a_child() {
        let file = std::env::temp_dir().join(format!("kit-test-surfaces-{}", std::process::id()));
        let says = |bytes: &[u8]| {
            std::fs::write(&file, bytes).unwrap();
            surfaces(&file)
        };
        for (class, there) in [("Part", false), ("SurfaceAppearance", true)] {
            let child = InstanceBuilder::new(class);
            let dom = WeakDom::new(InstanceBuilder::new("DataModel").with_child(child));
            let all = dom.root().children();
            let (mut binary, mut xml) = (vec![], vec![]);
            rbx_binary::to_writer(&mut binary, &dom, all).unwrap();
            rbx_xml::to_writer_default(&mut xml, &dom, all).unwrap();
            assert_eq!((says(&binary), says(&xml)), (there, there), "{class}");
            assert!(says(&binary[..binary.len() - 9]), "a damaged one goes to the child");
        }
        std::fs::remove_file(&file).unwrap();
        assert!(surfaces(&file));
    }
}
