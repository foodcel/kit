//! Studio must not see the maps of surfaces: of each one with maps and without a pack it makes an asset on the owner's account,
//! at every open (F271). `hub.rs` gives Studio what `quiet` made of a place, and what Studio saved goes through `put_back`.
//!
//! The one idea: the maps travel with their surface as one of its attributes, so whatever an edit does with it, clone, move or
//! delete, they are where it is. Only the chunks with maps and attributes of surfaces are made anew, all others stay as they lie.
//! Measured on a place of 19 MB with 151 surfaces: `quiet` 31 ms, `put_back` 28 ms, both up to 0.3 s on a busy PC.

use crate::place::*;
use rbx_dom_weak::types::{Attributes, Variant};
use serde_json::json;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

const SURFACES: [&str; 3] = ["SurfaceAppearance", "MaterialVariant", "TerrainDetail"];
/// Newer files put `Content` at the end of these names. The pack is made of the others.
const MAPS: [&str; 5] = ["ColorMap", "EmissiveMask", "MetalnessMap", "NormalMap", "RoughnessMap"];
const PACK: &str = "TexturePack";
/// Only for this class it is seen that Studio makes nothing where the pack is named, and only by the newer name.
const TRUSTED: &str = "SurfaceAppearance";
const PACK_NOW: &str = "TexturePackContent";
/// The attribute. Nobody else calls one like that: a place that holds it is a copy kit made for Studio.
const NOTE: &str = "kit_maps_5e1b0c7d9a42";
const ATTRIBUTES: &str = "AttributesSerialize";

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
    trusted: Option<usize>,
    columns: BTreeMap<(usize, String), Column>,
}

fn is_map(name: &str) -> bool {
    MAPS.contains(&name.trim_end_matches("Content"))
}

pub fn is_pack(name: &str) -> bool {
    name.trim_end_matches("Content") == PACK
}

impl<'a> Surfaces<'a> {
    /// `None`: there is none. The class list alone says so, nothing else is unpacked. `back`: this is what Studio saved, so
    /// surfaces may hold a note, and all is looked at, for nothing else may.
    fn find(bytes: &'a [u8], back: bool) -> Result<Option<Surfaces<'a>>, String> {
        let chunks = chunks(bytes)?;
        let (count, columns) = (BTreeMap::new(), BTreeMap::new());
        let mut found = Surfaces { bytes, chunks, count, trusted: None, columns };
        for chunk in
            found.chunks.iter().filter(|c| c.starts_with(b"INST") || c.starts_with(b"PROP"))
        {
            let (class, name) = peek(chunk)?;
            if chunk.starts_with(b"INST") && SURFACES.contains(&name.as_str()) {
                found.count.insert(class, number(head(&unpack(chunk)?)?.2, 1)?);
                found.trusted = found.trusted.or((name == TRUSTED).then_some(class));
            }
        }
        if found.count.is_empty() && !back {
            return Ok(None);
        }
        for (at, chunk) in found.chunks.iter().enumerate().filter(|(_, c)| c.starts_with(b"PROP")) {
            let (class, name) = peek(chunk)?;
            let count = found.count.get(&class);
            if name != ATTRIBUTES && (count.is_none() || !is_map(&name) && !is_pack(&name)) {
                continue;
            }
            let data = unpack(chunk)?;
            let (_, _, rest) = head(&data)?;
            if name == ATTRIBUTES && noted(rest) && !(back && count.is_some()) {
                return Err(format!(
                    "the attribute `{NOTE}` is kit's own, for its copies with surfaces: take the place itself and no copy, \
                    or take that attribute away"
                ));
            }
            if let Some(&count) = count {
                let (&kind, rest) = rest.split_first().ok_or(TORN)?;
                let values =
                    values(kind, rest, count).map_err(|e| format!("{name} of a surface: {e}"))?;
                found.columns.insert((class, name), Column { at: Some(at), kind, values });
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
            if chunk.starts_with(b"PRNT") {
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

fn noted(attributes: &[u8]) -> bool {
    attributes.windows(NOTE.len()).any(|w| w == NOTE.as_bytes())
}

fn attributes(bytes: &[u8]) -> Result<Attributes, String> {
    Attributes::from_reader(bytes).map_err(|e| format!("the attributes of a surface: {e}"))
}

fn put_attributes(all: Attributes) -> Result<Vec<u8>, String> {
    let mut bytes = vec![];
    all.to_writer(&mut bytes).map_err(|e| format!("the attributes of a surface: {e}"))?;
    Ok(bytes)
}

/// The place Studio may see. A surface that names the pack of its maps stays as it is, and one whose pack is known from
/// another gets it. Of all others the maps and packs are empty and stand in a note among the attributes. And how many surfaces
/// are other than before. `None`: none is.
fn quiet(bytes: &[u8], packs: &mut Packs, trust: bool) -> Result<Option<(Vec<u8>, usize)>, String> {
    let Some(mut all) = Surfaces::find(bytes, false)? else { return Ok(None) };
    // A pack belongs to the maps it was first seen with: who sets another map may leave the old pack beside it.
    let mut maps_of: HashMap<_, _> = packs.iter().map(|(k, p)| (p.clone(), k.clone())).collect();
    let trusted =
        all.trusted.filter(|c| trust && !all.columns.contains_key(&(*c, PACK.to_owned())));
    for (class, i) in all.each().into_iter().filter(|(class, _)| Some(*class) == trusted) {
        let (maps, mut pack) = (all.has(class, i, is_map), all.has(class, i, is_pack));
        if let (false, Some(pack)) = (maps.is_empty(), pack.remove(PACK_NOW)) {
            let maps = key(&maps);
            if *maps_of.entry(pack.clone()).or_insert(maps.clone()) == maps {
                packs.entry(maps).or_insert(pack);
            }
        }
    }
    let mut changed = 0;
    for (class, i) in all.each() {
        let (maps, pack) = (all.has(class, i, is_map), all.has(class, i, is_pack));
        let of = key(&maps);
        if maps.is_empty() {
            continue; // nothing to make a pack of
        }
        if Some(class) == trusted {
            let named = pack.get(PACK_NOW);
            if named.is_some_and(|pack| maps_of[pack] == of) {
                continue;
            }
            if let (None, Some(known)) = (named, packs.get(&of)) {
                *all.value(class, i, PACK_NOW) = known.clone().into();
                changed += 1;
                continue;
            }
        }
        let old: BTreeMap<_, _> = maps.into_iter().chain(pack).collect();
        old.keys().for_each(|name| all.value(class, i, name).clear());
        let value = all.value(class, i, ATTRIBUTES);
        *value = put_attributes(attributes(value)?.with(NOTE, json!(old).to_string()))?;
        changed += 1;
    }
    Ok((changed > 0).then(|| (all.write(), changed)))
}

/// The number of an asset, however the address is written; of a file of Studio's own the whole address.
fn id(uri: &str) -> &str {
    let last = uri.rsplit(['/', '=']).next().unwrap_or(uri);
    let number = !last.is_empty() && last.bytes().all(|b| b.is_ascii_digit());
    if number && !uri.contains('&') { last } else { uri }
}

/// The maps of a surface: what its pack is made of.
fn key(maps: &BTreeMap<String, String>) -> String {
    let all =
        maps.iter().map(|(name, uri)| format!("{}={}", name.trim_end_matches("Content"), id(uri)));
    all.collect::<Vec<_>>().join(",")
}

/// Each pack with the maps it stands beside.
fn pairs(all: &Surfaces) -> HashSet<(String, String)> {
    let of = |(class, i)| {
        let maps = key(&all.has(class, i, is_map));
        all.has(class, i, is_pack)
            .into_values()
            .map(move |pack| (maps.clone(), id(&pack).to_owned()))
    };
    all.each().into_iter().flat_map(of).collect()
}

/// What Studio saved of a place, with its maps in it again; `shown` is the file it had opened. An error means: do not save.
/// Who edits a map leaves the old pack beside it, and the game may show the old picture: so a pack stays only beside maps it
/// stood beside in `shown`. Studio makes a new one when somebody opens the place there.
pub fn put_back(bytes: &[u8], shown: &[u8]) -> Result<Vec<u8>, String> {
    let (mut all, before) = (restored(bytes)?, pairs(&restored(shown)?));
    for (class, i) in all.each() {
        let maps = key(&all.has(class, i, is_map));
        for (name, pack) in all.has(class, i, is_pack) {
            if !before.contains(&(maps.clone(), id(&pack).to_owned())) {
                all.value(class, i, &name).clear();
            }
        }
    }
    Ok(all.write())
}

/// The surfaces with what their notes say. A map that was set anew meanwhile stays.
fn restored(bytes: &[u8]) -> Result<Surfaces<'_>, String> {
    let mut all = Surfaces::find(bytes, true)?.expect("it looked anyway");
    for (class, i) in all.each() {
        let value = all.columns.get(&(class, ATTRIBUTES.to_owned())).map(|c| &c.values[i]);
        let Some(value) = value.filter(|v| noted(v)) else { continue };
        let mut rest = attributes(value)?;
        let old = match rest.remove(NOTE) {
            Some(Variant::BinaryString(text)) => serde_json::from_slice(text.as_ref()).ok(),
            _ => None,
        };
        let old: BTreeMap<String, String> = old.ok_or(format!(
            "the attribute `{NOTE}` of a surface was changed, so kit cannot put its maps back"
        ))?;
        *all.value(class, i, ATTRIBUTES) = put_attributes(rest)?;
        let new = all.has(class, i, is_map);
        let set = |name: &str| new.keys().any(|n| n.trim_end_matches("Content") == name);
        for (name, map) in old {
            let short = name.trim_end_matches("Content");
            if set(short) {
                continue;
            }
            // Studio may have saved it under the newer name.
            let other = format!("{short}Content");
            let there = |name: &String| all.columns.contains_key(&(class, name.clone()));
            let name = if !there(&name) && there(&other) { other } else { name };
            *all.value(class, i, &name) = map.into();
        }
    }
    Ok(all)
}

/// Could `quiet` have anything to hide, or a damaged name to refuse? Asked in the hub itself, for most places have no surfaces and a child costs 40 to 100 ms. In doubt yes.
pub fn any(path: &Path) -> bool {
    let small = std::fs::metadata(path).is_ok_and(|m| m.len() < 100 << 20);
    let Ok(bytes) = std::fs::read(if small { path } else { "".as_ref() }) else { return true };
    if !bytes.starts_with(b"<roblox!") {
        let says = |s: &&str| bytes.windows(s.len()).any(|w| w == s.as_bytes());
        return SURFACES.iter().any(says);
    }
    let named = |chunk: &&[u8]| match number(chunk, 8) {
        Ok(plain) if plain < 50 << 20 => {
            peek(chunk).map_or(true, |(_, name)| SURFACES.contains(&name.as_str()))
        }
        _ => true, // a damaged one may ask for gigabytes
    };
    chunks(&bytes).map_or(true, |all| {
        all.iter().filter(|c| c.starts_with(b"INST") || c.starts_with(b"PROP")).any(named)
    })
}

/// The child's side: writes `out` only if there is something to hide, or if the place is XML. Answers how many.
pub fn write_quiet(path: &Path, out: &Path, packs: &Path) -> Result<usize, String> {
    let mut bytes = bytes_of(path)?;
    let binary = bytes.starts_with(b"<roblox!");
    if !binary {
        bytes = binary_of(&read(path)?, path)?;
    }
    // Only a help: a broken file of packs is as good as none.
    let old = std::fs::read(packs).ok().and_then(|b| serde_json::from_slice::<Packs>(&b).ok());
    let mut known = old.clone().unwrap_or_default();
    // XML is never saved with surfaces (`hub.rs`), so none of its maps may be shown and edited.
    let quiet = quiet(&bytes, &mut known, binary)?;
    if !known.is_empty() && old.as_ref() != Some(&known) {
        let new = packs.with_extension(format!("{}", std::process::id()));
        let _ = std::fs::write(&new, json!(known).to_string());
        let _ = std::fs::rename(&new, packs);
    }
    let (quiet, count) = match quiet {
        None if binary => return Ok(0),
        None => (bytes, 0),
        Some(done) => done,
    };
    write_file(out, &quiet).map(|()| count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rbx_dom_weak::{InstanceBuilder, WeakDom};

    /// Red when a place with surfaces is taken for one without: Studio would see the maps and upload packs of them.
    #[test]
    fn a_place_with_surfaces_is_known_without_a_child() {
        let file = std::env::temp_dir().join(format!("kit-test-surfaces-{}", std::process::id()));
        let says = |bytes: &[u8]| {
            std::fs::write(&file, bytes).unwrap();
            any(&file)
        };
        for (class, there) in [("Part", false), ("SurfaceAppearance", true)] {
            let child = InstanceBuilder::new(class).with_property("Anchored", true);
            let dom = WeakDom::new(InstanceBuilder::new("DataModel").with_child(child));
            let all = dom.root().children();
            let (mut binary, mut xml) = (vec![], vec![]);
            rbx_binary::to_writer(&mut binary, &dom, all).unwrap();
            rbx_xml::to_writer_default(&mut xml, &dom, all).unwrap();
            assert_eq!((says(&binary), says(&xml)), (there, there), "{class}");
            assert!(says(&binary[..binary.len() - 9]), "a damaged one goes to the child");
            // Studio opens such a file without a word, and those things are gone.
            for name in [class, "Anchored"].map(str::as_bytes) {
                let mut bad = binary.clone();
                let Some(at) = bad.windows(name.len()).position(|w| w == name) else { continue };
                bad[at + 1] = b';';
                assert!(says(&bad));
                assert!(quiet(&bad, &mut Packs::new(), true).unwrap_err().contains("damaged"));
            }
        }
        std::fs::remove_file(&file).unwrap();
        assert!(any(&file));
    }
}
