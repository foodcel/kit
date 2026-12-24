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
pub const NOTE: &str = "kit_maps_5e1b0c7d9a42";
const ATTRIBUTES: &str = "AttributesSerialize";

/// Maps -> pack, from every place that went through here. `<home>/packs.json`.
type Packs = BTreeMap<String, String>;

struct Surface {
    /// The number of its class.
    class: usize,
    /// Its maps, packs and attributes by name, as they lie in the file. What is empty is not in here.
    says: BTreeMap<String, Vec<u8>>,
}

/// The surfaces of a place; everything else stays as it lies there.
struct Surfaces<'a> {
    bytes: &'a [u8],
    chunks: Vec<&'a [u8]>,
    all: Vec<Surface>,
    trusted: Option<usize>,
    /// Class and name of each property that `says` holds, with its chunk and its kind of value. A new one has no chunk yet.
    columns: BTreeMap<(usize, String), (Option<usize>, u8)>,
}

/// Both names of a map or a pack are one.
fn plain(name: &str) -> &str {
    name.trim_end_matches("Content")
}

fn is_map(name: &str) -> bool {
    MAPS.contains(&plain(name))
}

pub fn is_pack(name: &str) -> bool {
    plain(name) == PACK
}

impl Surface {
    fn list(&self, which: fn(&str) -> bool) -> BTreeMap<String, String> {
        let all = self.says.iter().filter(|(name, _)| which(name));
        all.map(|(name, v)| (name.clone(), String::from_utf8_lossy(v).into())).collect()
    }

    /// Its maps as one text: what its pack is made of.
    fn maps(&self) -> String {
        let maps = self.list(is_map).into_iter();
        let all = maps.map(|(name, uri)| format!("{}={}", plain(&name), id(&uri)));
        all.collect::<Vec<_>>().join(",")
    }
}

impl<'a> Surfaces<'a> {
    /// `back`: this is what Studio saved, so surfaces may hold a note, and all is looked at, for nothing else may. If not, a
    /// place without surfaces is done with its class list, nothing else is unpacked.
    fn find(bytes: &'a [u8], back: bool) -> Result<Surfaces<'a>, String> {
        let chunks = chunks(bytes)?;
        let mut found =
            Surfaces { bytes, chunks, all: vec![], trusted: None, columns: BTreeMap::new() };
        let mut places = HashMap::new(); // class -> where its surfaces stand in `all`
        // All classes come before the first property.
        for (at, chunk) in found.chunks.iter().enumerate() {
            let is_class = chunk.starts_with(b"INST");
            if !is_class && !chunk.starts_with(b"PROP") {
                continue;
            }
            let (class, name) = peek(chunk)?;
            if is_class {
                if SURFACES.contains(&name.as_str()) {
                    let (from, count) = (found.all.len(), number(head(&unpack(chunk)?)?.2, 1)?);
                    let new = || Surface { class, says: BTreeMap::new() };
                    found.all.resize_with(from + count, new);
                    places.insert(class, from..from + count);
                    found.trusted = found.trusted.or((name == TRUSTED).then_some(class));
                }
                continue;
            }
            let ours = places.get(&class);
            let shows = ours.is_some() && (is_map(&name) || is_pack(&name));
            if !shows && (name != ATTRIBUTES || found.all.is_empty() && !back) {
                continue;
            }
            let data = unpack(chunk)?;
            let (_, _, rest) = head(&data)?;
            if name == ATTRIBUTES && noted(rest) && !(back && ours.is_some()) {
                return Err(format!(
                    "the attribute `{NOTE}` is kit's own, for its copies with surfaces: take the place itself and no copy, \
                    or take that attribute away"
                ));
            }
            if let Some(ours) = ours {
                let (&kind, rest) = rest.split_first().ok_or(TORN)?;
                let values = values(kind, rest, ours.len());
                let values = values.map_err(|e| format!("{name} of a surface: {e}"))?;
                for (surface, value) in found.all[ours.clone()].iter_mut().zip(values) {
                    surface.says.remove(&name); // the last word counts, an empty one too
                    if !value.is_empty() {
                        surface.says.insert(name.clone(), value);
                    }
                }
                found.columns.insert((class, name), (Some(at), kind));
            }
        }
        Ok(found)
    }

    /// The same place with what the surfaces say now. A new property stands before the list of parents, as all do.
    fn write(mut self) -> Vec<u8> {
        for (class, name) in self.all.iter().flat_map(|s| s.says.keys().map(|n| (s.class, n))) {
            let kind = if name.ends_with("Content") { CONTENT } else { TEXT };
            self.columns.entry((class, name.clone())).or_insert((None, kind));
        }
        let (mut old, mut new) = (HashMap::new(), vec![]);
        for ((class, name), (at, kind)) in &self.columns {
            let mut data = (*class as u32).to_le_bytes().to_vec();
            put_text(&mut data, name.as_bytes());
            data.push(*kind);
            let ours = self.all.iter().filter(|s| s.class == *class);
            let values = ours.map(|s| s.says.get(name).map_or(&[][..], |v| v));
            put_values(&mut data, *kind, &values.collect::<Vec<_>>());
            let len = (data.len() as u32).to_le_bytes();
            let chunk = [b"PROP\0\0\0\0", &len[..], &[0; 4], &data].concat();
            match at {
                Some(at) => _ = old.insert(*at, chunk),
                None => new.extend(chunk),
            }
        }
        let mut out = self.bytes[..32].to_vec();
        for (at, chunk) in self.chunks.iter().enumerate() {
            if chunk.starts_with(b"PRNT") {
                out.extend(&new);
            }
            out.extend(old.get(&at).map_or(*chunk, |c| c));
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

fn put_values(out: &mut Vec<u8>, kind: u8, all: &[&[u8]]) {
    if kind == TEXT {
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
    let done = all.to_writer(&mut bytes).map(|()| bytes);
    done.map_err(|e| format!("the attributes of a surface: {e}"))
}

/// The place Studio may see. A surface that names the pack of its maps stays as it is, and one whose pack is known from
/// another gets it. Of all others the maps and packs are empty and stand in a note among the attributes. And how many surfaces
/// are other than before, how many of them show no image now, and how many have maps at all.
fn quiet(bytes: &[u8], packs: &mut Packs, trust: bool) -> Result<(Vec<u8>, [usize; 3]), String> {
    let mut place = Surfaces::find(bytes, false)?;
    let old_name = |class| place.columns.contains_key(&(class, PACK.to_owned()));
    let trusted = place.trusted.filter(|class| trust && !old_name(*class));
    // A pack belongs to the maps it was first seen with: who sets another map may leave the old pack beside it.
    let mut maps_of: HashMap<_, _> = packs.iter().map(|(k, p)| (p.clone(), k.clone())).collect();
    for surface in place.all.iter().filter(|s| Some(s.class) == trusted) {
        let maps = surface.maps();
        if let (false, Some(pack)) = (maps.is_empty(), surface.list(is_pack).remove(PACK_NOW))
            && *maps_of.entry(pack.clone()).or_insert(maps.clone()) == maps
        {
            packs.entry(maps).or_insert(pack);
        }
    }
    let [mut changed, mut bare, mut all] = [0; 3];
    for surface in &mut place.all {
        let maps = surface.maps();
        if maps.is_empty() {
            continue; // nothing to make a pack of
        }
        all += 1;
        let old = surface.list(|name| name != ATTRIBUTES);
        let trusted = Some(surface.class) == trusted;
        match (old.get(PACK_NOW), packs.get(&maps)) {
            (Some(pack), _) if trusted && maps_of[pack] == maps => continue,
            (None, Some(known)) if trusted => {
                surface.says.insert(PACK_NOW.into(), known.clone().into());
            }
            _ => {
                let own = surface.says.remove(ATTRIBUTES).unwrap_or_default();
                let own = attributes(&own)?.with(NOTE, json!(old).to_string());
                surface.says = [(ATTRIBUTES.into(), put_attributes(own)?)].into();
                bare += 1;
            }
        }
        changed += 1;
    }
    Ok((place.write(), [changed, bare, all]))
}

/// The number of an asset, however the address is written; of a file of Studio's own the whole address.
fn id(uri: &str) -> &str {
    let last = uri.rsplit(['/', '=']).next().unwrap_or(uri);
    let number = !last.is_empty() && last.bytes().all(|b| b.is_ascii_digit());
    if number && !uri.contains('&') { last } else { uri }
}

/// What Studio saved of a place, with its maps in it again; `shown` is the file it had opened. An error means: do not save.
/// Who edits a map leaves the old pack beside it, and the game may show the old picture: so a pack stays only beside maps it
/// stood beside in `shown`. Studio makes a new one when somebody opens the place there.
pub fn put_back(bytes: Vec<u8>, shown: &[u8]) -> Result<Vec<u8>, String> {
    if !bytes.starts_with(b"<roblox!") {
        return Ok(bytes); // XML with surfaces is never saved: `hub.rs` says no before
    }
    let (mut place, shown) = (restored(&bytes)?, restored(shown)?);
    let pair = |maps: &str, pack: &str| (maps.to_owned(), id(pack).to_owned());
    let mut before = HashSet::new();
    for surface in &shown.all {
        let maps = surface.maps();
        before.extend(surface.list(is_pack).values().map(|pack| pair(&maps, pack)));
    }
    for surface in &mut place.all {
        let maps = surface.maps();
        for (name, pack) in surface.list(is_pack) {
            if !before.contains(&pair(&maps, &pack)) {
                surface.says.remove(&name);
            }
        }
    }
    Ok(place.write())
}

/// The surfaces with what their notes say. A map that was set anew meanwhile stays.
fn restored(bytes: &[u8]) -> Result<Surfaces<'_>, String> {
    let mut place = Surfaces::find(bytes, true)?;
    for surface in &mut place.all {
        let Some(own) = surface.says.get(ATTRIBUTES).filter(|v| noted(v)) else { continue };
        let mut own = attributes(own)?;
        let old = match own.remove(NOTE) {
            Some(Variant::BinaryString(text)) => serde_json::from_slice(text.as_ref()).ok(),
            _ => None,
        };
        let old: BTreeMap<String, String> = old.ok_or(format!(
            "the attribute `{NOTE}` of a surface was changed, so kit cannot put its maps back"
        ))?;
        surface.says.insert(ATTRIBUTES.into(), put_attributes(own)?);
        let new = surface.list(is_map);
        for (name, map) in old {
            if new.keys().any(|n| plain(n) == plain(&name)) {
                continue;
            }
            // Studio may have saved it under the newer name.
            let newer = format!("{}Content", plain(&name));
            let there = |name: &str| place.columns.contains_key(&(surface.class, name.to_owned()));
            let name = if !there(&name) && there(&newer) { newer } else { name };
            surface.says.insert(name, map.into());
        }
    }
    Ok(place)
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

/// The child's side: writes `out` only if there is something to hide, or if the place is XML. Answers the numbers of `quiet`.
pub fn write_quiet(path: &Path, out: &Path, packs: &Path) -> Result<[usize; 3], String> {
    let mut bytes = bytes_of(path)?;
    let binary = bytes.starts_with(b"<roblox!");
    if !binary {
        bytes = binary_of(&read(path)?, path)?;
    }
    // Only a help: a broken file of packs is as good as none.
    let old = std::fs::read(packs).ok().and_then(|b| serde_json::from_slice::<Packs>(&b).ok());
    let mut known = old.clone().unwrap_or_default();
    // XML is never saved with surfaces (`hub.rs`), so none of its maps may be shown and edited.
    let (quiet, counts) = quiet(&bytes, &mut known, binary)?;
    if !known.is_empty() && old.as_ref() != Some(&known) {
        let new = packs.with_extension(format!("{}", std::process::id()));
        let _ = std::fs::write(&new, json!(known).to_string());
        let _ = std::fs::rename(&new, packs);
    }
    if counts[0] == 0 && binary { Ok(counts) } else { write_file(out, &quiet).map(|()| counts) }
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
            let binary = binary_of(&dom, &file).unwrap();
            let mut xml = vec![];
            rbx_xml::to_writer_default(&mut xml, &dom, dom.root().children()).unwrap();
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
