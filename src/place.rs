//! Reads Roblox place files: `diff` (what a person would call different) and `tidy` (copies without Studio's own noise, for
//! `pull.rs`). Others call `ask`, never the readers.
//! The idea: a damaged file makes the readers take 17 GB or die (F118), so the work runs in a short child of this same exe
//! that may take 3 GB, and only the child dies. What the readers drop without a word is found in the raw chunks.
//! Measured on the owner's PC, others at work, two places of 346 MB: `tidy` 3.1 s, `left` 2.5 s, 1.8 GB of memory at most.

use crate::surfaces::{self, is_pack};
use crate::{tree, win};
use rbx_dom_weak::types::{Ref, Variant};
use rbx_dom_weak::{Instance, Ustr, WeakDom, ustr};
use serde_json::{Value, json};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher, Hash};
use std::io::Read;
use std::path::Path;

/// Asks a child: `read file` (can it be read?), `diff old new` (a sentence for each item), `left old new` (the same for `pull`:
/// what Studio writes by itself is no line), `tidy base place out out` (what it took for Studio's own without being sure), and
/// `tree file folder letters` of `tree.rs`, `only_studio file` of `cloud.rs`, `quiet file out packs`, `put_back file shown out` of `surfaces.rs`.
pub fn ask(op: &str, paths: &[&Path]) -> Result<Value, String> {
    let exe = std::env::current_exe().map_err(|e| format!("kit cannot find its own exe: {e}"))?;
    let mut command = std::process::Command::new(exe);
    let run = win::output_within(command.args(["_file", op]).args(paths), 3.0);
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

/// `ask`, for the answers that are a list: `diff`, `left` and `tidy`.
pub fn list(op: &str, paths: &[&Path]) -> Result<Vec<String>, String> {
    serde_json::from_value(ask(op, paths)?).map_err(|e| e.to_string())
}

/// The child's side of `ask`.
pub fn answer(op: &str, paths: &[&Path]) -> Result<Value, String> {
    match (op, paths) {
        ("plant", [path, out]) => {
            let data = bytes_of(out)?;
            let scripts = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
            let result = plant(&bytes_of(path)?, scripts, &crate::play::ours())?;
            write_file(out, &result).map(|()| Value::Null)
        }
        ("read", [path]) => read(path).map(|_| Value::Null),
        ("diff" | "left", [old, new]) => compare(old, new, op == "diff").map(|all| json!(all)),
        ("tidy", [base, place, a, b]) => write_tidy(base, place, a, b).map(|unsure| json!(unsure)),
        ("tree", [path, dir, room]) => {
            let room = room.to_str().and_then(|r| r.parse().ok()).ok_or("no number of letters")?;
            tree::tree(path, dir, room).map(|text| json!(text))
        }
        ("only_studio", [path]) => read(path).map(|dom| json!(crate::cloud::only_studio(&dom))),
        ("quiet", [path, out, packs]) => surfaces::write_quiet(path, out, packs).map(|n| json!(n)),
        ("put_back", [path, shown, out]) => {
            let bytes = surfaces::put_back(bytes_of(path)?, &bytes_of(shown)?)?;
            write_file(out, &bytes).map(|()| Value::Null)
        }
        _ => Err(format!("_file does not know `{op}` like that")),
    }
}

pub fn read(path: &Path) -> Result<WeakDom, String> {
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
    let (what, wanted) = if binary { ("is binary", "rbxl") } else { ("holds XML", "rbxlx") };
    if !path.extension().is_some_and(|ending| ending.eq_ignore_ascii_case(wanted)) {
        return bad(&format!("{what}: its name must end in .{wanted}"));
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

// ---- small helpers around the class list

pub fn item(dom: &WeakDom, r: Ref) -> &Instance {
    dom.get_by_ref(r).expect("a listed item is there")
}

fn service<'a>(dom: &'a WeakDom, class: &str) -> Option<&'a Instance> {
    let mut all = dom.root().children().iter().map(|r| item(dom, *r));
    all.find(|i| i.class == class)
}

/// Can only Roblox itself make one?
fn is_fixed(class: &str) -> bool {
    let class = rbx_reflection_database::get_bundled().classes.get(class);
    class.is_some_and(|c| c.tags.iter().any(|t| format!("{t:?}") == "NotCreatable"))
}

/// Does Roblox work it out from something else, so that no file holds it? Like the `Position` of a part, not that of an AlignPosition.
pub fn is_worked_out(class: &str, name: &str) -> bool {
    let db = rbx_reflection_database::get_bundled();
    let classes = db.classes.get(class).into_iter().flat_map(|c| db.superclasses_iter(c));
    let property = classes.filter_map(|c| c.properties.get(name)).next();
    property.is_some_and(|p| format!("{:?}", p.kind).contains("DoesNotSerialize"))
}

pub fn default_of(class: &str, name: &str) -> Option<&'static Variant> {
    let db = rbx_reflection_database::get_bundled();
    // A class newer than our list has at least what every item has.
    db.find_default_property(db.classes.get(class).or(db.classes.get("Folder"))?, name)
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
        _ => raw(value).is_some_and(<[u8]>::is_empty),
    }
}

fn raw(value: &Variant) -> Option<&[u8]> {
    match value {
        Variant::BinaryString(b) => Some(b.as_ref()),
        Variant::SharedString(s) => Some(s.data()),
        _ => None,
    }
}

// ---- what is no edit

/// Each class with the names of the properties that the file stores for it, and with an empty one.
fn stored(dom: &WeakDom) -> HashSet<(Ustr, Ustr)> {
    let mut out = HashSet::new();
    for i in dom.descendants() {
        out.extend(i.properties.keys().copied().chain([ustr("")]).map(|n| (i.class, n)));
    }
    out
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
            let is = |c: &str, property: &str, text: &str| {
                class == c && name == property && short(&class, name, value) == text
            };
            // So Studio opens a file that says nothing about its light (F70). If it speaks of `Lighting`, somebody may
            // have set just that.
            let light = is("Lighting", "Brightness", "1.0")
                || is("Lighting", "Technology", "Compatibility");
            // And these always, so with them there is no difference to see.
            let silent = is("StarterGui", "CopyWithoutCharacter", "false")
                || is("Workspace", "UseNewLuauTypeSolver", "Disabled");
            // A property newer than our class list (F122): Studio stores its default, mostly `false`.
            // If the other place stores it too, somebody may have switched it off.
            let off = *value == Variant::Bool(false) && default_of(&class, name).is_none();
            if lone && !silent && (off || light && other.contains(&(class, ustr("")))) {
                unsure.insert(format!("{class}.{name} {}", short(&class, name, value)));
            }
            let pack = is_pack(name); // Studio makes it of the maps
            // Studio writes every property out. Rojo's class list is older and takes the defaults it
            // does not know for edits: a file of its own for each script.
            !(NOISE.contains(&name.as_str())
                || class == "Workspace" && name == "WorldPivotData"
                || lone && (off || light || silent || pack || is_default(&class, name, value)))
        });
    }
    unsure
}

/// Writes both places for Rojo's way back, one after the other: a large one takes 1.3 GB.
fn write_tidy(base: &Path, place: &Path, a: &Path, b: &Path) -> Result<BTreeSet<String>, String> {
    let mut dom = read(base)?;
    let (names, base_says) = (names(&dom), stored(&dom));
    tidy(&mut dom, &base_says);
    write_file(a, &binary_of(&dom, base)?)?;
    drop(dom);
    let mut dom = read(place)?;
    let unsure = tidy(&mut dom, &base_says);
    keep_case(&mut dom, &names);
    let mut bytes = binary_of(&dom, place)?;
    if dom.descendants().any(|i| i.properties.keys().any(|name| is_pack(name))) {
        bytes = surfaces::put_back(bytes, &bytes_of(a)?)?; // no old pack beside a new map
    }
    write_file(b, &bytes).map(|()| unsure)
}

/// All things of a place with their names, under the path to them in small letters.
fn names(dom: &WeakDom) -> HashMap<String, Vec<(Ref, String)>> {
    let mut names: HashMap<String, Vec<_>> = HashMap::new();
    let mut open = vec![(dom.root_ref(), String::new())];
    while let Some((r, path)) = open.pop() {
        for &child in item(dom, r).children() {
            let name = &item(dom, child).name;
            let path = format!("{path}/{}", name.to_lowercase());
            names.entry(path.clone()).or_default().push((child, name.clone()));
            open.push((child, path));
        }
    }
    names
}

/// `Tools` is renamed `tools`: to Windows both are one file, and Rojo writes the new one and then deletes the old one, so
/// both are gone. So Rojo sees the old name, and the rename is named as what is left.
fn keep_case(dom: &mut WeakDom, base: &HashMap<String, Vec<(Ref, String)>>) {
    for (path, now) in names(dom) {
        if let (Some([(_, old)]), [(r, _)]) = (base.get(&path).map(Vec::as_slice), &now[..]) {
            dom.get_by_ref_mut(*r).expect("a listed item is there").name.clone_from(old);
        }
    }
}

pub fn binary_of(dom: &WeakDom, path: &Path) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    let done = rbx_binary::to_writer(&mut bytes, dom, dom.root().children());
    done.map(|()| bytes).map_err(|e| format!("{} cannot be written again: {e}", path.display()))
}

pub fn write_file(out: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(out, bytes).map_err(|e| format!("{} cannot be written: {e}", out.display()))
}

/// Eight at a time: one alone waits mostly for the disk and for what looks at each new file.
pub fn in_eight<T: Sync>(
    all: &[T],
    work: impl Fn(&T) -> Result<(), String> + Sync,
) -> Result<(), String> {
    let work = &work;
    std::thread::scope(|s| {
        let parts = all.chunks(all.len() / 8 + 1);
        let all: Vec<_> = parts.map(|p| s.spawn(move || p.iter().try_for_each(work))).collect();
        all.into_iter().try_for_each(|t| t.join().expect("nothing in it panics"))
    })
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
        if chunk.starts_with(b"INST") {
            let (class, name) = peek(chunk)?;
            classes.insert(class, ustr(&name));
        } else if chunk.starts_with(b"PROP")
            && let (class, name) = peek(chunk)?
            && let Some(&class) = classes.get(&class)
            && name != "Name"
            && !read_as(&class, &name).iter().any(|name| held.contains(&(class, ustr(name))))
        {
            out.insert(format!("{class}.{name}"), hash(&unpack(chunk)?[4..]));
        }
    }
    Ok(out)
}

pub fn bytes_of(path: &Path) -> Result<Vec<u8>, String> {
    std::fs::read(path).map_err(|e| format!("{} cannot be read: {e}", path.display()))
}

pub const TORN: &str = "this place is damaged: a chunk of it ends too early";

#[test]
fn direct_place_keeps_the_game() {
    use rbx_dom_weak::{InstanceBuilder as New, types::Enum};
    for existing in [false, true] {
        let old = New::new("Script")
            .with_name("Other")
            .with_property("Source", "return 42")
            .with_child(New::new("ModuleScript").with_property("Source", "return false"));
        let mut root = New::new("DataModel")
            .with_child(
                New::new("Workspace").with_child(New::new("Part").with_property("Anchored", true)),
            )
            .with_child(New::new("HttpService").with_property("HttpEnabled", true));
        root = root.with_child(
            New::new(if existing { "TestService" } else { "ServerStorage" }).with_child(old),
        );
        let raw = binary_of(&WeakDom::new(root), Path::new("game.rbxl")).unwrap();
        let read = |b: &[u8]| rbx_binary::from_reader(b).unwrap();
        let before = read(&raw);
        let names = [["KITServer", "server body"], ["KITClient", "client body"]];
        let scripts = names.map(|a| a.map(String::from));
        let after = read(&plant(&raw, scripts, "module body").unwrap());
        let home = service(&after, "TestService").unwrap();
        assert_eq!(
            after.descendants().count(),
            before.descendants().count() + 4 + usize::from(!existing)
        );
        for (i, [name, code]) in names.iter().enumerate() {
            let script =
                home.children().iter().map(|r| item(&after, *r)).find(|s| s.name == *name).unwrap();
            assert_eq!(script.class, "Script");
            assert_eq!(script.properties[&ustr("Source")], Variant::String(code.to_string()));
            assert_eq!(
                script.properties[&ustr("RunContext")],
                Variant::Enum(Enum::from_u32(1 + i as u32))
            );
            assert_eq!(script.children().len(), 1);
            let module = item(&after, script.children()[0]);
            assert_eq!(module.class, "ModuleScript");
            assert_eq!(module.name, "Ours");
            assert_eq!(module.properties[&ustr("Source")], Variant::String("module body".into()));
        }
        for old in before.descendants().filter(|i| i.class != "DataModel") {
            let new =
                after.descendants().find(|i| i.name == old.name && i.class == old.class).unwrap();
            let mut props = old.properties.clone();
            if old.class == "HttpService" {
                assert_eq!(props.insert(ustr("HttpEnabled"), false.into()), Some(true.into()));
            }
            assert_eq!(new.properties, props);
            assert_eq!(item(&before, old.parent()).name, item(&after, new.parent()).name);
        }
    }
}

/// Keep unknown properties byte for byte. Only the parents, the counts and the web switch change (F376).
fn plant(bytes: &[u8], scripts: [[String; 2]; 2], module: &str) -> Result<Vec<u8>, String> {
    let valid = |ok: bool| ok.then_some(()).ok_or(TORN);
    valid(bytes.starts_with(b"<roblox!\x89\xff\r\n\x1a\n\0\0"))?;
    let (mut classes, count) = (number(bytes, 16)?, number(bytes, 20)?);
    let chunks = chunks(bytes)?;
    let (end, rest) = chunks.split_last().ok_or(TORN)?;
    let (parents, body) = rest.split_last().ok_or(TORN)?;
    valid(end.starts_with(b"END\0") && parents.starts_with(b"PRNT"))?;
    let data = unpack(parents)?;
    valid(count > 0 && data.len() == 5 + 8 * count && data[0] == 0 && number(&data, 1)? == count)?;
    // Four rows of bytes, high first. Each number is the change from the one before, with its sign in the low bit.
    let (mut ids, mut up) = (vec![], vec![]);
    for (row, list) in data[5..].chunks_exact(4 * count).zip([&mut ids, &mut up]) {
        let mut last = 0i32;
        for i in 0..count {
            let n = u32::from_be_bytes(std::array::from_fn(|j| row[i + j * count]));
            last = last.checked_add((n >> 1) as i32 ^ -(n as i32 & 1)).ok_or(TORN)?;
            list.push(last);
        }
    }
    let mut used = HashSet::new();
    valid(ids.iter().all(|&id| (0..=i32::MAX - 5).contains(&id) && used.insert(id)))?;
    valid(up.iter().all(|id| *id == -1 || used.contains(id)))?;
    let next = ids.iter().max().ok_or(TORN)? + 1;
    let mut out = bytes[..32].to_vec();
    let (mut test, mut web, mut seen) = (None, None, HashSet::new());
    for chunk in body {
        if chunk.starts_with(b"INST") {
            let data = unpack(chunk)?;
            let (class, name, rest) = head(&data)?;
            valid(class < classes && seen.insert(class))?;
            if name == "TestService" {
                valid(test.is_none() && number(rest, 1)? == 1)?;
                let id = i32::from_be_bytes(*rest[5..].first_chunk().ok_or(TORN)?);
                valid(id % 2 == 0 && used.contains(&(id / 2)))?;
                test = Some(id / 2);
            } else if name == "HttpService" {
                valid(web.replace(class).is_none() && number(rest, 1)? == 1)?;
            }
        } else if chunk.starts_with(b"PROP") {
            let (class, name) = peek(chunk)?;
            valid(seen.contains(&class))?;
            if Some(class) == web && name == "HttpEnabled" {
                continue;
            }
        }
        valid(!chunk.starts_with(b"PRNT"))?;
        out.extend(*chunk);
    }
    valid(seen.len() == classes)?;
    let chunk = |tag: &[u8; 4], data: &[u8]| {
        [tag.as_slice(), &[0; 4], &(data.len() as u32).to_le_bytes(), &[0; 4], data].concat()
    };
    let text = |s: &str| [&(s.len() as u32).to_le_bytes()[..], s.as_bytes()].concat();
    let column = |class: usize, name: &str, value: &[u8]| {
        [&(class as u32).to_le_bytes()[..], &text(name), value].concat()
    };
    let refs = |list: &[i32]| {
        let mut row = vec![0; 4 * list.len()];
        for (i, id) in list.iter().enumerate() {
            let n = id.wrapping_sub(if i == 0 { 0 } else { list[i - 1] });
            for (j, byte) in ((n << 1) ^ (n >> 31)).to_be_bytes().into_iter().enumerate() {
                row[i + j * list.len()] = byte
            }
        }
        row
    };
    let home = test.unwrap_or(next + 4);
    let mut props = Vec::new();
    let mut add = |class, id, parent, name, source: &str, context| {
        let mut data = column(classes, class, &[(parent == -1) as u8, 1, 0, 0, 0]);
        data.extend(refs(&[id]));
        data.extend((parent == -1).then_some(1));
        out.extend(chunk(b"INST", &data));
        let mut prop = |key, data: &[u8]| props.extend(chunk(b"PROP", &column(classes, key, data)));
        prop("Name", &[&[1][..], &text(name)].concat());
        if !source.is_empty() {
            prop("Source", &[&[1][..], &text(source)].concat())
        }
        if context != 0 {
            prop("RunContext", &[18, 0, 0, 0, context])
        }
        ids.push(id);
        up.push(parent);
        classes += 1;
    };
    for (i, [name, source]) in scripts.iter().enumerate() {
        let id = next + 2 * i as i32;
        add("ModuleScript", id + 1, id, "Ours", module, 0);
        add("Script", id, home, name, source, i as u8 + 1);
    }
    if test.is_none() {
        add("TestService", home, -1, "TestService", "", 0)
    }
    out.extend(props);
    if let Some(web) = web {
        out.extend(chunk(b"PROP", &column(web, "HttpEnabled", &[2, 0])))
    }
    let n = (ids.len() as u32).to_le_bytes();
    out[16..20].copy_from_slice(&(classes as u32).to_le_bytes());
    out[20..24].copy_from_slice(&n);
    out.extend(chunk(b"PRNT", &[&[0][..], &n, &refs(&ids), &refs(&up)].concat()));
    out.extend(*end);
    Ok(out)
}

/// The chunks of a binary place as they lie there, each with its 16 bytes before the data: four letters, packed length (0:
/// not packed), length, nothing.
pub fn chunks(bytes: &[u8]) -> Result<Vec<&[u8]>, String> {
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

pub fn unpack(chunk: &[u8]) -> Result<Cow<'_, [u8]>, String> {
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
pub fn head(data: &[u8]) -> Result<(usize, String, &[u8]), String> {
    let (name, rest) = text(data.get(4..).ok_or(TORN)?)?;
    let name = String::from_utf8_lossy(name);
    // No name in 742 places has another sign. Studio opens a file with a broken one, and all of that class is gone.
    if !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(format!("this place is damaged: {name:?} is no name"));
    }
    Ok((number(data, 0)?, name.into(), rest))
}

/// The number of the class and the name, of an INST or a PROP. They stand first, and packing leaves the first bytes nearly as
/// they are: most chunks need not be unpacked for it.
pub fn peek(chunk: &[u8]) -> Result<(usize, String), String> {
    let data = &chunk[16..];
    let start: Cow<[u8]> = match data {
        _ if number(chunk, 4)? == 0 => data.into(),
        [0x28, 0xB5, 0x2F, 0xFD, ..] => {
            let mut start = vec![];
            let _ = zstd::Decoder::new(data).and_then(|d| d.take(100).read_to_end(&mut start));
            start.into()
        }
        // The other packing says first how many bytes follow as they are; from 15 on the next bytes count too.
        [n, rest @ ..] => {
            let last = rest.iter().position(|b| *b < 255).ok_or(TORN)?;
            let (more, rest) = rest.split_at(if *n < 0xF0 { 0 } else { last + 1 });
            let long = usize::from(n >> 4) + more.iter().map(|b| usize::from(*b)).sum::<usize>();
            rest[..long.min(rest.len())].into()
        }
        [] => data.into(),
    };
    let named = |data: &[u8]| head(data).map(|(class, name, _)| (class, name));
    named(&start).or_else(|_| named(&unpack(chunk)?))
}

/// A text with its length before it, and what comes after it.
pub fn text(bytes: &[u8]) -> Result<(&[u8], &[u8]), String> {
    let len = number(bytes, 0)?;
    Ok(bytes[4..].split_at_checked(len).ok_or(TORN)?)
}

pub fn number(bytes: &[u8], at: usize) -> Result<usize, String> {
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
                all.extend(t.iter().map(|t| (format!("tag {t}").into(), &Variant::Bool(true))));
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
        _ => raw(value).map_or_else(|| hash(format!("{value:?}")), hash),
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

    /// The items of one parent that only this place has: 250 new parts are one thing to know, not 250 lines.
    fn lone_ones(&self, word: &str, all: &[Ref], out: &mut Vec<String>) {
        let mut kinds: BTreeMap<&str, Vec<Ref>> = BTreeMap::new();
        for &r in all {
            kinds.entry(&item(self.dom, r).class).or_default().push(r);
        }
        for (class, these) in kinds {
            if these.len() <= 20 {
                these.iter().for_each(|r| self.lone(word, *r, out));
                continue;
            }
            let name = |n: usize| &item(self.dom, these[n]).name;
            let parent = self.path(item(self.dom, these[0]).parent());
            let names = format!("{}, {} ... {}", name(0), name(1), name(these.len() - 1));
            out.push(format!("{parent}: {} {word} {class}: {names}", these.len()));
        }
    }

    /// How to name an item that only this place has.
    fn lone(&self, word: &str, r: Ref, out: &mut Vec<String>) {
        let (i, path) = (item(self.dom, r), self.path(r));
        let fixed = match self.dom.get_by_ref(i.parent()).map_or("", |p| &p.class) {
            "StarterPlayer" | "TextChatService" => is_fixed(&i.class),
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

fn compare(old_file: &Path, new_file: &Path, all: bool) -> Result<Vec<String>, String> {
    let (mut old, mut new) = (read(old_file)?, read(new_file)?); // two threads were slower
    let (mut in_old, mut in_new) = (stored(&old), stored(&new));
    let (x, y) = (unread(old_file, &in_old)?, unread(new_file, &in_new)?);
    if !all {
        // So `tidy` takes all packs out: `pull` leaves an old one behind on purpose.
        for set in [&mut in_old, &mut in_new] {
            set.retain(|(_, name)| !is_pack(name));
        }
    }
    let names = x.keys().chain(y.keys()).filter(|name| x.get(*name) != y.get(*name));
    let cannot = |name| format!("{name}: differs, but kit cannot read it: look at it in Studio");
    let mut out: Vec<String> = names.collect::<BTreeSet<_>>().into_iter().map(cannot).collect();
    let unsure = [tidy(&mut old, &in_new), tidy(&mut new, &in_old)].into_iter().flatten();
    let own = "only one of them says so. Studio writes that by itself, too";
    out.extend(unsure.filter(|_| all).map(|what| format!("{what}: {own}")));
    let (a, b) = (Side::new(&old), Side::new(&new));
    let (mut pairs, mut next) = (vec![(old.root_ref(), new.root_ref())], 0);
    while let Some(&(old, new)) = pairs.get(next) {
        let [gone, new] = pair(&a, &b, old, new, &mut pairs);
        a.lone_ones("gone", &gone, &mut out);
        b.lone_ones("new", &new, &mut out);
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
        if left.is_empty() || right.is_empty() {
            break;
        }
        let mut free: HashMap<u64, VecDeque<Ref>> = HashMap::new();
        for &r in &right {
            free.entry(key(b, r, step)).or_default().push_back(r);
        }
        left.retain(|&l| {
            let twin = free.get_mut(&key(a, l, step)).and_then(VecDeque::pop_front);
            pairs.extend(twin.map(|r| (l, r)));
            twin.is_none()
        });
        let rest: HashSet<Ref> = free.into_values().flatten().collect();
        right.retain(|r| rest.contains(r));
    }
    [left, right]
}

fn changes(a: &Side, b: &Side, old: Ref, new: Ref, same: &HashMap<Ref, Ref>) -> Vec<String> {
    let (i, j) = (item(a.dom, old), item(b.dom, new));
    let mut out = Vec::new();
    if i.name != j.name && i.parent().is_some() {
        let same = i.name.to_lowercase() == j.name.to_lowercase();
        let how = if same { " in upper and lower case only" } else { "" };
        out.push(format!("renamed{how}, was {:?}", i.name));
    }
    let (x, y) = (&a.says[&old], &b.says[&new]);
    if x == y {
        return out; // every key would hit from == to below
    }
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
                (_, to) if to.is_empty() => {} // links to nothing that is there
                (_, at) if matches!(to, Some(Variant::Ref(_))) => {
                    out.push(format!("{name} points to another {at}"));
                }
                (_, to) if to.ends_with("...") || to.ends_with(" bytes") => {
                    out.push(format!("{name} changed, still {to}"));
                }
                _ => {} // NaN
            },
        }
    }
    out
}

/// `0.45`, `Neon`, `Vector3 { x: 1.0, ...`: at most 400 letters, enough for a `CFrame`, for an agent may have to type it in.
pub fn short(class: &str, name: &str, value: &Variant) -> String {
    let text = match (raw(value), value) {
        // An attribute is text or not, the file does not say (F127).
        (Some(b), _) => str::from_utf8(b)
            .map_or_else(|_| format!("{} bytes", b.len()), |text| format!("{text:?}")),
        (_, Variant::Enum(n)) if let Some(text) = enum_name(class, name, n.to_u32()) => text.into(),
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
