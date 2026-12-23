//! A project folder and Studio: `build` makes a place of it, `pull` says which files take back what somebody edited in that
//! place. The jobs of `PAGE.md` call both. Neither writes into the project: `save.rs` does that with the list `pull` returns.
//!
//! The one idea (`lab/pull/README.md`): Rojo can write a place back into files, but changes more than was edited. So the
//! untouched and the edited place go back into a copy each, and what differs between the two copies is the edit. Then we build
//! once more, with these files, and name what still differs from the edited place: that has no home, an agent must see to it.
//! JSON files that are there already are never written: Rojo sorts them anew and makes 0.44999998807907104 of 0.45.
//! Measured on the owner's PC, others at work. `build`, first and again: 877 items 0.8 and 0.14 s; a 25 MB model in XML
//! 2.4 and 0.03 s; 4,200 files with 450 MB 8 to 10 and 0.4 s. `pull` of the first 4 s, of the last 13 s in a calm
//! moment and 29 to 54 s on a busy PC: most of it is Rojo and the disk.

use crate::folder::{Home, Write};
use crate::{place, win};
use serde_json::Value;
use std::collections::{BTreeSet, HashSet};
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime};
use std::{env, fs, io, thread};

pub struct Pulled {
    pub writes: Vec<Write>,
    /// Folders whose items are gone, the inner ones first. Take away what is empty after the writes: Rojo makes items of them.
    pub emptied: Vec<PathBuf>,
    /// Edits that `writes` does not bring home, a sentence each. Is there one, the pull is no success.
    pub left: Vec<String>,
    /// What else the reader must know.
    pub notes: Vec<String>,
}

/// Builds the project into the new file `out` in the job's folder. A Rojo that outlives us writes only there (F183).
/// Nobody may ever write into `out`: it can be one file with the place kept for the next build. Answers notes for the reader.
pub fn build(home: &Home, project: &Path, out: &Path) -> Result<Vec<String>, String> {
    let project = &full(project)?;
    let _ = fs::remove_file(out); // Rojo would write into the kept place through it
    let program = &find_rojo(project)?;
    let used = Used::by(project)?;
    let (key, newest) = used.key(program)?;
    let kept = home.dir.join("built");
    let name = format!("{:x}.{key:x}.rbxl", place::hash(project));
    if fs::hard_link(kept.join(&name), out).is_err() {
        rojo(program, "build", project, "-o", out)?;
        // Two saves within 60 ms may bear one time (F156), and somebody may have saved while Rojo was reading.
        let age = newest.elapsed().unwrap_or_default();
        let settled = age > Duration::from_millis(60);
        if settled && Used::by(project)?.key(program)?.0 == key {
            keep(&kept, &name, out);
        }
    }
    Ok(used.notes)
}

/// When the youngest file of a project changed. One that was taken away shows nothing.
pub fn newest(project: &Path) -> Result<SystemTime, String> {
    Ok(Used::by(&full(project)?)?.key(&project.join("default.project.json"))?.1)
}

/// Keeps the last place of each of the last five projects. If that fails, the next build only takes longer.
fn keep(kept: &Path, name: &str, out: &Path) {
    let _ = fs::create_dir_all(kept);
    let _ = fs::hard_link(out, kept.join(name)); // one move: another call sees the whole place or none
    let mut all = entries(kept).unwrap_or_default();
    all.sort_by_key(|p| std::cmp::Reverse(fs::metadata(p).and_then(|m| m.modified()).ok()));
    let mut projects = HashSet::new();
    for old in all {
        let project = name_of(&old).split('.').next().map(str::to_owned);
        if !projects.insert(project) || projects.len() > 5 {
            let _ = fs::remove_file(old);
        }
    }
}

/// What takes the edits in `place` back into `project`. All copies lie in `dir`, `Write` points into it, and it is emptied
/// first: each pull of a job has one of its own, or a second one takes away what the first is about to write.
pub fn pull(home: &Home, project: &Path, place: &Path, dir: &Path) -> Result<Pulled, String> {
    let (project, dir) = (&full(project)?, full(dir)?);
    let _ = fs::remove_dir_all(&dir); // from a try that died
    let [a, b, after, old] = ["a", "b", "after", "old"].map(|name| dir.join(name));
    fs::create_dir_all(&dir).map_err(failed("make", &dir))?;
    let base = dir.join("base.rbxl");
    let mut notes = build(home, project, &base)?;
    let program = &find_rojo(project)?;
    let Used { root, paths, .. } = &Used::by(project)?;
    let inside = project.strip_prefix(root).expect("the root is above");

    let [tidy_a, tidy_b] = [&a, &b].map(|copy| copy.with_extension("rbxl"));
    let unsure = thread::scope(|s| {
        let copies = [&a, &b].map(|to| s.spawn(move || copy(paths, root, to)));
        let unsure = place::list("tidy", &[&base, place, &tidy_a, &tidy_b]);
        let copied = copies.map(|c| c.join().expect("nothing in it panics"));
        copied.into_iter().collect::<Result<(), _>>().and(unsure)
    })?;
    if !unsure.is_empty() {
        notes.push(format!("taken for Studio's own and for nobody's edit: {}", unsure.join(", ")));
    }
    let way_back = |copy: &Path, tidy| rojo(program, "syncback", &copy.join(inside), "-yi", tidy);
    thread::scope(|s| {
        let untouched = s.spawn(|| way_back(&a, &tidy_a));
        let edited = way_back(&b, &tidy_b);
        untouched.join().expect("nothing in it panics").and(edited)
    })
    .map_err(|e| format!("this place has no way back: {e}"))?;

    let (writes, [json, mut left]) = sort(root, &a, &b, &old, place)?;
    for path in paths {
        let (mine, copy, to) = (root.join(path), a.join(path), after.join(path));
        if mine.is_dir() {
            fs::create_dir_all(&to).map_err(failed("make", &to))?;
        } else if same_time(&copy, &mine) {
            // Rojo only reads here. Never a link to the project's own file: that alone would make it look changed.
            put(&copy, &to, fs::hard_link)?;
        } else {
            put(&mine, &to, fs::copy)?;
        }
    }
    for w in &writes {
        let file = after.join(w.to.strip_prefix(root).expect("it was made of the root"));
        let _ = fs::remove_file(&file); // the link, before something else takes its name
        if let Some(new) = &w.new {
            put(new, &file, fs::hard_link)?;
        }
    }
    let is_gone = |dir: &&PathBuf| a.join(dir).is_dir() && !b.join(dir).exists();
    let gone = paths.iter().rev().filter(is_gone);
    let gone = gone.filter(|dir| fs::remove_dir(after.join(dir)).is_ok());
    let emptied: Vec<_> = gone.map(|dir| root.join(dir)).collect();
    let mut built = base;
    if !(writes.is_empty() && emptied.is_empty()) {
        built = dir.join("after.rbxl");
        rojo(program, "build", &after.join(inside), "-o", &built)?;
    }
    left.extend(place::list("left", &[&built, place])?);
    if left.iter().any(|l| l.contains("in upper and lower case only")) {
        notes.push("Windows takes two such names for one: rename its file yourself".into());
    }
    if !left.is_empty() && !json.is_empty() {
        let what = "pull writes no JSON. A value that is left may stand in";
        notes.push(format!("{what} {}", json.join(", ")));
    }
    if writes.iter().any(|w| w.old.is_some()) {
        notes.push(format!("the files as they were lie in {}", shown(&old)));
    }
    Ok(Pulled { writes, emptied, left, notes })
}

/// Has Rojo left this copy as it was? A copy keeps the time of its file (not on Linux: there each one is read).
fn same_time(copy: &Path, file: &Path) -> bool {
    let of = |path| fs::metadata(path).and_then(|m| Ok((m.len(), m.modified()?))).ok();
    of(copy).is_some_and(|copy| of(file) == Some(copy))
}

/// Each file that differs between the two ways back, `a` untouched and `b` edited, goes one of three ways: it is written, and
/// what it was is kept in `kept`; it is a JSON file with an edit in it, or only sorted anew by Rojo; or it holds newer work, and
/// gets a sentence.
fn sort(
    root: &Path,
    a: &Path,
    b: &Path,
    kept: &Path,
    place: &Path,
) -> Result<(Vec<Write>, [Vec<String>; 2]), String> {
    let (mut writes, mut json, mut left) = (vec![], vec![], vec![]);
    let meta = fs::metadata(place).map_err(failed("read", place))?;
    // Saving again moves the first, copying the second. Some drives know no time of creation.
    let times = [meta.modified(), meta.created()];
    let made = times.into_iter().flatten().min();
    let made = made.ok_or("this drive does not say when the place was made")?;
    for file in list(a)?.union(&list(b)?) {
        let to = root.join(file);
        if same_time(&a.join(file), &to) && same_time(&b.join(file), &to) {
            continue;
        }
        let read = |copy: &Path| fs::read(copy.join(file)).ok();
        let (old, mut new) = (read(root), read(b));
        if read(a) == new || old == new {
            continue;
        }
        let (name, copy) = (shown(file), b.join(file));
        let folder = file.with_extension("");
        let was_folder = root.join(&folder).is_dir() && !b.join(&folder).exists();
        if name.ends_with(".rbxm") && old.is_none() && was_folder {
            return Err(format!(
                "two items in {} share a name in the place, so Rojo would make one model file of \
                 that whole folder. Rename one of them in the place",
                folder.display()
            ));
        }
        // Of a nested project Rojo would delete the project file alone and leave its folders as they are.
        let is_json = name.ends_with(".json") || name.ends_with(".jsonc");
        if is_json && old.is_some() && (new.is_some() || name.contains(".project.json")) {
            json.push(name);
            continue;
        }
        if let (Some(old), Some(new)) = (&old, &mut new) {
            as_on_windows(old, new);
            if old == new {
                continue;
            }
            fs::write(&copy, new).map_err(failed("write", &copy))?;
        }
        // Later than the copies `a` and `b` is later than the place, too: what was read above is what they began with.
        let changed = win::changed(&to).unwrap_or(made);
        if changed > made {
            let [changed, made] =
                [changed, made].map(|t| t.elapsed().unwrap_or_default().as_secs());
            let studio = new.map(|_| format!("lies in {}", shown(&copy)));
            let studio = studio.unwrap_or("has no such file".into());
            // Saved over an older place it keeps that one's birth, and nothing says when it was built.
            left.push(format!(
                "{name}: not written: changed {changed} s ago, the place was made {made} s ago. \
                 Studio's version {studio}. Is that change in the place already? Pull a copy of the place"
            ));
            continue;
        }
        let keep = |old: Vec<u8>| {
            let path = kept.join(file);
            let folder = path.parent().expect("a file is in a folder");
            let done = fs::create_dir_all(folder).and_then(|()| fs::write(&path, old));
            done.map_err(failed("write", &path)).map(|()| path)
        };
        writes.push(Write { to, old: old.map(keep).transpose()?, new: new.map(|_| copy) });
    }
    Ok((writes, [json, left]))
}

/// A path as agents write it, in every shell.
fn shown(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

/// Rojo writes `\n` only (F179). A text that had `\r\n` gets it back.
fn as_on_windows(old: &[u8], new: &mut Vec<u8>) {
    let had_it = old.windows(2).any(|two| two == b"\r\n");
    if had_it && let Ok(text) = str::from_utf8(new) {
        *new = text.replace("\r\n", "\n").replace('\n', "\r\n").into();
    }
}

// ---- what belongs to the project

/// The files and folders Rojo reads for a project.
#[derive(Default)]
struct Used {
    /// The lowest folder that holds them all.
    root: PathBuf,
    /// Relative to `root`.
    paths: BTreeSet<PathBuf>,
    notes: Vec<String>,
    /// The `globIgnorePaths` with the folder each counts from.
    ignore: Vec<(PathBuf, String)>,
}

impl Used {
    fn by(project: &Path) -> Result<Used, String> {
        let mut used = Used { root: project.to_owned(), ..Used::default() };
        used.add(&project.join("default.project.json"))?;
        while let Some(path) = used.paths.iter().find(|p| !p.starts_with(&used.root)) {
            let path = path.display().to_string();
            if !used.root.pop() {
                return Err(format!("{path} lies on another drive than the project"));
            }
        }
        let relative =
            |p: &PathBuf| p.strip_prefix(&used.root).expect("the root is above").to_owned();
        used.paths = used.paths.iter().map(relative).collect();
        Ok(used)
    }

    /// A number for all that a build depends on, and when the youngest file changed.
    fn key(&self, program: &Path) -> Result<(u64, SystemTime), String> {
        let (mut all, mut newest) = (Vec::new(), SystemTime::UNIX_EPOCH);
        for path in self.paths.iter().map(|p| self.root.join(p)).chain([program.to_owned()]) {
            let meta = fs::metadata(&path).map_err(failed("read", &path))?;
            let mut stamp = None;
            if meta.is_file() {
                let changed = win::changed(&path).map_err(failed("read", &path))?;
                newest = newest.max(changed);
                stamp = Some((meta.len(), meta.modified().ok(), changed));
            }
            all.push((path, stamp));
        }
        Ok((place::hash(all), newest))
    }

    /// A file, or a folder with all in it. A project file also brings what it points to.
    fn add(&mut self, path: &Path) -> Result<(), String> {
        if self.ignores(path) || !self.paths.insert(path.to_owned()) {
            return Ok(());
        }
        if path.is_dir() {
            // Rojo makes an item of a `.git` folder too, so the folder counts, but not its files.
            let git = path.iter().any(|part| part == ".git");
            let mut all = entries(path)?.into_iter().filter(|p| !git || p.is_dir());
            return all.try_for_each(|p| self.add(&p));
        }
        let name = name_of(path);
        if name.ends_with(".project.json") || name.ends_with(".project.jsonc") {
            let text = fs::read_to_string(path).map_err(failed("read", path))?;
            let json = serde_json::from_str::<Value>(&plain_json(&text));
            let json = json.map_err(|e| format!("{}: {e}", path.display()))?;
            let before = self.ignore.len();
            for glob in json["globIgnorePaths"].as_array().into_iter().flatten() {
                let base = path.parent().expect("a file is in a folder").to_owned();
                self.ignore.push((base, glob.as_str().unwrap_or_default().to_owned()));
            }
            let done = self.add_node(path, &json["tree"], "");
            self.ignore.truncate(before); // its neighbours keep what it ignores
            return done;
        }
        Ok(())
    }

    /// The last glob that matches wins, `!` keeps (F180).
    fn ignores(&self, path: &Path) -> bool {
        let last = self.ignore.iter().rev().find(|(base, glob)| {
            let path = path.strip_prefix(base).unwrap_or(path).to_string_lossy();
            matches(glob.trim_start_matches('!'), &path.replace('\\', "/"))
        });
        last.is_some_and(|(_, glob)| !glob.starts_with('!'))
    }

    fn add_node(&mut self, file: &Path, node: &Value, at: &str) -> Result<(), String> {
        let name = file.display();
        if !node["$properties"]["Position"].is_null() {
            let lost = "Rojo loses `Position`, so the part stands at 0, 0, 0. Write `CFrame`";
            self.notes.push(format!("{name}, {at}: {lost}"));
        }
        if let Some(path) = node["$path"].as_str().or(node["$path"]["optional"].as_str()) {
            if Path::new(path).is_absolute() {
                return Err(format!("{name}, {at}: write $path relative to the project"));
            }
            let path = full(&file.with_file_name(path))?;
            // `Foo.meta.json` beside `Foo.server.luau` belongs to it.
            let stem = |p: &Path| name_of(p).split('.').next().map(str::to_owned);
            if path.is_file() {
                let near = entries(path.parent().expect("a file is in a folder"))?;
                near.iter()
                    .filter(|p| p.is_file() && stem(p) == stem(&path))
                    .try_for_each(|p| self.add(p))?;
            } else if path.exists() {
                self.add(&path)?;
            } else if node["$path"].is_string() {
                self.notes.push(format!("{name}, {at}: there is no {}", path.display()));
            }
        }
        for (name, child) in
            node.as_object().into_iter().flatten().filter(|(name, _)| !name.starts_with('$'))
        {
            self.add_node(file, child, format!("{at}.{name}").trim_start_matches('.'))?;
        }
        Ok(())
    }
}

/// `*` crosses folders, `**/` may be nothing (F180). Any other sign matches only itself: a glob we do not understand
/// ignores too little, and a file too many in a copy does no harm.
fn matches(glob: &str, path: &str) -> bool {
    if let Some(rest) = glob.strip_prefix("**/") {
        let mut folders = path.match_indices('/').map(|(n, _)| n + 1);
        return matches(rest, path) || folders.any(|n| matches(rest, &path[n..]));
    }
    if let Some(rest) = glob.strip_prefix('*') {
        let mut ends = path.char_indices().map(|(n, c)| n + c.len_utf8());
        return matches(rest, path) || ends.any(|n| matches(rest, &path[n..]));
    }
    match (glob.chars().next(), path.chars().next()) {
        (Some(g), Some(p)) if g == p => matches(&glob[g.len_utf8()..], &path[g.len_utf8()..]),
        (g, p) => g.is_none() && p.is_none(),
    }
}

/// Rojo allows comments and a comma before a closing bracket, `serde_json` does not.
fn plain_json(text: &str) -> String {
    let (mut rest, mut out) = (text.trim_start_matches('\u{feff}'), String::new());
    while let Some(c) = rest.chars().next() {
        let mut escaped = false;
        let mut closes = |c: char| {
            let end = c == '"' && !escaped;
            escaped = c == '\\' && !escaped;
            end
        };
        let len = match c {
            '"' => rest[1..].find(&mut closes).map(|n| n + 2),
            '/' if rest.starts_with("//") => rest.find('\n'),
            '/' if rest.starts_with("/*") => rest.find("*/").map(|n| n + 2),
            _ => Some(c.len_utf8()),
        };
        let (token, next) = rest.split_at(len.unwrap_or(rest.len()));
        if c == '}' || c == ']' {
            out.truncate(out.trim_end().trim_end_matches(',').len());
        }
        out.push_str(if c == '/' { "" } else { token });
        rest = next;
    }
    out
}

// ---- files

fn failed(what: &str, path: &Path) -> impl FnOnce(io::Error) -> String {
    move |e| format!("kit cannot {what} {}: {e}", path.display())
}

fn name_of(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// Absolute and without `..`. Links stay links: where they stand in the project counts.
fn full(path: &Path) -> Result<PathBuf, String> {
    let mut out = PathBuf::new();
    for part in std::path::absolute(path).map_err(failed("find", path))?.components() {
        if part != Component::ParentDir {
            out.push(part);
        } else {
            out.pop();
        }
    }
    Ok(out)
}

fn entries(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let list = fs::read_dir(dir).and_then(|all| all.map(|e| Ok(e?.path())).collect());
    list.map_err(failed("list", dir))
}

/// All files in it, relative to it.
fn list(root: &Path) -> Result<BTreeSet<PathBuf>, String> {
    let (mut all, mut open) = (BTreeSet::new(), vec![root.to_owned()]);
    while let Some(dir) = open.pop() {
        for path in entries(&dir)? {
            if path.is_dir() {
                open.push(path);
            } else {
                all.insert(path.strip_prefix(root).expect("it was found in there").to_owned());
            }
        }
    }
    Ok(all)
}

/// `fs::copy` or `fs::hard_link`.
type How<T> = fn(PathBuf, PathBuf) -> io::Result<T>;

/// Eight at a time: one alone waits mostly for the disk and for what looks at each new file.
fn copy(paths: &BTreeSet<PathBuf>, from: &Path, to: &Path) -> Result<(), String> {
    let (dirs, files): (Vec<_>, Vec<_>) = paths.iter().partition(|p| from.join(p).is_dir());
    for dir in dirs.iter().map(|dir| to.join(dir)) {
        fs::create_dir_all(&dir).map_err(failed("make", &dir))?;
    }
    thread::scope(|s| {
        let part = |all: &[&PathBuf]| {
            all.iter().try_for_each(|p| put(&from.join(p), &to.join(p), fs::copy))
        };
        let all = files.chunks(files.len() / 8 + 1).map(|all| s.spawn(move || part(all)));
        let all: Vec<_> = all.collect();
        all.into_iter().try_for_each(|t| t.join().expect("nothing in it panics"))
    })
}

fn put<T>(from: &Path, to: &Path, how: How<T>) -> Result<(), String> {
    let folder = to.parent().expect("a file is in a folder");
    fs::create_dir_all(folder).map_err(failed("make", folder))?;
    how(from.into(), to.into()).map(drop).map_err(failed("copy", from))
}

// ---- Rojo

/// The program itself: the stub that Rokit puts in front of it is slow.
fn find_rojo(project: &Path) -> Result<PathBuf, String> {
    if let Some(path) = env::var_os("KIT_ROJO") {
        return Ok(path.into());
    }
    let mut pins =
        project.ancestors().filter_map(|d| fs::read_to_string(d.join("rokit.toml")).ok());
    let pinned = pins.find_map(|text| {
        let mut lines = text.lines().filter(|l| !l.trim_start().starts_with('#'));
        let (_, version) = lines.find_map(|l| l.split_once("rojo-rbx/rojo@"))?;
        Some(version.split(['"', '\'']).next()?.to_owned())
    });
    let version = pinned.unwrap_or("7.7.1".to_owned());
    let dir = env::home_dir().unwrap_or_default().join(".rokit/tool-storage/rojo-rbx/rojo");
    let path = dir.join(&version).join(format!("rojo{}", env::consts::EXE_SUFFIX));
    let missing = format!("Rojo {version} is not at {}: run `rokit install`", path.display());
    if path.is_file() { Ok(path) } else { Err(missing) }
}

/// `rojo build project -o file` or `rojo syncback project -yi file`. Its error names files as they lie in the project.
fn rojo(program: &Path, verb: &str, project: &Path, flag: &str, file: &Path) -> Result<(), String> {
    let mut command = std::process::Command::new(program);
    command.arg(verb).arg(project).arg(flag).arg(file).env("NO_COLOR", "1"); // F182
    let run = win::no_window(&mut command).output();
    let run = run.map_err(failed("start", program))?;
    if run.status.success() {
        return Ok(());
    }
    let text =
        String::from_utf8_lossy(&run.stderr).replace(&*project.join("").to_string_lossy(), "");
    let error = text.split_once("[ERROR rojo] ").map_or(&*text, |(_, error)| error);
    let words: Vec<&str> = error.split_whitespace().collect();
    if words.is_empty() {
        return Err(format!("Rojo ended without a word: {}", run.status)); // somebody ended it, or memory ran out
    }
    Err(format!("Rojo: {}", words.join(" ").chars().take(700).collect::<String>()))
}
