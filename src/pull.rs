//! A project folder and Studio: `build` makes a place of it, `pull` takes what somebody edited in that
//! place back into the project's files. The jobs of `PAGE.md` call both.
//! The idea (`lab/pull/README.md`): Rojo can write a place back into files, but changes more than was
//! edited. So the untouched and the edited place go back into a copy each, and only what differs
//! between the two copies is the edit. Then we build again and name what still differs: it has no home.
//! One more thing the lab did not see: Rojo skips what did not change, so in a file that holds many
//! values (JSON) its other changes are in the edited copy alone. There the untouched place goes over
//! the edited copy, and Rojo writes the very same files once more, with the old values.
//! Measured (4 cores, Linux, 200 files, 2 of them edited): `build` 0.03 s, `pull` 0.22 s.

use crate::place;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};
use std::{env, fs, io, thread, time::Duration};

pub struct Pulled {
    /// `changed src/A.luau`, `new ...`, `gone ...`.
    pub files: Vec<String>,
    /// Edits with no home in the project. Is there one, the pull is no success.
    pub left: Vec<String>,
    /// What else the reader must know.
    pub notes: Vec<String>,
}

/// Builds the project folder into the place `out`, which must lie in the job's folder: a Rojo that
/// outlives us still writes there (F183). Answers what the reader must know about it.
pub fn build(project: &Path, out: &Path) -> Result<Vec<String>, String> {
    let used = Used::by(project)?;
    rojo(project, &["build".as_ref(), project, "-o".as_ref(), out])?;
    Ok(used.notes)
}

/// Takes the edits in `place` back into `project`. `job` is a folder of this job alone, for the copies
/// and for the old text of every file that is replaced or deleted (`job/old`).
pub fn pull(project: &Path, place: &Path, job: &Path, dry: bool) -> Result<Pulled, String> {
    let project = &full(project)?;
    let _until_the_end = lock(project)?;
    let used = Used::by(project)?;
    let inside = project
        .strip_prefix(&used.root)
        .expect("the root is above the project");
    let [clean, a, b, old] = ["clean", "a", "b", "old"].map(|name| job.join(name));
    copy(&used.paths, &used.root, &clean)?;
    copy(&used.paths, &clean, &a)?;
    copy(&used.paths, &clean, &b)?;
    let run = |copy: &Path, args: &[&Path]| {
        let real = |e: String| e.replace(&*copy.to_string_lossy(), &used.root.to_string_lossy());
        rojo(project, args).map_err(real)
    };
    let build = |name: &str| {
        let out = job.join(name);
        run(
            &clean,
            &["build".as_ref(), &clean.join(inside), "-o".as_ref(), &out],
        )?;
        Ok::<_, String>(out)
    };
    let base = build("base.rbxl")?;
    let way_back = |place: &Path, tidy: &str, copy: &Path| {
        let tidy = job.join(tidy);
        let unsure = place::list("tidy", &[place, &base, &tidy])?;
        let args = [
            "syncback".as_ref(),
            "-y".as_ref(),
            "-i".as_ref(),
            &*tidy,
            &copy.join(inside),
        ];
        run(copy, &args).map_err(|e| format!("no file was touched, this has no way back: {e}"))?;
        Ok::<_, String>((tidy, unsure))
    };
    let (edited, unsure) = thread::scope(|s| {
        let untouched = s.spawn(|| way_back(&base, "base-tidy.rbxl", &a));
        let edited = way_back(place, "edited.rbxl", &b);
        untouched.join().expect("nothing in it panics").and(edited)
    })?;
    for dir in &used.paths {
        let [model, was] = [&b, &clean].map(|c| c.join(dir.with_added_extension("rbxm")).exists());
        if model && !was && clean.join(dir).is_dir() && !b.join(dir).exists() {
            let dir = dir.display();
            return Err(format!(
                "no file was touched: two items in {dir} share a name in the place, and Rojo would \
                 melt that whole folder into one model file. Rename one of them in the place"
            ));
        }
    }
    let mut before = a.clone();
    let mut files = list(&b)?;
    let differs = |f: &PathBuf| is_json(f) && fs::read(a.join(f)).ok() != fs::read(b.join(f)).ok();
    if files.iter().any(differs) {
        before = job.join("before");
        copy(&files, &b, &before)?;
        way_back(&base, "base-again.rbxl", &before)?;
    }
    files.extend(list(&a)?);
    let changes = edits(files, &clean, &a, &b, &before)?;
    let mut names: Vec<_> = changes.iter().map(|c| c.name(&used.root, place)).collect();
    // A folder without its items goes too, the inner ones first. One that still holds a file stays.
    let into = |root: &Path| {
        install(&changes, root, &root.join(inside), &old)?;
        let gone = |dir: &&PathBuf| a.join(dir).is_dir() && !b.join(dir).exists();
        used.paths
            .iter()
            .rev()
            .filter(gone)
            .for_each(|dir| _ = fs::remove_dir(root.join(dir)));
        Ok::<_, String>(())
    };
    into(&clean)?;
    let after = build("after.rbxl")?;
    let left = place::list("diff", &[&after, &edited])?;
    // Rojo makes up new ids for links each time. If nothing else is new, nobody edited anything.
    if !names.is_empty() && place::list("diff", &[&base, &after])?.is_empty() {
        names.clear();
    } else if !dry {
        into(&used.root)?;
    }
    let mut notes = used.notes;
    if !unsure.is_empty() {
        let unsure = unsure.join(", ");
        notes.push(format!(
            "newer than kit, `false` in the place, taken for nobody's edit: {unsure}"
        ));
    }
    Ok(Pulled {
        files: names,
        left,
        notes,
    })
}

/// Two pulls into one project at once would each undo half of the other. A dead one lets go.
fn lock(project: &Path) -> Result<fs::File, String> {
    let real = fs::canonicalize(project).map_err(failed("open", project))?;
    let path = env::temp_dir().join(format!("kit-pull-{:x}.lock", place::hash(real)));
    let file = fs::File::create(&path).map_err(failed("make", &path))?;
    let taken = |_| format!("another pull into {} is still going", project.display());
    file.try_lock().map_err(taken).map(|()| file)
}

fn failed(what: &str, path: &Path) -> impl FnOnce(io::Error) -> String {
    move |e| format!("kit cannot {what} {}: {e}", path.display())
}

// ---- what belongs to the project

/// The files and folders Rojo reads for a project, relative to the lowest folder that holds them all.
#[derive(Default)]
struct Used {
    root: PathBuf,
    paths: BTreeSet<PathBuf>,
    notes: Vec<String>,
    /// The `globIgnorePaths` with the folder each counts from.
    ignore: Vec<(PathBuf, String)>,
}

/// `*` crosses folders, `**/` may be nothing (F180). Any other sign matches only itself: a glob we do
/// not understand ignores too little, and a file too many in a copy does no harm.
fn matches(glob: &str, path: &str) -> bool {
    let mut ends = path.char_indices().map(|(n, c)| n + c.len_utf8());
    if let Some(rest) = glob.strip_prefix("**/") {
        let mut folders = path.match_indices('/').map(|(n, _)| n + 1);
        return matches(rest, path) || folders.any(|n| matches(rest, &path[n..]));
    }
    if let Some(rest) = glob.strip_prefix('*') {
        return matches(rest, path) || ends.any(|n| matches(rest, &path[n..]));
    }
    match (glob.chars().next(), path.chars().next()) {
        (Some(g), Some(p)) if g == p => matches(&glob[g.len_utf8()..], &path[g.len_utf8()..]),
        (g, p) => g.is_none() && p.is_none(),
    }
}

impl Used {
    fn by(project: &Path) -> Result<Used, String> {
        let project = full(project)?;
        let mut used = Used {
            root: project.clone(),
            ..Used::default()
        };
        used.add(&project.join("default.project.json"))?;
        while let Some(path) = used.paths.iter().find(|p| !p.starts_with(&used.root)) {
            let path = path.display().to_string();
            if !used.root.pop() {
                return Err(format!("{path} lies on another drive than the project"));
            }
        }
        let relative = |p: &PathBuf| {
            p.strip_prefix(&used.root)
                .expect("the root is above")
                .into()
        };
        used.paths = used.paths.iter().map(relative).collect();
        Ok(used)
    }

    /// A file, or a folder with all in it. A project file also brings what it points to.
    fn add(&mut self, path: &Path) -> Result<(), String> {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if name == STAGE || self.ignores(path) || !self.paths.insert(path.to_owned()) {
            return Ok(());
        }
        if path.is_dir() {
            // Rojo makes an item of a `.git` folder too, so the folder counts, but not its files.
            let git = path.iter().any(|part| part == ".git");
            let all = entries(path)?.into_iter().filter(|p| !git || p.is_dir());
            return { all }.try_for_each(|p| self.add(&p));
        }
        if name.ends_with(".project.json") || name.ends_with(".project.jsonc") {
            let text = fs::read_to_string(path).map_err(failed("read", path))?;
            let json = parse(&tokens(&text)).map_err(|e| format!("{}: {e}", path.display()))?;
            for glob in json["globIgnorePaths"].as_array().into_iter().flatten() {
                let base = path.parent().expect("a file is in a folder").to_owned();
                self.ignore
                    .push((base, glob.as_str().unwrap_or_default().to_owned()));
            }
            return self.add_node(path, &json["tree"], "tree");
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
        if let Some(path) = node["$path"]
            .as_str()
            .or(node["$path"]["optional"].as_str())
        {
            if Path::new(path).is_absolute() {
                return Err(format!("{name}, {at}: write $path relative to the project"));
            }
            let path = full(&file.with_file_name(path))?;
            // `Foo.meta.json` beside `Foo.server.luau` belongs to it.
            let stem = |p: &Path| Some(p.file_name()?.to_str()?.split('.').next()?.to_owned());
            if path.is_file() {
                for near in entries(path.parent().expect("a file is in a folder"))? {
                    if near.is_file() && stem(&near) == stem(&path) {
                        self.add(&near)?;
                    }
                }
            } else if path.exists() {
                self.add(&path)?;
            } else if node["$path"].is_string() {
                self.notes
                    .push(format!("{name}, {at}: there is no {}", path.display()));
            }
        }
        for (name, child) in node.as_object().into_iter().flatten() {
            if !name.starts_with('$') {
                self.add_node(file, child, &format!("{at}.{name}"))?;
            }
        }
        Ok(())
    }
}

fn copy(paths: &BTreeSet<PathBuf>, from: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir(to).map_err(failed("make a new folder", to))?;
    for path in paths {
        let (from, to) = (from.join(path), to.join(path));
        let dir = if from.is_dir() {
            &*to
        } else {
            to.parent().expect("it is in `to`")
        };
        fs::create_dir_all(dir).map_err(failed("make", dir))?;
        if dir != to {
            fs::copy(&from, &to).map_err(failed("copy", &from))?;
        }
    }
    Ok(())
}

fn entries(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let list = fs::read_dir(dir).and_then(|all| all.map(|e| Ok(e?.path())).collect());
    list.map_err(failed("list", dir))
}

/// Absolute and without `..`. Links stay links: where they stand in the project counts.
fn full(path: &Path) -> Result<PathBuf, String> {
    let mut out = PathBuf::new();
    for part in std::path::absolute(path)
        .map_err(failed("find", path))?
        .components()
    {
        if part != Component::ParentDir {
            out.push(part);
        } else {
            out.pop();
        }
    }
    Ok(out)
}

// ---- Rojo

/// The program itself: the stub that Rokit puts in front of it is slow.
fn find_rojo(project: &Path) -> Result<PathBuf, String> {
    if let Some(path) = env::var_os("KIT_ROJO") {
        return Ok(path.into());
    }
    let project = full(project)?;
    let pins = project
        .ancestors()
        .filter_map(|d| fs::read_to_string(d.join("rokit.toml")).ok());
    let pinned = { pins }.find_map(|text| {
        let mut lines = text.lines().filter(|l| !l.trim_start().starts_with('#'));
        let (_, version) = lines.find_map(|l| l.split_once("rojo-rbx/rojo@"))?;
        Some(version.split(['"', '\'']).next()?.to_owned())
    });
    let version = pinned.unwrap_or("7.7.1".to_owned());
    let dir = env::home_dir()
        .unwrap_or_default()
        .join(".rokit/tool-storage/rojo-rbx/rojo");
    let path = dir
        .join(&version)
        .join(format!("rojo{}", env::consts::EXE_SUFFIX));
    let missing = || {
        format!(
            "Rojo {version} is not at {}: run `rokit install`",
            path.display()
        )
    };
    path.is_file().then_some(&path).cloned().ok_or_else(missing)
}

fn rojo(project: &Path, args: &[&Path]) -> Result<(), String> {
    let program = find_rojo(project)?;
    let mut command = std::process::Command::new(&program);
    let run = command
        .args(args)
        .env("NO_COLOR", "1")
        .output()
        .map_err(failed("start", &program))?;
    let text = String::from_utf8_lossy(&run.stderr);
    let error = text
        .split_once("[ERROR rojo] ")
        .map_or(&*text, |(_, error)| error);
    let words: Vec<&str> = error.split_whitespace().collect();
    let short = || {
        format!(
            "Rojo: {}",
            words.join(" ").chars().take(700).collect::<String>()
        )
    };
    run.status.success().then_some(()).ok_or_else(short)
}

// ---- the edit, as files

struct Change {
    file: PathBuf,
    old: Option<Vec<u8>>,
    new: Option<Vec<u8>>,
}

impl Change {
    fn name(&self, root: &Path, place: &Path) -> String {
        let word = match (&self.old, &self.new) {
            (None, _) => "new",
            (_, None) => "gone",
            _ => "changed",
        };
        let time = |path: &Path| fs::metadata(path).and_then(|m| m.modified()).ok();
        // Somebody may have worked on it since: their text is in `job/old` then, and this says so.
        let newer = time(&root.join(&self.file)) > time(place);
        let newer = if newer {
            " (the file was newer than the place)"
        } else {
            ""
        };
        format!(
            "{word} {}{newer}",
            self.file.to_string_lossy().replace('\\', "/")
        )
    }
}

/// What to do to the files of `clean` so that they say what `b` says and `a` does not.
fn edits(
    files: BTreeSet<PathBuf>,
    clean: &Path,
    a: &Path,
    b: &Path,
    before: &Path,
) -> Result<Vec<Change>, String> {
    let mut changes = Vec::new();
    for file in files {
        let [old, untouched, after] = [clean, a, b].map(|copy| fs::read(copy.join(&file)).ok());
        if untouched == after || file.iter().any(|part| part == ".git") {
            continue;
        }
        let new = match (&old, after) {
            (Some(old), Some(after)) => {
                Some(keep_the_rest(&file, old, &before.join(&file), after)?)
            }
            (_, after) => after,
        };
        if new != old {
            changes.push(Change { file, old, new });
        }
    }
    // Gone files first (`Foo.luau` may become `foo.luau`), then `init` files, which say what their
    // folder is: so a pull that was cut off anywhere can be done again.
    let init = |c: &Change| {
        c.file
            .file_stem()
            .is_some_and(|n| n.as_encoded_bytes().starts_with(b"init"))
    };
    changes.sort_by_key(|c| (c.new.is_some(), !init(c)));
    Ok(changes)
}

/// All files and folders in it, relative to it.
fn list(root: &Path) -> Result<BTreeSet<PathBuf>, String> {
    let (mut all, mut open) = (BTreeSet::new(), vec![root.to_owned()]);
    while let Some(dir) = open.pop() {
        for path in entries(&dir)? {
            all.insert(
                path.strip_prefix(root)
                    .expect("it was found in there")
                    .to_owned(),
            );
            open.extend(path.is_dir().then_some(path));
        }
    }
    Ok(all)
}

fn is_json(file: &Path) -> bool {
    file.extension()
        .is_some_and(|kind| kind == "json" || kind == "jsonc")
}

/// The new text of a file, with everything nobody edited as it was.
fn keep_the_rest(
    file: &Path,
    old: &[u8],
    before: &Path,
    after: Vec<u8>,
) -> Result<Vec<u8>, String> {
    let (Ok(old), Ok(new)) = (str::from_utf8(old), str::from_utf8(&after)) else {
        return Ok(after);
    };
    if is_json(file) {
        let read =
            |text: &str| parse(&tokens(text)).map_err(|e| format!("{}: {e}", file.display()));
        let before = fs::read_to_string(before)
            .ok()
            .and_then(|text| read(&text).ok());
        read(old)?;
        let (text, mut out) = (tokens(old), String::new());
        merge(&text, &mut 0, before.as_ref(), &read(new)?, &mut out);
        out.push_str(text.last().expect("there is always an empty last one").0);
        return Ok(out.into());
    }
    // Rojo writes `\n` only (F179).
    let windows = old.contains("\r\n") && file.extension() != Some("rbxmx".as_ref());
    Ok(if windows {
        new.replace("\r\n", "\n").replace('\n', "\r\n").into()
    } else {
        after
    })
}

// ---- JSON as text, so that comments, order and spaces stay

/// The spaces and comments before it; then one of `{}[]:,`, a string or another value. The last is empty.
type Token<'a> = (&'a str, &'a str);

fn tokens(mut text: &str) -> Vec<Token<'_>> {
    let mut all = Vec::new();
    while all
        .last()
        .is_none_or(|(_, token): &Token| !token.is_empty())
    {
        let start = text;
        loop {
            text = text.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
            let end = match text.get(..2) {
                Some("//") => text.find('\n'),
                Some("/*") => text.find("*/").map(|n| n + 2),
                _ => break,
            };
            text = &text[end.unwrap_or(text.len())..];
        }
        let gap = &start[..start.len() - text.len()];
        let mut open = false;
        let mut escaped = false;
        let end = text.char_indices().find(|&(n, c)| {
            if c == '"' && !escaped {
                open = !open;
            }
            escaped = open && c == '\\' && !escaped;
            !open && (n > 0 && c == '"' || c.is_whitespace() || "{}[]:,/".contains(c))
        });
        // A bracket or a closing quote belongs to its token, the end of a number does not.
        let end = end.map_or(
            text.len(),
            |(n, c)| if n == 0 || c == '"' { n + 1 } else { n },
        );
        let (token, rest) = text.split_at(end);
        all.push((gap, token));
        text = rest;
    }
    all
}

fn parse(all: &[Token]) -> Result<Value, String> {
    let closes = |n: usize| {
        all.get(n + 1)
            .is_some_and(|(_, next)| ["}", "]"].contains(next))
    };
    let plain = all
        .iter()
        .enumerate()
        .filter(|(n, (_, t))| *t != "," || !closes(*n));
    let plain: Vec<&str> = plain.map(|(_, (_, token))| *token).collect();
    serde_json::from_str(&plain.join(" ")).map_err(|e| format!("no valid JSON: {e}"))
}

/// Copies the value at `n` to `out`, with what `after` says and `before` does not. `n` ends behind it.
fn merge(text: &[Token], n: &mut usize, before: Option<&Value>, after: &Value, out: &mut String) {
    let (start, open) = (*n, text[*n].1);
    let mut skip = || {
        let mut depth = 0;
        while *n == start || depth > 0 {
            depth += ["{", "["].contains(&text[*n].1) as i32;
            depth -= ["}", "]"].contains(&text[*n].1) as i32;
            *n += 1;
        }
    };
    let nothing = Default::default();
    let (x, y) = match (open, before, after) {
        _ if before == Some(after) => {
            skip();
            return out.extend(
                text[start..*n]
                    .iter()
                    .flat_map(|(gap, token)| [*gap, *token]),
            );
        }
        ("{", None, Value::Object(y)) => (&nothing, y),
        ("{", Some(Value::Object(x)), Value::Object(y)) => (x, y),
        _ => {
            skip();
            return out.push_str(&format!("{}{}", text[start].0, short_numbers(after)));
        }
    };
    out.extend([text[start].0, open]);
    *n += 1;
    let (mut known, mut gap, mut comma) = (BTreeSet::new(), "", "");
    while text[*n].1 != "}" {
        let mut key: String = serde_json::from_str(text[*n].1).unwrap_or_default();
        // Old model files say `Properties`, Rojo writes `properties`.
        let small = key.to_lowercase();
        if !x.contains_key(&key) && !y.contains_key(&key) && y.contains_key(&small) {
            key = small;
        }
        gap = text[*n].0;
        let mut entry = [comma, gap, text[*n].1, text[*n + 1].0, ":"].concat();
        *n += 2;
        let (before, after) = match (x.get(&key), y.get(&key)) {
            // Somebody wrote a default down, or Rojo's way back leaves this out.
            (None, None) => (Some(&Value::Null), &Value::Null),
            (before, after) => (before, after.unwrap_or(&Value::Null)),
        };
        merge(text, n, before, after, &mut entry);
        if y.contains_key(&key) || !x.contains_key(&key) {
            out.push_str(&entry);
            comma = ",";
        }
        known.insert(key);
        *n += (text[*n].1 == ",") as usize;
    }
    for (key, value) in y
        .iter()
        .filter(|(k, v)| !known.contains(*k) && x.get(*k) != Some(v))
    {
        let space = &gap[gap.trim_end().len()..];
        out.push_str(&format!(
            "{comma}{space}{}: {}",
            Value::from(key.as_str()),
            short_numbers(value)
        ));
        comma = ",";
    }
    out.extend([text[*n].0, "}"]);
    *n += 1;
}

/// Rojo writes the `0.45` of a part as `0.44999998807907104`.
fn short_numbers(value: &Value) -> Value {
    match value {
        Value::Array(list) => list.iter().map(short_numbers).collect(),
        Value::Object(map) => map
            .iter()
            .map(|(k, v)| (k.clone(), short_numbers(v)))
            .collect(),
        Value::Number(n) if n.is_f64() => {
            let exact = n.as_f64().unwrap_or_default();
            let short = (exact as f32).to_string().parse().unwrap_or(exact);
            Value::from(if f64::from(exact as f32) == exact {
                short
            } else {
                exact
            })
        }
        other => other.clone(),
    }
}

// ---- into the project

/// The folder in the project where the new files lie ready. A pull that died leaves it to the next one.
const STAGE: &str = ".kit-new";

/// All or nothing, as far as files allow: the new files lie ready, the old ones are kept in `old`, no
/// target has changed since we read it. Only then the first one moves.
fn install(changes: &[Change], root: &Path, project: &Path, old: &Path) -> Result<(), String> {
    let stage = project.join(STAGE);
    _ = fs::remove_dir_all(&stage);
    let ready = put_ready(changes, root, &stage, old);
    let done = ready.and_then(|()| {
        let mut moves = changes.iter().enumerate();
        moves.try_for_each(|(n, c)| {
            move_in(c, root, &stage.join(n.to_string())).map_err(|e| {
                let (old, all) = (old.display(), changes.len());
                format!("{e}. {n} of {all} files are done: pull again. All old texts are in {old}")
            })
        })
    });
    _ = fs::remove_dir_all(&stage);
    done
}

fn put_ready(changes: &[Change], root: &Path, stage: &Path, old: &Path) -> Result<(), String> {
    let write = |path: &Path, text: &Option<Vec<u8>>| {
        let Some(text) = text else { return Ok(()) };
        fs::create_dir_all(path.parent().expect("a file is in a folder"))?;
        let mut file = fs::File::create(path)?;
        io::Write::write_all(&mut file, text)?;
        file.sync_all() // or a crash leaves empty ones (F158)
    };
    for (n, c) in changes.iter().enumerate() {
        let (new, keep) = (stage.join(n.to_string()), old.join(&c.file));
        write(&new, &c.new).map_err(failed("write", &new))?;
        write(&keep, &c.old).map_err(failed("write", &keep))?;
    }
    // Its bytes, not its time or number: those lie now and then (F156).
    match changes
        .iter()
        .find(|c| fs::read(root.join(&c.file)).ok() != c.old)
    {
        Some(c) => Err(format!(
            "no file was touched: somebody just changed {}",
            c.file.display()
        )),
        None => Ok(()),
    }
}

fn move_in(c: &Change, root: &Path, new: &Path) -> Result<(), String> {
    let target = root.join(&c.file);
    let target = fs::canonicalize(&target).unwrap_or(target); // through a link to the file itself
    let step = || {
        if c.new.is_none() {
            return fs::remove_file(&target);
        }
        fs::create_dir_all(target.parent().expect("a file is in a folder"))?;
        fs::rename(new, &target)
    };
    // Another program that reads the file stops us for a moment (F157).
    let again = |result: io::Result<()>, wait| {
        result.or_else(|_| {
            thread::sleep(Duration::from_millis(wait));
            step()
        })
    };
    [25, 50, 75]
        .into_iter()
        .fold(step(), again)
        .map_err(failed("write", &target))
}
