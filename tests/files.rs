//! `place.rs` and `pull.rs` from the outside, through `kit _file`: small projects, places Rojo 7.7.1 makes of them, and edits
//! as a hand in Studio would leave them. No Studio is needed. `cargo test --release --test files -- --ignored --nocapture`
//! prints the times that stand in the two files.

use rbx_dom_weak::types::{
    Attributes, BinaryString, CFrame, Content, Enum, Matrix3, Ref, Variant, Vector3,
};
use rbx_dom_weak::{InstanceBuilder, WeakDom, ustr};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};
use std::{env, fs, thread};

const PROJECT: &str = r#"{
  // the owner's own note, "quoted" and with { brackets
  "name": "small",
  "globIgnorePaths": ["**/*.spec.luau", "!**/keep.spec.luau", "src/shared/big/**"],
  "tree": {
    "$className": "DataModel",
    "Workspace": {
      "$properties": { "Gravity": 100.45, "FallenPartsDestroyHeight": -500 },
      "Lamp": { "$className": "Part", "$properties": { "Transparency": 0.45, "Position": [1, 2, 3] } },
      "Maps": { "$path": "maps" },
    },
    "ReplicatedStorage": { "$path": "src/shared" }, /* two */
    "ServerScriptService": { "$path": "../outside" },
    "Lighting": { "$properties": { "Brightness": 3 } },
    "StarterGui": { "$properties": { "NewerThanOurList": { "Bool": true } } }
  }
}
"#;

const FILES: [(&str, &str); 15] = [
    ("default.project.json", PROJECT),
    ("src/shared/A.luau", "local a = 1\nreturn a\n"),
    ("src/shared/Windows.luau", "local a = 1\r\nreturn a\r\n"),
    ("src/shared/Box/init.luau", "return {}\n"),
    ("src/shared/Pair/One.luau", "return 1\n"),
    ("src/shared/Tools/Saw.luau", "return 'saw'\n"),
    ("src/shared/Tools/Axe.luau", "return 'axe'\n"),
    ("src/shared/Tools/a.spec.luau", "ignored"),
    ("src/shared/keep.spec.luau", "return 'kept'\n"),
    ("src/shared/big/deep/film.luau", "ignored"),
    ("src/shared/data.json", "{ \"a\": 1 }\n"),
    ("src/shared/Bang.model.json", BANG),
    ("src/shared/Kit/default.project.json", KIT),
    ("src/shared/Kit/code/K.luau", "return 'k'\n"),
    ("../outside/Main.server.luau", "print('main')\n"),
];
const BANG: &str = r#"{"ClassName": "Sound", "Properties": {"Volume": 0.7}}"#;
const KIT: &str = r#"{"name": "Kit", "tree": {"$path": "code"}}"#;

// ---- places

fn load(path: &Path) -> WeakDom {
    rbx_binary::from_reader(fs::read(path).unwrap().as_slice()).unwrap()
}

fn store(dom: &WeakDom, path: &Path) {
    let mut bytes = Vec::new();
    rbx_binary::to_writer(&mut bytes, dom, dom.root().children()).unwrap();
    fs::write(path, bytes).unwrap();
}

fn find(dom: &WeakDom, path: &str) -> Ref {
    path.split('.').fold(dom.root_ref(), |r, name| {
        let mut all = dom.get_by_ref(r).unwrap().children().iter();
        *all.find(|c| dom.get_by_ref(**c).unwrap().name == name).expect(path)
    })
}

fn set(dom: &mut WeakDom, path: &str, name: &str, value: impl Into<Variant>) {
    let r = find(dom, path);
    let item = dom.get_by_ref_mut(r).unwrap();
    item.properties.insert(ustr(name), value.into());
}

fn write(dom: &mut WeakDom, path: &str, source: &str) {
    set(dom, path, "Source", source.to_owned());
}

fn new(class: &str, name: &str) -> InstanceBuilder {
    InstanceBuilder::new(class).with_name(name)
}

fn part(name: &str, y: f32) -> InstanceBuilder {
    let at = CFrame::new(Vector3::new(0.0, y, 0.0), Matrix3::identity());
    new("Part", name).with_property("CFrame", at)
}

fn module(name: &str, source: &str) -> InstanceBuilder {
    new("ModuleScript", name).with_property("Source", source.to_owned())
}

fn place(services: Vec<InstanceBuilder>) -> WeakDom {
    WeakDom::new(InstanceBuilder::new("DataModel").with_children(services))
}

// ---- a project in a folder of its own, which goes away with it

struct Project(PathBuf);

impl Drop for Project {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.0);
    }
}

fn answer(run: &mut Command) -> Result<Value, String> {
    let bytes = run.output().unwrap().stdout;
    let answer: Value = serde_json::from_slice(&bytes).expect("one JSON line");
    let error = answer["error"].as_str().map(str::to_owned);
    error.map_or(Ok(answer["ok"].clone()), Err)
}

fn texts(list: &Value) -> Vec<&str> {
    let list = list.as_array().unwrap();
    list.iter().map(|v| v.as_str().unwrap()).collect()
}

fn has(text: &str, words: &[&str]) {
    let missing = words.iter().find(|word| !text.contains(**word));
    assert_eq!(missing, None, "in: {text}");
}

impl Project {
    fn new(name: &str) -> Project {
        let top = env::temp_dir().join(format!("kit-test-{}-{name}", std::process::id()));
        _ = fs::remove_dir_all(&top);
        fs::create_dir_all(top.join("small/maps")).unwrap();
        let project = Project(top);
        FILES.iter().for_each(|(file, text)| project.write(file, text));
        fs::create_dir(project.path("src/shared/Empty")).unwrap();
        let map = new("Model", "Map").with_children([part("Step", 1.0), part("Step", 2.0)]);
        store(&place(vec![map]), &project.path("maps/Map.rbxm"));
        project
    }

    fn path(&self, file: &str) -> PathBuf {
        self.0.join("small").join(file)
    }

    fn write(&self, file: &str, text: &str) {
        let path = self.path(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn kit(&self, op: &str, paths: &[&Path]) -> Command {
        let mut run = Command::new(env!("CARGO_BIN_EXE_kit"));
        run.args(["_file", op]).args(paths);
        run.env("KIT_HOME", self.0.join("home"));
        run
    }

    fn build(&self, out: &Path) -> Command {
        self.kit("build", &[&self.path(""), out])
    }

    fn pull(&self, place: &Path) -> Result<Value, String> {
        let dir = self.0.join("job/pull");
        answer(&mut self.kit("pull", &[&self.path(""), place, &dir]))
    }

    /// Builds it, lets `hand` edit the place, and answers where the edited place is.
    fn edited(&self, hand: impl FnOnce(&mut WeakDom)) -> PathBuf {
        let (built, place) = (self.0.join("built.rbxl"), self.0.join("place.rbxl"));
        answer(&mut self.build(&built)).unwrap();
        let mut dom = load(&built);
        hand(&mut dom);
        store(&dom, &place);
        place
    }

    /// Does what `save.rs` does with the list, and names each file.
    fn save(&self, done: &Value) -> Vec<String> {
        let mut names = Vec::new();
        for w in done["writes"].as_array().unwrap() {
            let [to, old, new] = [0, 1, 2].map(|n| w[n].as_str().map(Path::new));
            let to = to.unwrap();
            assert_eq!(fs::read(to).ok(), old.map(|old| fs::read(old).unwrap()));
            fs::create_dir_all(to.parent().unwrap()).unwrap();
            match new {
                Some(new) => _ = fs::copy(new, to).unwrap(),
                None => fs::remove_file(to).unwrap(),
            }
            let word = if new.is_none() { "gone" } else { old.map_or("new", |_| "changed") };
            names.push(
                format!("{word} {}", to.strip_prefix(&self.0).unwrap().display())
                    .replace('\\', "/"),
            );
        }
        let emptied = texts(&done["emptied"]).into_iter();
        emptied.for_each(|dir| fs::remove_dir(dir).unwrap());
        names
    }

    /// Every file and folder with its bytes.
    fn files(&self) -> BTreeMap<String, Vec<u8>> {
        let mut all = BTreeMap::new();
        let mut open = vec![self.path(""), self.0.join("outside")];
        while let Some(dir) = open.pop() {
            for path in fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()) {
                let name =
                    path.strip_prefix(&self.0).unwrap().display().to_string().replace('\\', "/");
                all.insert(name, fs::read(&path).unwrap_or_default());
                open.extend(path.is_dir().then_some(path));
            }
        }
        all
    }
}

// ---- pull

type Hand = fn(&mut WeakDom);
type Names = &'static [&'static str];

/// Edits, the files they change, the folders that go, and what has no home. Without the naming of what is left it is red.
#[test]
fn each_edit_comes_home_or_is_named() {
    #[rustfmt::skip]
    let table: [(&str, Hand, Names, Names, Names); 8] = [
        ("nothing", |_| {}, &[], &[], &[]),
        ("text", |d| {
            write(d, "ReplicatedStorage.A", "local a = 2\nreturn a\n");
            write(d, "ReplicatedStorage.Windows", "local a = 5\nreturn a\n");
            write(d, "ServerScriptService.Main", "print('new')\n");
            write(d, "ReplicatedStorage.Kit.K", "return 'new'\n");
        }, &["changed outside/Main.server.luau", "changed small/src/shared/A.luau",
            "changed small/src/shared/Kit/code/K.luau", "changed small/src/shared/Windows.luau"], &[], &[]),
        ("deleted, new, renamed, moved", |d| {
            d.destroy(find(d, "ReplicatedStorage.A"));
            d.insert(find(d, "ReplicatedStorage.Tools"), module("ByHand", "return 42\n"));
            let saw = find(d, "ReplicatedStorage.Tools.Saw");
            d.get_by_ref_mut(saw).unwrap().name = "Drill".into();
            d.transfer_within(find(d, "ReplicatedStorage.Tools.Axe"), find(d, "ServerScriptService"));
        }, &["new outside/Axe.luau", "gone small/src/shared/A.luau", "gone small/src/shared/Tools/Axe.luau",
            "new small/src/shared/Tools/ByHand.luau", "new small/src/shared/Tools/Drill.luau",
            "gone small/src/shared/Tools/Saw.luau"], &[], &[]),
        // Rojo drops the child of a script that is one file, and leaves the folders of a nested project, without a word.
        ("folders", |d| {
            d.insert(find(d, "ReplicatedStorage.A"), module("Child", ""));
            d.insert(find(d, "ReplicatedStorage.Box"), module("New", "return 42\n"));
            ["Kit", "Pair", "Empty"].iter().for_each(|n| d.destroy(find(d, &format!("ReplicatedStorage.{n}"))));
        }, &["new small/src/shared/Box/New.luau", "gone small/src/shared/Pair/One.luau"],
            &["small/src/shared/Empty", "small/src/shared/Pair"],
            &["ReplicatedStorage.A.Child: new ModuleScript", "ReplicatedStorage.Kit: gone Folder"]),
        ("one of two namesakes in a model", |d| {
            let second = d.get_by_ref(find(d, "Workspace.Maps.Map")).unwrap().children()[1];
            d.get_by_ref_mut(second).unwrap().properties.insert(ustr("Transparency"), 0.5f32.into());
        }, &["changed small/maps/Map.rbxm"], &[], &[]),
        // The last two are what Studio writes by itself, but here the project says something else.
        ("values in JSON files", |d| {
            set(d, "Workspace.Lamp", "Transparency", 0.6f32);
            set(d, "Workspace", "Attributes", Attributes::new().with("HandNote", "hi".to_owned()));
            set(d, "ReplicatedStorage.Bang", "Volume", 0.9f32);
            write(d, "ReplicatedStorage.data", "return {a = 2}");
            set(d, "Lighting", "Brightness", 1.0f32);
            set(d, "StarterGui", "NewerThanOurList", false);
        }, &[], &[], &["Lighting: Brightness 3.0 -> 1.0", "ReplicatedStorage.Bang: Volume 0.7 -> 0.9",
            "ReplicatedStorage.data: Source 3 lines changed", "StarterGui: NewerThanOurList true -> false",
            "Workspace.Lamp: Transparency 0.45 -> 0.6", "Workspace: attribute HandNote unset -> \"hi\""]),
        ("no home", |d| {
            d.insert(find(d, "Workspace"), new("Model", "HandMade").with_child(part("Step", 1.0)));
            d.insert(find(d, "Workspace"), new("Terrain", "Terrain").with_property("WaterWaveSize", 0.4f32));
            d.insert(d.root_ref(), new("SoundService", "SoundService").with_property("RolloffScale", 2.5f32));
            d.insert(d.root_ref(), new("Teams", "Teams").with_child(new("Team", "Reds")));
            write(d, "ReplicatedStorage.A", "return 1\n");
        }, &["changed small/src/shared/A.luau"], &[], &["SoundService: new RolloffScale 2.5", "Teams.Reds: new Team",
            "Workspace.HandMade: new Model, 1 items inside", "Workspace.Terrain: new WaterWaveSize 0.4"]),
        ("what Studio adds by itself", |d| {
            let camera = d.insert(find(d, "Workspace"), new("Camera", "Camera"));
            set(d, "Workspace", "CurrentCamera", camera);
            set(d, "ReplicatedStorage.A", "ScriptGuid", "{2}".to_owned());
            // Every property at its default. Rojo does not know this one and made a file for each script.
            set(d, "ReplicatedStorage.A", "SerializedOverrides", BinaryString::new());
            set(d, "Workspace", "UseNewLuauTypeSolver", Enum::from_u32(1));
            set(d, "Workspace.Maps.Map", "NeedsPivotMigration", false);
            set(d, "Workspace.Lamp", "Reflectance", 0.0f32);
            set(d, "ReplicatedStorage", "NewerToo", false);
            set(d, "Workspace.Lamp", "Attributes", Attributes::new().with("RBX_Note", 1.0));
            d.insert(find(d, "Workspace"), new("Terrain", "Terrain"));
            let scripts = new("StarterPlayerScripts", "StarterPlayerScripts");
            d.insert(d.root_ref(), new("StarterPlayer", "StarterPlayer").with_child(scripts));
            let stamp = new("StringValue", "InsertionHash");
            d.insert(d.root_ref(), new("InsertService", "InsertService").with_child(stamp));
        }, &[], &[], &[]),
    ];
    thread::scope(|s| {
        for (name, hand, files, folders, left) in table {
            s.spawn(move || check(name, hand, files, folders, left));
        }
    });
}

/// `writes` holds exactly `files`, the pull itself touches nothing, everything else stays byte for byte, what has no home is
/// in `left`, and a second pull writes nothing and names the same.
fn check(name: &str, hand: Hand, files: Names, folders: Names, left: Names) {
    let project = Project::new(name);
    let before = project.files();
    let place = project.edited(hand);
    let done = project.pull(&place).unwrap();
    assert!(project.files() == before, "{name}: a pull wrote");
    assert_eq!(project.save(&done), files, "{name}: {done:#}");
    let named = texts(&done["left"]);
    let same = named.iter().zip(left).all(|(named, left)| named.starts_with(left));
    assert!(same && named.len() == left.len(), "{name}: {done:#}");
    let notes = texts(&done["notes"]).join(" ");
    has(&notes, &["Workspace.Lamp: Rojo loses `Position`"]);
    let unsure = notes.contains("ReplicatedStorage.NewerToo");
    assert_eq!(unsure, name.contains("Studio"), "{notes}");
    let after = project.files();
    for path in before.keys().chain(after.keys()) {
        let mut told = files.iter().chain(folders);
        let told = told.any(|f| f.split(' ').next_back() == Some(path));
        assert_eq!(before.get(path) != after.get(path), told, "{name}: {path}");
    }
    let copies = project.0.join("job/pull/a/small/src/shared");
    let copied = ["keep.spec.luau", "big", "Tools/a.spec.luau", "big/deep"];
    let copied = copied.map(|file| copies.join(file).exists());
    assert_eq!(copied, [true, true, false, false], "{name}");
    let again = project.pull(&place).unwrap();
    assert!(project.save(&again).is_empty(), "{name}: {again:#}");
    assert_eq!(again["left"], done["left"], "{name}");
}

/// To Windows `a.luau` and `A.luau` are one file: a script renamed like that was deleted.
#[test]
fn a_rename_in_case_only_deletes_nothing() {
    let project = Project::new("case");
    let place = project.edited(|d| {
        for (path, name) in [("ReplicatedStorage.A", "a"), ("ReplicatedStorage.Tools", "tools")] {
            let r = find(d, path);
            d.get_by_ref_mut(r).unwrap().name = name.into();
        }
        write(d, "ReplicatedStorage.a", "return 'new'\n");
    });
    let done = project.pull(&place).unwrap();
    let left = texts(&done["left"]).join("\n");
    assert_eq!(project.save(&done), ["changed small/src/shared/A.luau"], "{done:#}");
    let how = "renamed in upper and lower case only, was";
    has(
        &left,
        &[
            &format!("ReplicatedStorage.a: {how} \"A\""),
            &format!("ReplicatedStorage.tools: {how} \"Tools\""),
        ],
    );
    has(&done["notes"].to_string(), &["rename its file yourself"]);
    assert_eq!(fs::read_to_string(project.path("src/shared/A.luau")).unwrap(), "return 'new'\n");
}

/// What a project in a project ignores, its neighbours keep: else every pull names `Zed.note` as new.
#[test]
fn a_nested_project_ignores_only_for_itself() {
    let project = Project::new("nested");
    let kit = r#"{"name": "Kit", "globIgnorePaths": ["**/*.txt"], "tree": {"$path": "code"}}"#;
    project.write("src/shared/Kit/default.project.json", kit);
    project.write("src/shared/Kit/code/hidden.txt", "hidden");
    project.write("src/shared/Zed/note.txt", "seen");
    let place = project.edited(|d| write(d, "ReplicatedStorage.A", "return 'new'\n"));
    let done = project.pull(&place).unwrap();
    assert_eq!(project.save(&done), ["changed small/src/shared/A.luau"]);
    assert!(texts(&done["left"]).is_empty(), "{done:#}");
}

/// Whole jobs through `kit do` and a hub; none of them needs a Studio.
struct Hub<'a>(&'a Project, PathBuf);

impl Hub<'_> {
    fn over(project: &Project) -> Hub<'_> {
        let exe = project.0.join("kit.exe");
        fs::copy(env!("CARGO_BIN_EXE_kit"), &exe).unwrap();
        Hub(project, exe)
    }
    fn job(&self, text: &str) -> String {
        let mut run = Command::new(&self.1);
        run.args(["do", "small", text])
            .current_dir(&self.0.0)
            .env("KIT_HOME", self.0.0.join("home"));
        String::from_utf8(run.output().unwrap().stdout).unwrap()
    }
}

impl Drop for Hub<'_> {
    /// Without the kit that was called the hub takes itself for an old one, and goes.
    fn drop(&mut self) {
        _ = fs::remove_file(&self.1);
        let end = Instant::now() + Duration::from_secs(10);
        while self.0.0.join("home").exists() && Instant::now() < end {
            _ = fs::remove_dir_all(self.0.0.join("home"));
            thread::sleep(Duration::from_millis(50));
        }
    }
}

/// `save` only if every part has passed; each pull brings its own files; and a pull that was refused takes no folder away.
#[test]
fn a_job_keeps_all_it_says_and_no_more() {
    let project = Project::new("job");
    let edited = |name: &str, source: &str, empty: bool| {
        let place = project.edited(|d| {
            write(d, "ReplicatedStorage.A", source);
            if empty {
                d.destroy(find(d, "ReplicatedStorage.Empty"));
            } else {
                d.insert(d.root_ref(), new("Teams", "Teams").with_child(new("Team", "Reds")));
            }
        });
        fs::rename(place, project.0.join(name)).unwrap();
    };
    edited("one.rbxl", "return 'one'\n", true);
    edited("two.rbxl", "return 'two'\n", false);
    edited("three.rbxl", "return 'three'\n", true);
    let hub = Hub::over(&project);
    let source = || fs::read_to_string(project.path("src/shared/A.luau")).unwrap();

    has(&hub.job("--@ save out.rbxl\n--@ pull two.rbxl dry"), &["FAIL", "no file for these"]);
    assert!(!project.0.join("out.rbxl").exists(), "a job that failed has saved");

    // Nobody is asked for his yes to a job that fails.
    has(&hub.job("--@ publish 123\n--@ pull two.rbxl dry"), &["FAIL", "no file for these"]);

    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        let held =
            fs::File::options().read(true).share_mode(1).open(project.path("src/shared/A.luau"));
        has(&hub.job("--@ pull one.rbxl"), &["FAIL", "not saved", "can not be written"]);
        drop(held);
    }
    assert!(project.path("src/shared/Empty").exists(), "nothing was pulled, but a folder is gone");

    has(&hub.job("--@ pull one.rbxl\n--@ pull three.rbxl dry"), &["OK"]);
    assert_eq!(source(), "return 'one'\n");
    assert!(!project.path("src/shared/Empty").exists());
}

/// Somebody worked in the project after the place was made: that stays, and is named.
#[test]
fn newer_work_is_never_put_back() {
    let project = Project::new("newer");
    let place = project.edited(|d| {
        write(d, "ReplicatedStorage.A", "return 'studio'\n");
        write(d, "ServerScriptService.Main", "print('studio')\n");
        d.destroy(find(d, "ReplicatedStorage.Windows"));
    });
    thread::sleep(Duration::from_millis(20)); // a file's time is that coarse
    // Nobody touched the saw in Studio, the place only holds its older text.
    let files = ["A.luau", "Tools/Saw.luau", "Windows.luau"].map(|f| format!("src/shared/{f}"));
    for file in &files {
        project.write(file, "return 'somebody'\n");
    }
    let done = project.pull(&place).unwrap();
    assert_eq!(project.save(&done), ["changed outside/Main.server.luau"]);
    let left = texts(&done["left"]);
    for (file, sentence) in files.iter().zip(&left) {
        has(
            sentence,
            &[&format!("small/{file}: not written: changed "), "s ago. Studio's version"],
        );
        let mine = fs::read_to_string(project.path(file)).unwrap();
        assert_eq!(mine, "return 'somebody'\n");
    }
    let studio = left[0].split("lies in ").nth(1).unwrap().split(". Is").next().unwrap();
    assert_eq!(fs::read_to_string(studio).unwrap(), "return 'studio'\n");
    has(
        left[2],
        &["has no such file. Is that change in the place already? Pull a copy of the place"],
    );
}

#[test]
fn what_rojo_cannot_do_is_said() {
    let project = Project::new("refused");
    let pull = |hand: Hand| project.pull(&project.edited(hand)).unwrap_err();
    has(&pull(|d| d.destroy(find(d, "Workspace.Lamp"))), &["no way back", "Lamp"]);
    // Rojo itself would put all of `Tools` into one Tools.rbxm and delete its scripts.
    let twin: Hand = |d| _ = d.insert(find(d, "ReplicatedStorage.Tools"), module("Saw", ""));
    has(&pull(twin), &["share a name"]);
    let out = project.0.join("out.rbxl");
    let lost = PROJECT.replace("../outside", "nowhere");
    project.write("default.project.json", &lost);
    let notes = answer(&mut project.build(&out)).unwrap().to_string();
    has(&notes, &["ServerScriptService: there is no"]);
    project.write("src/shared/Bang.model.json", "{");
    let error = answer(&mut project.build(&out)).unwrap_err();
    has(&error, &["Rojo: ", "Bang.model.json"]);
}

/// The same project is built once, and no change is overlooked, also one that keeps size and time (F156).
#[test]
#[cfg(unix)] // the stand-in for Rojo is a shell script
fn a_build_is_not_done_twice() {
    use std::os::unix::fs::PermissionsExt;
    let project = Project::new("twice");
    let real = ".rokit/tool-storage/rojo-rbx/rojo/7.7.1/rojo";
    let real = env::home_dir().unwrap().join(real);
    let real = env::var_os("KIT_ROJO").map_or(real, PathBuf::from);
    let [rojo, ran, late, out] = ["rojo", "ran", "late", "out.rbxl"].map(|n| project.0.join(n));
    let file = project.path("src/shared/A.luau");
    // While `late` is there, somebody saves it over A right after Rojo has read A.
    let [r, n, l, f] = [&real, &ran, &late, &file].map(|p| p.display());
    let script = format!("#!/bin/sh\n{r} \"$@\"\necho >{n}\n[ ! -e {l} ] || mv {l} {f}\n");
    fs::write(&rojo, script).unwrap();
    fs::set_permissions(&rojo, fs::Permissions::from_mode(0o755)).unwrap();
    // Does Rojo run, and is this text in the place?
    let build = |text: &str| {
        thread::sleep(Duration::from_millis(80));
        let _ = fs::remove_file(&ran);
        answer(project.build(&out).env("KIT_ROJO", &rojo)).unwrap();
        let dom = load(&out);
        let a = dom.get_by_ref(find(&dom, "ReplicatedStorage.A")).unwrap();
        let source = Variant::String(text.to_owned());
        assert_eq!(a.properties[&ustr("Source")], source);
        ran.exists()
    };
    let old = "local a = 1\nreturn a\n";
    assert!(build(old) && !build(old));

    let new = old.replace('1', "7");
    let time = fs::metadata(&file).unwrap().modified().unwrap();
    fs::write(&late, &new).unwrap();
    let open = fs::File::options().write(true).open(&late).unwrap();
    open.set_modified(time).unwrap();
    fs::rename(&late, &file).unwrap();
    assert!(build(&new) && !build(&new));

    fs::create_dir(project.path("src/shared/Empty2")).unwrap();
    assert!(build(&new) && !build(&new));

    project.write("src/shared/A.luau", "early");
    fs::write(&late, "later").unwrap();
    assert!(build("early") && build("later") && !build("later"));
    let kept = fs::read_dir(project.0.join("home/built")).unwrap().count();
    assert_eq!(kept, 1);
}

// ---- diff, facts, damaged files

fn diff(name: &str, old: Vec<InstanceBuilder>, new: Vec<InstanceBuilder>) -> Vec<String> {
    let project = Project::new(name);
    let [x, y] = ["a.rbxl", "b.rbxl"].map(|n| project.0.join(n));
    let space = |all| place(vec![InstanceBuilder::new("Workspace").with_children(all)]);
    store(&space(old), &x);
    store(&space(new), &y);
    let lines = answer(&mut project.kit("diff", &[&x, &y])).unwrap();
    texts(&lines).into_iter().map(str::to_owned).collect()
}

/// Names that repeat (F121), hold dots or change, items in another order, links, NaN (F127) and scripts.
#[test]
fn diff_says_who_is_who() {
    let p = |y: f32| part("P", y);
    let old = vec![p(1.0), p(2.0), p(3.0), part("a.b", 4.0), part("Name", 7.0)];
    let glass = p(3.0).with_property("Transparency", 0.5f32);
    let neon = part("a.b", 4.0).with_property("Material", Enum::from_u32(288));
    // The first P is gone, the third is glass, all stand in another order.
    let wanted = [
        "Workspace.Other: renamed, was \"Name\"",
        "Workspace.P[1]: Transparency 0.0 -> 0.5",
        "Workspace.P[1]: gone Part, 0 items inside",
        "Workspace[\"a.b\"]: Material Plastic -> Neon",
    ];
    let new_ones = vec![part("Other", 7.0), neon, glass, p(2.0)];
    assert_eq!(diff("names", old, new_ones), wanted);

    // 250 new parts are one thing to know, not 250 lines.
    let many = (1..=250).map(|n| part(&format!("Block{n}"), n as f32)).collect();
    assert_eq!(
        diff("many", vec![], many),
        ["Workspace: 250 new Part: Block1, Block2 ... Block250"]
    );

    // Empty is not the same as never set: that would be "Label".
    let label = |text: &str| vec![new("TextLabel", "L").with_property("Text", text.to_owned())];
    let wanted = ["Workspace.L: Text \"Label\" -> \"\""];
    assert_eq!(diff("empty", label("Label"), label("")), wanted);

    // A file that says nothing about its light opens at 1 (F70): an edit or not, it is named.
    let light = |has: bool| {
        let all = new("Lighting", "Lighting").with_property("ClockTime", 9.0f32);
        vec![if has { all.with_property("Brightness", 1.0f32) } else { all }]
    };
    let project = Project::new("light");
    let [x, y] = ["a.rbxl", "b.rbxl"].map(|n| project.0.join(n));
    store(&place(light(false)), &x);
    store(&place(light(true)), &y);
    let lines = answer(&mut project.kit("diff", &[&x, &y])).unwrap();
    has(&lines.to_string(), &["Lighting.Brightness 1.0"]);

    // The part is another one, at the same path.
    let link = |class: &str| {
        let x = new(class, "X");
        let weld = new("WeldConstraint", "W").with_property("Part0Internal", x.referent());
        vec![x, weld]
    };
    let lines = diff("same path", link("Part"), link("MeshPart")).join("\n");
    has(&lines, &["X: gone Part", "X: new MeshPart", "points to another Workspace.X"]);

    // Studio makes it by itself.
    let look = new("SurfaceAppearance", "Look");
    let pack = Content::from_uri("rbxassetid://4");
    let packed = new("SurfaceAppearance", "Look").with_property("TexturePackContent", pack);
    assert!(diff("pack", vec![look], vec![packed]).is_empty());

    let world = |to: usize, source: &str| {
        let [x, y] = [part("X", 1.0), part("Y", 2.0)];
        let link = [x.referent(), y.referent()][to];
        let weld = new("WeldConstraint", "W").with_property("Part0Internal", link);
        let nan = new("NumberValue", "N").with_property("Value", f64::NAN);
        vec![x, y, weld, module("S", source), nan]
    };
    let lines = diff("links", world(0, "a\nb\nc\nd"), world(1, "a\nB\nc\nD"));
    let wanted = ["S: Source 2 lines changed, first line 2: B", "X -> Workspace.Y"];
    assert!(lines.len() == 2 && lines[0].ends_with(wanted[0]), "{lines:?}");
    assert!(lines[1].ends_with(wanted[1]), "{lines:?}");
}

/// Puts a property of a kind that no reader knows yet into a place, for its first class.
fn add_newer_kind(file: &Path, value: &[u8], packed: bool) {
    let bytes = fs::read(file).unwrap();
    let mut data = 0u32.to_le_bytes().to_vec(); // the number of the class
    data.extend(9u32.to_le_bytes());
    data.extend(b"NewerKind\xF0");
    data.extend(value);
    let body = if packed { zstd::bulk::compress(&data, 0).unwrap() } else { data.clone() };
    let mut chunk = b"PROP".to_vec();
    let sizes = [if packed { body.len() } else { 0 }, data.len(), 0];
    chunk.extend(sizes.iter().flat_map(|n| (*n as u32).to_le_bytes()));
    chunk.extend(body);
    let at = bytes.windows(4).position(|four| four == b"PRNT").unwrap();
    fs::write(file, [&bytes[..at], &chunk, &bytes[at..]].concat()).unwrap();
}

/// The reader drops such a property without a word: without `unread` all of these are empty.
#[test]
fn what_the_reader_drops_is_named() {
    let project = Project::new("newer-kind");
    let [x, y] = ["a.rbxl", "b.rbxl"].map(|n| project.0.join(n));
    let make = |file: &Path, value: Option<&[u8]>, packed| {
        store(&place(vec![new("Workspace", "Workspace")]), file);
        value.into_iter().for_each(|v| add_newer_kind(file, v, packed));
    };
    let diff = || texts(&answer(&mut project.kit("diff", &[&x, &y])).unwrap()).join(" ");
    let named = "Workspace.NewerKind: differs, but kit cannot read it: look at it in Studio";
    for packed in [false, true] {
        make(&x, Some(b"one"), packed);
        make(&y, Some(b"one"), !packed);
        assert_eq!(diff(), "");
        make(&y, Some(b"two"), packed);
        assert_eq!(diff(), named);
        make(&x, None, packed);
        assert_eq!(diff(), named);
    }
    let edited = project.edited(|d| write(d, "ReplicatedStorage.A", "return 'new'\n"));
    add_newer_kind(&edited, b"one", true);
    let done = project.pull(&edited).unwrap();
    assert_eq!(project.save(&done), ["changed small/src/shared/A.luau"]);
    let left = texts(&done["left"]);
    assert!(left.len() == 1 && left[0].contains(".NewerKind: differs, but kit cannot"), "{left:?}");
}

const NOTE: &str = "kit_maps_5e1b0c7d9a42";

/// What Studio would make an asset of on the owner's account (F271): it must not see one map, and every map comes back,
/// whatever an edit did meanwhile. Without the maps in the note, or with one forgotten, it is red.
#[test]
fn studio_sees_no_maps_and_all_come_back() {
    let project = Project::new("surfaces");
    let [mine, quiet, saved, back, packs] =
        ["mine.rbxl", "quiet.rbxl", "saved.rbxl", "back.rbxl", "packs.json"]
            .map(|n| project.0.join(n));
    let uri = |n: u32| Content::from_uri(format!("rbxassetid://{n}"));
    let hand = BinaryString::from(b"hand".to_vec()); // so a text comes back (F127)
    // Looks like the note kit itself writes, and is none.
    let trap = b"AAA\x08\0\0\0kit_maps\x02\x02\0\0\0{}BBB".to_vec();
    let note = Attributes::new().with("Mine", hand).with("kit_maps", 42.0);
    let note = note.with("Atrap", BinaryString::from(trap));
    let look = |name: &str| new("SurfaceAppearance", name);
    let surfaces = [
        look("Plain")
            .with_property("ColorMapContent", uri(1))
            .with_property("NormalMapContent", uri(2)),
        look("Packed")
            .with_property("ColorMapContent", uri(3))
            .with_property("TexturePackContent", uri(4)),
        look("Known").with_property("ColorMapContent", uri(3)),
        look("Swap")
            .with_property("ColorMapContent", uri(3))
            .with_property("TexturePackContent", uri(4)),
        look("Anew")
            .with_property("ColorMapContent", uri(5))
            .with_property("RoughnessMapContent", uri(6))
            .with_property("TexturePackContent", uri(4))
            .with_property("Attributes", note.clone()),
        look("Bare").with_property("Attributes", note.clone()),
        look("Goes").with_property("ColorMapContent", uri(8)),
        new("MaterialVariant", "Mud")
            .with_property("MetalnessMapContent", uri(9))
            .with_property("TexturePackContent", uri(12)),
        new("TerrainDetail", "Side").with_property("ColorMapContent", uri(10)),
        part("Trap", 1.0).with_property("Attributes", note.clone()),
    ];
    store(&place(vec![new("Workspace", "Workspace").with_children(surfaces)]), &mine);
    let n = answer(&mut project.kit("quiet", &[&mine, &quiet, &packs])).unwrap();
    assert_eq!(n, 6, "all but the bare one and those with their own pack");
    let known = fs::read_to_string(&packs).unwrap();
    assert_eq!(known, r#"{"ColorMap=3":"rbxassetid://4"}"#, "not the old pack beside new maps");
    let maps = |file: &Path| {
        let dom = load(file);
        let line = |i: &rbx_dom_weak::Instance| {
            let all = i.properties.iter().filter_map(|(name, value)| match value {
                Variant::Content(c) => Some((name.as_str(), c.as_uri()?)),
                _ => None,
            });
            let all: BTreeMap<_, _> = all.collect();
            let all = all.iter().map(|(name, uri)| format!(" {}{}", &name[..1], &uri[13..]));
            i.name.clone() + &all.collect::<String>()
        };
        let mut all: Vec<_> = dom.descendants().skip(2).map(line).collect();
        all.sort();
        all.join(", ")
    };
    assert_eq!(
        maps(&quiet),
        "Anew, Bare, Goes, Known C3 T4, Mud, Packed C3 T4, Plain, Side, Swap C3 T4, Trap"
    );

    let mut dom = load(&quiet);
    let twin = dom.clone_within(find(&dom, "Workspace.Plain"));
    dom.get_by_ref_mut(twin).unwrap().name = "Twin".into();
    dom.transfer_within(twin, find(&dom, "Workspace"));
    dom.destroy(find(&dom, "Workspace.Goes"));
    set(&mut dom, "Workspace.Anew", "ColorMapContent", uri(50));
    // The old pack would go on showing the old picture: of a surface that kept it, of the copy of one that got it, and one
    // set by hand.
    set(&mut dom, "Workspace.Swap", "ColorMapContent", uri(61));
    let copy = dom.clone_within(find(&dom, "Workspace.Known"));
    dom.get_by_ref_mut(copy).unwrap().name = "Copy".into();
    dom.transfer_within(copy, find(&dom, "Workspace"));
    set(&mut dom, "Workspace.Copy", "NormalMapContent", uri(62));
    let hand = look("Hand").with_property("ColorMapContent", uri(1));
    dom.insert(find(&dom, "Workspace"), hand.with_property("TexturePackContent", uri(4)));
    store(&dom, &saved);
    answer(&mut project.kit("put_back", &[&saved, &quiet, &back])).unwrap();
    let wanted = "Anew C50 R6, Bare, Copy C3 N62, Hand C1, Known C3 T4, Mud M9 T12, Packed C3 T4, \
                  Plain C1 N2, Side C10, Swap C61, Trap, Twin C1 N2";
    assert_eq!(maps(&back), wanted);
    let dom = load(&back);
    for i in dom.descendants() {
        let left = i.properties.get(&ustr("Attributes")).cloned();
        let left = left.filter(|a| *a != Variant::Attributes(Attributes::new()));
        let had = ["Anew", "Bare", "Trap"].contains(&i.name.as_str());
        assert_eq!(left, had.then(|| note.clone().into()), "{}", i.name);
    }

    // A pull must not take the old pack into the project either, nor name it as left.
    let looks = |maps: [u32; 2]| {
        let look = |n: u32| {
            let look = new("SurfaceAppearance", ["One", "Two"][usize::from(n > 0)]);
            let look = look.with_property("ColorMapContent", uri(maps[n as usize]));
            look.with_property("TexturePackContent", uri(80 + n))
        };
        place(vec![new("Workspace", "Workspace").with_children([look(0), look(1)])])
    };
    let [base, edited, a, b] =
        ["base.rbxl", "edited.rbxl", "ta.rbxl", "tb.rbxl"].map(|n| project.0.join(n));
    store(&looks([70, 71]), &base);
    store(&looks([70, 72]), &edited);
    answer(&mut project.kit("tidy", &[&base, &edited, &a, &b])).unwrap();
    assert_eq!([maps(&a), maps(&b)], ["One C70 T80, Two C71 T81", "One C70 T80, Two C72"]);
    assert_eq!(answer(&mut project.kit("left", &[&b, &edited])).unwrap().to_string(), "[]");

    // Nothing edited: the same place. Somebody changed the note, or copied it to a part: nothing may be saved.
    answer(&mut project.kit("put_back", &[&quiet, &quiet, &back])).unwrap();
    let lines = answer(&mut project.kit("diff", &[&mine, &back])).unwrap();
    let lines = texts(&lines);
    assert!(lines.len() == 1 && lines[0].starts_with("Workspace.Known: TexturePack"), "{lines:?}");
    for (item, text, words) in
        [("Plain", "{", "was changed"), ("Block", "{}", "take that attribute away")]
    {
        let mut dom = load(&quiet);
        dom.insert(find(&dom, "Workspace"), part("Block", 1.0));
        let bad = Attributes::new().with(NOTE, text.to_owned());
        set(&mut dom, &format!("Workspace.{item}"), "Attributes", bad);
        store(&dom, &saved);
        has(&answer(&mut project.kit("put_back", &[&saved, &quiet, &back])).unwrap_err(), &[words]);
    }
    // A copy made for Studio is no place to begin with.
    has(
        &answer(&mut project.kit("quiet", &[&quiet, &back, &packs])).unwrap_err(),
        &["take the place itself"],
    );
    store(&place(vec![new("Workspace", "Workspace")]), &mine);
    let none = project.0.join("none.rbxl");
    assert_eq!(answer(&mut project.kit("quiet", &[&mine, &none, &packs])).unwrap(), 0);
    assert!(!none.exists());
}

/// What is folded away must say so: red when a script, a value or a text is only counted while there is room, or vanishes when
/// there is none; and when the name of a script leads out of the folder.
#[test]
fn a_tree_hides_no_script_and_no_value() {
    let project = Project::new("tree");
    let coin = |n: i64, worth: i64| {
        let worth = new("IntValue", "Worth").with_property("Value", worth);
        new("Folder", &format!("Coin{n}")).with_child(worth)
    };
    let script = |name: &str, source: &str| new("Script", name).with_property("Source", source);
    let door = part("Door", 1.0);
    let mut inside: Vec<_> = (1..=60).map(|n| part(&format!("Block{n}"), 1.0)).collect();
    inside.extend([coin(1, 5), coin(2, 5), coin(3, 7), coin(4, 5), coin(5, 5), coin(6, 5)]);
    inside.push(new("ObjectValue", "Link").with_property("Value", door.referent()));
    inside.push(door.with_property("Attributes", Attributes::new().with("Open", true)));
    inside.push(new("Model", "House").with_child(part("Wall", 1.0)).with_child(part("Wall", 2.0)));
    let main = script("Main", "a()\nb()").with_property("Disabled", true);
    let deep =
        new("Folder", "Deep").with_children([main, script("main", "c()"), script("..", "d()")]);
    let buy = new("TextButton", "Buy").with_property("Text", "Buy 50");
    let shop = new("ScreenGui", "Shop").with_child(buy.with_property("Visible", false));
    let service = |class: &str, all: Vec<InstanceBuilder>| new(class, class).with_children(all);
    let file = project.0.join("tree.rbxl");
    let all = [("StarterGui", vec![shop]), ("Workspace", inside), ("ServerStorage", vec![deep])];
    store(&place(all.map(|(class, all)| service(class, all)).into()), &file);
    let dir = project.0.join("out");
    fs::create_dir(&dir).unwrap();
    let ask =
        |room: &str| answer(&mut project.kit("tree", &[&file, &dir, Path::new(room)])).unwrap();
    let text = ask("6000").as_str().unwrap().to_owned();
    let wanted = "\
Workspace
  Block1 to Block60: 60 Part
  Coin1, Coin2, Coin4 to Coin6: 5 Folder
    Worth IntValue = 5
  Coin3 Folder
    Worth IntValue = 7
  Link ObjectValue = Workspace.Door
  Door Part [Open = true]
  House Model
    Wall x2: 2 Part
StarterGui
  Shop ScreenGui
    Buy TextButton \"Buy 50\" (hidden)
ServerStorage
  Deep Folder
    Main Script, 2 lines (off)
    main Script, 1 lines
    .. Script, 1 lines
";
    assert!(text.starts_with(wanted), "{text}");
    has(
        &text,
        &["\n3 scripts, 4 lines: ", "--- code/ServerStorage/Deep/Main.server.luau\na()\nb()"],
    );
    let code = dir.join("code/ServerStorage/Deep");
    for (name, source) in [("Main", "a()\nb()"), ("main.server~", "c()"), ("_", "d()")] {
        let name =
            if name.contains('~') { format!("{name}.luau") } else { format!("{name}.server.luau") };
        assert_eq!(fs::read_to_string(code.join(name)).unwrap(), source);
    }
    let whole = fs::read_to_string(dir.join("tree.txt")).unwrap();
    has(&whole, &["\nWorkspace.Block7 Part at [", "\nWorkspace.Coin3.Worth IntValue = 7\n"]);
    let short = ask("500");
    has(short.as_str().unwrap(), &["6 IntValue", "3 Script", "TextButton", "/tree.txt"]);

    let hub = Hub::over(&project);
    has(&hub.job("--@ tree"), &["1 OK", "code/ReplicatedStorage/A.luau"]);
    has(&hub.job("--@ tree\n--@ shot"), &["BAD", "stands alone"]);
}

#[test]
fn a_bad_file_ends_in_one_sentence() {
    let project = Project::new("bad");
    let good = fs::read(project.edited(|_| {})).unwrap();
    let mut huge = good.clone();
    huge[40..44].copy_from_slice(&0xF000_0000u32.to_le_bytes()); // the reader asks for 4 GB (F118)
    let xml = b"\xEF\xBB\xBF <roblox version=\"4\"></roblox>";
    let table: [(&str, &[u8], &str); 9] = [
        ("good.rbxl", &good, ""),
        ("good.rbxlx", xml, ""),
        ("x.rbxlx", &good, "is binary: its name must end in .rbxl"),
        ("x.rbxl", xml, "holds XML"),
        ("x.rbxl", b"", "is empty"),
        ("x.rbxl", b"PK\x03\x04", ".rbx archive"),
        ("x.rbxl", b"<html>", "no Roblox file"),
        ("x.rbxl", &good[..good.len() / 2], "is damaged"),
        // Only Windows holds the child to 3 GB. On Linux it gets the memory, and falls over what it reads.
        ("x.rbxl", &huge, if cfg!(windows) { "takes more than 3 GB" } else { "reader crash" }),
    ];
    for (name, bytes, wanted) in table {
        let path = project.0.join(name);
        fs::write(&path, bytes).unwrap();
        // `read` is such a child itself. A pull asks one, and some of these kill it.
        let error = match name {
            "x.rbxl" => project.pull(&path).err(),
            _ => answer(&mut project.kit("read", &[&path])).err(),
        };
        let error = error.unwrap_or_default();
        assert_eq!(error.is_empty(), wanted.is_empty(), "{name}: {error}");
        has(&error, &[wanted]);
    }
}

#[test]
#[ignore = "prints times"]
fn times() {
    let project = Project::new("times");
    let [x, y, out, job] = ["a.rbxl", "b.rbxl", "c.rbxl", "job"].map(|n| project.0.join(n));
    let town = |moved: usize| {
        let house = |n: usize| part(&format!("P{}", n % 50), (n + usize::from(n < moved)) as f32);
        let houses = |s: usize| (0..199).map(move |n| house(s * 200 + n));
        let streets = (0..100).map(|s| new("Model", "Street").with_children(houses(s)));
        place(vec![new("Workspace", "Workspace").with_children(streets)])
    };
    store(&town(0), &x);
    store(&town(1), &y);
    let text = "local x = 1\n".repeat(100);
    (0..200).for_each(|n| project.write(&format!("src/shared/Many/M{n}.luau"), &text));
    let edited = project.edited(|d| {
        write(d, "ReplicatedStorage.Many.M7", "return 'new'\n");
        write(d, "ReplicatedStorage.Many.M8", "return 'new'\n");
    });
    let time = |what: &str, mut run: Command| {
        let start = Instant::now();
        answer(&mut run).unwrap();
        println!("{what}: {:?}", start.elapsed());
    };
    for n in 0..3 {
        time("read 20,000 items", project.kit("read", &[&x]));
        time("diff of 20,000 and 20,000", project.kit("diff", &[&x, &y]));
        project.write("src/shared/A.luau", &format!("return {n}\n"));
        thread::sleep(Duration::from_millis(100));
        time("build 200 files", project.build(&out));
        time("the same again", project.build(&out));
        time("pull 2 of 200 files", project.kit("pull", &[&project.path(""), &edited, &job]));
    }
}
