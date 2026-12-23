//! `place.rs` and `pull.rs` from the outside, through `kit _file`: small projects, places Rojo 7.7.1
//! makes of them, and edits as a hand in Studio would leave them. No Studio is needed.
//! `cargo test --release -- --ignored --nocapture` prints the times that stand in the two files.

use rbx_dom_weak::types::{Attributes, CFrame, Matrix3, Ref, Tags, Variant, Vector3};
use rbx_dom_weak::{InstanceBuilder, WeakDom, ustr};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

type Files = BTreeMap<String, Vec<u8>>;

fn kit(args: &[&Path]) -> Result<Value, String> {
    let run = Command::new(env!("CARGO_BIN_EXE_kit"))
        .arg("_file")
        .args(args)
        .output()
        .unwrap();
    let answer: Value = serde_json::from_slice(&run.stdout).expect("one JSON line");
    match answer["error"].as_str() {
        Some(error) => Err(error.to_owned()),
        None => Ok(answer["ok"].clone()),
    }
}

fn texts(list: &Value) -> Vec<&str> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect()
}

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
        *all.find(|c| dom.get_by_ref(**c).unwrap().name == name)
            .unwrap_or_else(|| panic!("no {path}"))
    })
}

fn set(dom: &mut WeakDom, path: &str, name: &str, value: impl Into<Variant>) {
    let r = find(dom, path);
    dom.get_by_ref_mut(r)
        .unwrap()
        .properties
        .insert(ustr(name), value.into());
}

fn part(name: &str, y: f32) -> InstanceBuilder {
    let at = CFrame::new(Vector3::new(0.0, y, 0.0), Matrix3::identity());
    InstanceBuilder::new("Part")
        .with_name(name)
        .with_property("CFrame", at)
}

fn module(name: &str) -> InstanceBuilder {
    InstanceBuilder::new("ModuleScript")
        .with_name(name)
        .with_property("Source", "return 42\n".to_owned())
}

/// A project folder in a folder of its own, which goes away with it.
struct Project {
    top: PathBuf,
    jobs: std::cell::Cell<u32>,
}

const PROJECT: &str = r#"{
  // the owner's own note, "quoted" and with { brackets
  "name": "small",
  "tree": {
    "$className": "DataModel",
    "Workspace": {
      "$properties": { "Gravity": 100.45, "FallenPartsDestroyHeight": -500 },
      "Lamp": { "$className": "Part", "$properties": { "Transparency": 0.45,   "Size": [1, 2.1, 3], "Anchored": false } },
      "Maps": { "$path": "maps" },
    },
    "ReplicatedStorage": { "$path": "src/shared" }, /* two */
    "ServerScriptService": { "$path": "../outside" },
    "StarterGui": {}
  }
}
"#;

impl Drop for Project {
    fn drop(&mut self) {
        _ = fs::remove_dir_all(&self.top);
    }
}

impl Project {
    fn new(name: &str) -> Project {
        let top = std::env::temp_dir().join(format!("kit-test-{}-{name}", std::process::id()));
        _ = fs::remove_dir_all(&top);
        let project = Project {
            top,
            jobs: 0.into(),
        };
        project.write("small/default.project.json", PROJECT);
        project.write(
            "small/src/shared/A.luau",
            "local a = 1\nlocal b = 2\nreturn a + b\n",
        );
        project.write(
            "small/src/shared/Windows.luau",
            "local a = 1\r\nreturn a\r\n",
        );
        project.write("small/src/shared/Box/init.luau", "return {}\n");
        project.write("small/src/shared/Box/Inner.luau", "return 'inner'\n");
        project.write("small/src/shared/Tools/Saw.luau", "return 'saw'\n");
        project.write("small/src/shared/Tools/Axe.luau", "return 'axe'\n");
        project.write("small/src/shared/data.json", "{ \"a\": 1 }\n");
        project.write("small/src/shared/Tagged.luau", "return 1\n");
        project.write(
            "small/src/shared/Tagged.meta.json",
            "{\n    \"properties\": {   \"Tags\": [\"x\"] }\n}",
        );
        project.write(
            "small/src/shared/Bang.model.json",
            "{\"ClassName\": \"Sound\", \"Properties\": {\"Volume\": 0.7, \"Looped\": true}}",
        );
        project.write(
            "small/src/shared/Kit/default.project.json",
            "{\"name\": \"Kit\", \"tree\": {\"$path\": \"code\"}}",
        );
        project.write("small/src/shared/Kit/code/K.luau", "return 'k'\n");
        project.write("small/src/shared/picture.png", "no picture");
        project.write("small/node_modules/big.bin", "not of the project");
        project.write("small/.git/config", "not of the project");
        project.write("outside/Main.server.luau", "print('main')\n");
        fs::create_dir_all(project.top.join("small/src/shared/Empty")).unwrap();
        let map = InstanceBuilder::new("Model").with_name("Map");
        let map = map
            .with_child(part("Step", 1.0))
            .with_child(part("Step", 2.0));
        let map = WeakDom::new(
            InstanceBuilder::new("DataModel").with_child(map.with_child(part("Roof", 9.0))),
        );
        fs::create_dir(project.top.join("small/maps")).unwrap();
        store(&map, &project.top.join("small/maps/Map.rbxm"));
        project
    }

    fn write(&self, file: &str, text: &str) {
        let path = self.top.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn folder(&self) -> PathBuf {
        self.top.join("small")
    }

    /// Builds it, lets `hand` edit the place, and answers where the edited place is.
    fn edited(&self, hand: impl FnOnce(&mut WeakDom)) -> PathBuf {
        let place = self.top.join("place.rbxl");
        kit(&["build".as_ref(), &self.folder(), &place]).unwrap();
        let mut dom = load(&place);
        hand(&mut dom);
        store(&dom, &place);
        place
    }

    fn job(&self) -> PathBuf {
        self.jobs.set(self.jobs.get() + 1);
        let job = self.top.join(format!("job{}", self.jobs.get()));
        fs::create_dir_all(&job).unwrap();
        job
    }

    fn pull(&self, op: &str, place: &Path) -> Result<Value, String> {
        kit(&[op.as_ref(), &self.folder(), place, &self.job()])
    }

    fn files(&self) -> Files {
        fn walk(dir: &Path, top: &Path, all: &mut Files) {
            for entry in fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                let name = path
                    .strip_prefix(top)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                if name.starts_with("job") || name == "place.rbxl" {
                } else if path.is_dir() {
                    all.insert(name + "/", vec![]);
                    walk(&path, top, all);
                } else {
                    all.insert(name, fs::read(&path).unwrap());
                }
            }
        }
        let mut all = Files::new();
        walk(&self.top, &self.top, &mut all);
        all
    }

    fn text(&self, file: &str) -> String {
        fs::read_to_string(self.top.join(file)).unwrap()
    }
}

/// One edit: exactly `files` change, every other file and folder stays byte for byte, `left` is named,
/// a dry pull touches nothing and a second pull neither.
fn check(
    name: &str,
    hand: impl FnOnce(&mut WeakDom),
    files: &[&str],
    left: &[&str],
    folders: &[&str],
) -> Project {
    let project = Project::new(name);
    let before = project.files();
    let place = project.edited(hand);
    let dry = project.pull("pull-dry", &place).unwrap();
    assert_eq!(project.files(), before, "a dry pull wrote something");
    let done = project.pull("pull", &place).unwrap();
    assert_eq!(dry, done);
    assert_eq!(texts(&done["files"]), files, "{done:#}");
    let named = texts(&done["left"]);
    assert_eq!(named.len(), left.len(), "{done:#}");
    named
        .iter()
        .zip(left)
        .for_each(|(named, left)| assert!(named.starts_with(left), "{named}"));
    let after = project.files();
    for path in before.keys().chain(after.keys()) {
        let told = files.iter().any(|f| f.ends_with(&format!(" {path}")))
            || folders.contains(&path.as_str());
        assert_eq!(before.get(path) != after.get(path), told, "{path}");
    }
    let again = project.pull("pull", &place).unwrap();
    assert_eq!(texts(&again["files"]), [""; 0]);
    assert_eq!(again["left"], done["left"]);
    assert_eq!(project.files(), after);
    project
}

#[test]
fn nothing_edited() {
    check("nothing", |_| {}, &[], &[], &[]);
}

#[test]
fn script_text() {
    let hand = |dom: &mut WeakDom| {
        set(
            dom,
            "ReplicatedStorage.A",
            "Source",
            "local a = 1\nlocal b = 3\nreturn a + b\n".to_owned(),
        );
        set(
            dom,
            "ReplicatedStorage.Windows",
            "Source",
            "local a = 5\nreturn a\n".to_owned(),
        );
        set(
            dom,
            "ServerScriptService.Main",
            "Source",
            "print('new')\n".to_owned(),
        );
        set(
            dom,
            "ReplicatedStorage.Kit.K",
            "Source",
            "return 'new'\n".to_owned(),
        );
    };
    let files = [
        "changed outside/Main.server.luau",
        "changed small/src/shared/A.luau",
        "changed small/src/shared/Kit/code/K.luau",
        "changed small/src/shared/Windows.luau",
    ];
    let project = check("text", hand, &files, &[], &[]);
    assert_eq!(
        project.text("small/src/shared/Windows.luau"),
        "local a = 5\r\nreturn a\r\n"
    );
}

#[test]
fn deleted_new_renamed_and_moved_scripts() {
    let hand = |dom: &mut WeakDom| {
        dom.destroy(find(dom, "ReplicatedStorage.A"));
        dom.insert(find(dom, "ReplicatedStorage.Tools"), module("NewByHand"));
        let saw = find(dom, "ReplicatedStorage.Tools.Saw");
        dom.get_by_ref_mut(saw).unwrap().name = "Drill".into();
        dom.transfer_within(
            find(dom, "ReplicatedStorage.Tools.Axe"),
            find(dom, "ServerScriptService"),
        );
    };
    let files = [
        "gone small/src/shared/A.luau",
        "gone small/src/shared/Tools/Axe.luau",
        "gone small/src/shared/Tools/Saw.luau",
        "new outside/Axe.luau",
        "new small/src/shared/Tools/Drill.luau",
        "new small/src/shared/Tools/NewByHand.luau",
    ];
    let project = check("moves", hand, &files, &[], &[]);
    assert_eq!(project.text("outside/Axe.luau"), "return 'axe'\n");
    assert_eq!(
        project.text("job2/old/small/src/shared/A.luau"),
        "local a = 1\nlocal b = 2\nreturn a + b\n"
    );
}

#[test]
fn a_folder_goes_and_a_script_file_cannot_hold_a_child() {
    let hand = |dom: &mut WeakDom| {
        dom.insert(find(dom, "ReplicatedStorage.A"), module("Child"));
        dom.insert(find(dom, "ReplicatedStorage.Box"), module("New"));
        dom.destroy(find(dom, "ReplicatedStorage.Tools"));
        dom.destroy(find(dom, "ReplicatedStorage.Empty"));
    };
    let files = [
        "gone small/src/shared/Tools/Axe.luau",
        "gone small/src/shared/Tools/Saw.luau",
        "new small/src/shared/Box/New.luau",
    ];
    // Rojo keeps a script that is one file as one file and drops the child without a word.
    let left = ["ReplicatedStorage.A.Child: new ModuleScript"];
    check(
        "folders",
        hand,
        &files,
        &left,
        &["small/src/shared/Empty/", "small/src/shared/Tools/"],
    );
}

#[test]
fn values_in_the_project_file() {
    let hand = |dom: &mut WeakDom| {
        set(dom, "Workspace.Lamp", "Transparency", 0.6f32);
        set(dom, "Workspace.Lamp", "Reflectance", 0.3f32);
        set(
            dom,
            "Workspace",
            "Attributes",
            Attributes::new().with("HandNote", "hi".to_owned()),
        );
    };
    let project = check(
        "values",
        hand,
        &["changed small/default.project.json"],
        &[],
        &[],
    );
    let wanted = PROJECT.replace("\"Transparency\": 0.45", "\"Transparency\": 0.6");
    let wanted = wanted.replace(
        "\"Anchored\": false",
        "\"Anchored\": false, \"Reflectance\": 0.3",
    );
    let text = project.text("small/default.project.json");
    let (note, rest) = text
        .split_once("\"HandNote\"")
        .expect("the attribute is there");
    assert!(
        rest.starts_with(": {\"String\":\"hi\"}") || rest.starts_with(":\"hi\""),
        "{text}"
    );
    let cut = note.rfind(',').unwrap();
    let rest = &rest[rest
        .find("}\n    },")
        .map_or_else(|| rest.find('}').unwrap() + 1, |n| n + 1)..];
    let text = format!("{}{}", &text[..cut], rest);
    let squeeze = |t: &str| t.replace([',', ' ', '\n'], "");
    assert_eq!(squeeze(&text), squeeze(&wanted), "{text}");
}

#[test]
fn values_in_meta_and_model_files() {
    let hand = |dom: &mut WeakDom| {
        let tags = Tags::from(vec!["x".to_owned(), "Hot".to_owned()]);
        set(dom, "ReplicatedStorage.Tagged", "Tags", tags);
        set(dom, "ReplicatedStorage.Bang", "Volume", 0.9f32);
    };
    let files = [
        "changed small/src/shared/Bang.model.json",
        "changed small/src/shared/Tagged.meta.json",
    ];
    let project = check("meta", hand, &files, &[], &[]);
    let model = "{\"ClassName\": \"Sound\", \"Properties\": {\"Volume\": 0.9, \"Looped\": true}}";
    assert_eq!(project.text("small/src/shared/Bang.model.json"), model);
}

#[test]
fn one_of_two_namesakes_in_a_model_file() {
    let hand = |dom: &mut WeakDom| {
        let map = dom.get_by_ref(find(dom, "Workspace.Maps.Map")).unwrap();
        let second = map.children()[1];
        let at = CFrame::new(Vector3::new(0.0, 5.0, 0.0), Matrix3::identity());
        dom.get_by_ref_mut(second)
            .unwrap()
            .properties
            .insert(ustr("CFrame"), at.into());
    };
    let project = check("model", hand, &["changed small/maps/Map.rbxm"], &[], &[]);
    let map = load(&project.top.join("small/maps/Map.rbxm"));
    let steps = map
        .descendants()
        .filter(|i| i.name == "Step")
        .map(|i| &i.properties[&ustr("CFrame")]);
    let heights: Vec<f32> = steps
        .map(|v| {
            if let Variant::CFrame(c) = v {
                c.position.y
            } else {
                0.0
            }
        })
        .collect();
    assert_eq!(heights, [1.0, 5.0]);
}

/// The guard of this whole file: without the naming of what is left this one turns red.
#[test]
fn what_has_no_home_is_named() {
    let hand = |dom: &mut WeakDom| {
        let made = InstanceBuilder::new("Model")
            .with_name("HandMade")
            .with_child(part("Step", 1.0));
        dom.insert(find(dom, "Workspace"), made);
        let water = InstanceBuilder::new("Terrain").with_name("Terrain");
        dom.insert(
            find(dom, "Workspace"),
            water.with_property("WaterWaveSize", 0.4f32),
        );
        let light = InstanceBuilder::new("Lighting").with_property("ClockTime", 3.25f32);
        dom.insert(dom.root_ref(), light);
        let reds = InstanceBuilder::new("Team").with_name("Reds");
        dom.insert(
            dom.root_ref(),
            InstanceBuilder::new("Teams").with_child(reds),
        );
        set(
            dom,
            "ReplicatedStorage.A",
            "Source",
            "return 1\n".to_owned(),
        );
    };
    let left = [
        "Lighting: new ClockTime 3.25",
        "Teams.Reds: new Team",
        "Workspace.HandMade: new Model, 1 items inside",
        "Workspace.Terrain: new WaterWaveSize 0.4",
    ];
    check(
        "homeless",
        hand,
        &["changed small/src/shared/A.luau"],
        &left,
        &[],
    );
}

#[test]
fn a_data_file_cannot_go_back_and_is_named() {
    let hand = |dom: &mut WeakDom| {
        set(
            dom,
            "ReplicatedStorage.data",
            "Source",
            "return {a = 2}".to_owned(),
        );
    };
    check(
        "data",
        hand,
        &[],
        &["ReplicatedStorage.data: Source 3 lines changed"],
        &[],
    );
}

#[test]
fn what_studio_adds_by_itself_is_no_edit() {
    let hand = |dom: &mut WeakDom| {
        let camera = dom.insert(find(dom, "Workspace"), InstanceBuilder::new("Camera"));
        set(dom, "Workspace", "CurrentCamera", camera);
        set(dom, "Workspace.Lamp", "ScriptGuid", "{1}".to_owned());
        set(dom, "ReplicatedStorage.A", "ScriptGuid", "{2}".to_owned());
        set(dom, "Workspace.Maps.Map", "NeedsPivotMigration", false);
        set(dom, "Workspace.Lamp", "Reflectance", 0.0f32);
        set(dom, "StarterGui", "NewerThanOurList", false);
        set(
            dom,
            "Workspace.Lamp",
            "Attributes",
            Attributes::new().with("RBX_Note", 1.0),
        );
        dom.insert(find(dom, "Workspace"), InstanceBuilder::new("Terrain"));
        dom.insert(dom.root_ref(), InstanceBuilder::new("Teams"));
        let player = InstanceBuilder::new("StarterPlayer");
        let player = player.with_child(InstanceBuilder::new("StarterPlayerScripts"));
        dom.insert(dom.root_ref(), player);
        let stamp = InstanceBuilder::new("StringValue").with_name("InsertionHash");
        dom.insert(
            dom.root_ref(),
            InstanceBuilder::new("InsertService").with_child(stamp),
        );
    };
    check("noise", hand, &[], &[], &[]);
}

/// `false` for a property our class list lacks is what Studio writes by itself, but not if the
/// project says `true`: then somebody switched it off.
#[test]
fn an_unknown_property_switched_off() {
    let project = Project::new("off");
    let on = r#""StarterGui": {"$properties": {"NewerThanOurList": {"Bool": true}}},
        "Lighting": {"$properties": {"Brightness": 3}}"#;
    let text = PROJECT.replace(r#""StarterGui": {}"#, on);
    project.write("small/default.project.json", &text);
    let hand = |dom: &mut WeakDom| {
        set(dom, "StarterGui", "NewerThanOurList", false);
        set(dom, "ReplicatedStorage", "NewerToo", false);
        set(dom, "Lighting", "Brightness", 1.0f32); // what Studio writes if nobody says anything
    };
    let place = project.edited(hand);
    let done = project.pull("pull", &place).unwrap();
    assert_eq!(
        texts(&done["files"]),
        ["changed small/default.project.json"]
    );
    let after = project.text("small/default.project.json");
    assert!(
        after.contains("NewerThanOurList") && !after.contains("true"),
        "{after}"
    );
    assert!(after.contains("\"Brightness\": 1"), "{after}");
    let notes = texts(&done["notes"]).join("; ");
    assert!(notes.contains("ReplicatedStorage.NewerToo"), "{notes}");
}

#[test]
fn what_rojo_cannot_do_touches_nothing() {
    let project = Project::new("refused");
    let before = project.files();
    let place = project.edited(|dom| dom.destroy(find(dom, "Workspace.Lamp")));
    let error = project.pull("pull", &place).unwrap_err();
    assert!(
        error.contains("no file was touched") && error.contains("Lamp"),
        "{error}"
    );
    // Rojo itself would put all of `Tools` into one Tools.rbxm and delete its scripts.
    let place =
        project.edited(|dom| _ = dom.insert(find(dom, "ReplicatedStorage.Tools"), module("Saw")));
    let error = project.pull("pull", &place).unwrap_err();
    assert!(error.contains("share a name"), "{error}");
    assert_eq!(project.files(), before);
}

#[test]
fn a_build_tells_what_is_wrong() {
    let project = Project::new("build");
    let place = project.top.join("place.rbxl");
    let lamp = PROJECT.replace("\"Transparency\": 0.45", "\"Position\": [1, 2, 3]");
    project.write("small/default.project.json", &lamp);
    let notes = kit(&["build".as_ref(), &project.folder(), &place]).unwrap();
    assert!(
        texts(&notes)[0].contains("tree.Workspace.Lamp: Rojo loses `Position`"),
        "{notes}"
    );
    project.write(
        "small/default.project.json",
        &PROJECT.replace("src/shared", "src/nowhere"),
    );
    let notes = kit(&["build".as_ref(), &project.folder(), &place]).unwrap();
    assert!(
        texts(&notes)[0].contains("there is no") && texts(&notes)[0].ends_with("nowhere"),
        "{notes}"
    );
    project.write(
        "small/default.project.json",
        &PROJECT.replace("DataModel", "Nonsense"),
    );
    project.write("small/src/shared/Bang.model.json", "{");
    let error = kit(&["build".as_ref(), &project.folder(), &place]).unwrap_err();
    assert!(
        error.starts_with("Rojo: ") && error.contains("Bang.model.json"),
        "{error}"
    );
}

#[test]
fn ignored_files_are_not_copied() {
    let project = Project::new("globs");
    let globs = r#""globIgnorePaths": ["**/*.spec.luau", "!**/keep.spec.luau", "src/shared/big/**"], "tree""#;
    project.write(
        "small/default.project.json",
        &PROJECT.replacen("\"tree\"", globs, 1),
    );
    for file in [
        "Tools/a.spec.luau",
        "Tools/keep.spec.luau",
        "big/deep/film.luau",
    ] {
        project.write(&format!("small/src/shared/{file}"), "return 1\n");
    }
    let place = project.edited(|dom| dom.destroy(find(dom, "ReplicatedStorage.Tools.Axe")));
    let done = project.pull("pull", &place).unwrap();
    assert_eq!(
        texts(&done["files"]),
        ["gone small/src/shared/Tools/Axe.luau"]
    );
    assert_eq!(texts(&done["left"]), [""; 0]);
    let copied = |file: &str| {
        project
            .top
            .join("job1/clean/small/src/shared")
            .join(file)
            .exists()
    };
    assert!(copied("Tools/keep.spec.luau") && !copied("Tools/a.spec.luau"));
    assert!(copied("big") && !copied("big/deep"));
}

/// The first two bytes of a size are enough to make the reader ask for 4 GB (F118).
#[test]
fn a_place_that_kills_the_reader() {
    let project = Project::new("huge");
    let before = project.files();
    let place = project.edited(|_| {});
    let mut bytes = fs::read(&place).unwrap();
    bytes[40..44].copy_from_slice(&0xF000_0000u32.to_le_bytes());
    fs::write(&place, bytes).unwrap();
    let error = project.pull("pull", &place).unwrap_err();
    assert!(
        error.contains("place.rbxl") && error.contains("takes more than 1.5 GB"),
        "{error}"
    );
    assert_eq!(project.files(), before);
}

/// Killed between two moves: each file is whole, old or new, and the next pull ends the work.
#[test]
fn killed_between_two_moves() {
    let project = Project::new("killed");
    let count = 400;
    let file = |n: usize| format!("small/src/shared/Many/M{n}.luau");
    (0..count).for_each(|n| project.write(&file(n), "return 'old'\n"));
    let place = project.edited(|dom| {
        for n in 0..count {
            set(
                dom,
                &format!("ReplicatedStorage.Many.M{n}"),
                "Source",
                "return 'new'\n".to_owned(),
            );
        }
    });
    let mut halves = 0;
    for _ in 0..20 {
        (0..count).for_each(|n| project.write(&file(n), "return 'old'\n"));
        let mut run = Command::new(env!("CARGO_BIN_EXE_kit"));
        let run = run
            .args(["_file", "pull"])
            .args([&project.folder(), &place, &project.job()]);
        let mut run = run.stdout(std::process::Stdio::null()).spawn().unwrap();
        // Files move sorted by name: M0 is the first one.
        while project.text(&file(0)) == "return 'old'\n" && run.try_wait().unwrap().is_none() {}
        run.kill().unwrap();
        run.wait().unwrap();
        let new = (0..count)
            .filter(|n| project.text(&file(*n)) == "return 'new'\n")
            .count();
        let old = (0..count)
            .filter(|n| project.text(&file(*n)) == "return 'old'\n")
            .count();
        assert_eq!(new + old, count, "a file is neither old nor new");
        halves += (new < count) as usize;
        if halves > 0 {
            break;
        }
    }
    assert!(halves > 0, "never hit the middle");
    let done = project.pull("pull", &place).unwrap();
    assert!(!texts(&done["files"]).is_empty() && texts(&done["left"]).is_empty());
    assert!((0..count).all(|n| project.text(&file(n)) == "return 'new'\n"));
    assert!(!project.folder().join(".kit-new").exists());
}

/// Somebody saves a file while the pull works: their text stays and nothing else is touched.
#[test]
fn a_file_changed_during_the_pull() {
    let project = Project::new("race");
    let place = project.edited(|dom| {
        set(
            dom,
            "ReplicatedStorage.A",
            "Source",
            "return 'studio'\n".to_owned(),
        );
        set(
            dom,
            "ServerScriptService.Main",
            "Source",
            "print('studio')\n".to_owned(),
        );
    });
    let job = project.job();
    let mut run = Command::new(env!("CARGO_BIN_EXE_kit"));
    let run = run
        .args(["_file", "pull"])
        .args([&project.folder(), &place, &job]);
    let run = run.stdout(std::process::Stdio::piped()).spawn().unwrap();
    while !job.join("base.rbxl").exists() {}
    project.write("small/src/shared/A.luau", "return 'somebody'\n");
    let before = project.files();
    // A second pull has to wait for the first one's end.
    let second = project.pull("pull", &place).unwrap_err();
    assert!(second.contains("another pull"), "{second}");
    let answer = String::from_utf8(run.wait_with_output().unwrap().stdout).unwrap();
    assert!(
        answer.contains("somebody just changed small/src/shared/A.luau"),
        "{answer}"
    );
    assert_eq!(project.files(), before);
}

// ---- diff, facts, damaged files

fn sides(name: &str, a: InstanceBuilder, b: InstanceBuilder) -> Vec<String> {
    let project = Project::new(name);
    let [x, y] = ["a.rbxl", "b.rbxl"].map(|n| project.top.join(n));
    let place =
        |space: InstanceBuilder| WeakDom::new(InstanceBuilder::new("DataModel").with_child(space));
    store(&place(a), &x);
    store(&place(b), &y);
    let answer = kit(&["diff".as_ref(), &x, &y]).unwrap();
    texts(&answer).into_iter().map(str::to_owned).collect()
}

#[test]
fn diff_on_names_that_repeat_and_hold_dots() {
    let space =
        |parts: Vec<InstanceBuilder>| InstanceBuilder::new("Workspace").with_children(parts);
    let old = space(vec![
        part("P", 1.0),
        part("P", 2.0),
        part("P", 3.0),
        part("a.b", 4.0),
        part("Name", 7.0),
    ]);
    let glass = part("P", 3.0).with_property("Transparency", 0.5f32);
    let stone =
        part("a.b", 4.0).with_property("Material", rbx_dom_weak::types::Enum::from_u32(288));
    // The first P is gone, the third is glass, all stand in another order.
    let new = space(vec![part("Other", 7.0), stone, glass, part("P", 2.0)]);
    let wanted = [
        "Workspace.Other: renamed, was \"Name\"",
        "Workspace.P[1]: Transparency 0.0 -> 0.5",
        "Workspace.P[1]: gone Part, 0 items inside",
        "Workspace[\"a.b\"]: Material Plastic -> Neon",
    ];
    assert_eq!(sides("names", old, new), wanted);
}

#[test]
fn diff_sees_links_nan_and_scripts() {
    let space = |to: usize, source: &str| {
        let parts = [part("X", 1.0), part("Y", 2.0)];
        let link = parts[to].referent();
        let weld = InstanceBuilder::new("WeldConstraint")
            .with_name("W")
            .with_property("Part0Internal", link);
        let script = module("S").with_property("Source", source.to_owned());
        let nan = InstanceBuilder::new("NumberValue")
            .with_name("N")
            .with_property("Value", f64::NAN);
        InstanceBuilder::new("Workspace")
            .with_children(parts)
            .with_children([weld, script, nan])
    };
    let lines = sides("links", space(0, "a\nb\nc\nd"), space(1, "a\nB\nc\nD"));
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(
        lines[0],
        "Workspace.S: Source 2 lines changed, first line 2: B"
    );
    assert!(
        lines[1].starts_with("Workspace.W: Part0")
            && lines[1].ends_with("Workspace.X -> Workspace.Y")
    );
}

#[test]
fn bad_files_end_in_one_sentence() {
    let project = Project::new("bad");
    let good = fs::read(project.edited(|_| {})).unwrap();
    let ask = |name: &str, bytes: &[u8]| {
        let path = project.top.join(name);
        fs::write(&path, bytes).unwrap();
        kit(&["facts".as_ref(), &path])
    };
    assert_eq!(ask("good.rbxl", &good).unwrap()["HttpEnabled"], false);
    assert!(
        ask("x.rbxlx", &good)
            .unwrap_err()
            .contains("is binary: its name must end in .rbxl")
    );
    assert!(
        ask("x.rbxl", b"\xEF\xBB\xBF <roblox version=\"4\"></roblox>")
            .unwrap_err()
            .contains("holds XML")
    );
    assert!(ask("ok.rbxlx", b"\xEF\xBB\xBF <roblox version=\"4\"></roblox>").is_ok());
    assert!(ask("x.rbxl", b"").unwrap_err().contains("is empty"));
    assert!(
        ask("x.rbxl", b"PK\x03\x04")
            .unwrap_err()
            .contains(".rbx archive")
    );
    assert!(
        ask("x.rbxl", b"<html>")
            .unwrap_err()
            .contains("no Roblox file")
    );
    assert!(
        ask("x.rbxl", &good[..good.len() / 2])
            .unwrap_err()
            .contains("is damaged")
    );
}

/// The times that stand in the first lines of the two files.
#[test]
#[ignore]
fn times() {
    let project = Project::new("times");
    let [x, y] = ["a.rbxl", "b.rbxl"].map(|n| project.top.join(n));
    let town = |moved: usize| {
        let street = |s: usize| {
            let house = move |n: usize| {
                part(
                    &format!("P{}", n % 50),
                    (s * 200 + n + usize::from(n < moved)) as f32,
                )
            };
            InstanceBuilder::new("Model")
                .with_name("Street")
                .with_children((0..199).map(house))
        };
        let space = InstanceBuilder::new("Workspace").with_children((0..100).map(street));
        WeakDom::new(InstanceBuilder::new("DataModel").with_child(space))
    };
    store(&town(0), &x);
    store(&town(1), &y);
    for n in 0..200 {
        project.write(
            &format!("small/src/shared/Many/M{n}.luau"),
            &"local x = 1\n".repeat(100),
        );
    }
    let place = project.edited(|dom| {
        set(
            dom,
            "ReplicatedStorage.Many.M7",
            "Source",
            "return 'new'\n".to_owned(),
        );
        set(dom, "Workspace.Lamp", "Transparency", 0.6f32);
    });
    let time = |what: &str, args: &[&Path]| {
        let mut all: Vec<_> = (0..7)
            .map(|_| {
                let start = std::time::Instant::now();
                kit(args).unwrap();
                start.elapsed()
            })
            .collect();
        all.sort();
        println!("{what}: {:?}, slowest {:?}", all[3], all[6]);
    };
    time("read 20,000 items", &["facts".as_ref(), &x]);
    time("diff of 20,000 and 20,000", &["diff".as_ref(), &x, &y]);
    time(
        "build 200 files",
        &[
            "build".as_ref(),
            &project.folder(),
            &project.top.join("c.rbxl"),
        ],
    );
    let start = std::time::Instant::now();
    let done = project.pull("pull", &place).unwrap();
    println!(
        "pull 200 files, 2 changed: {:?} {}",
        start.elapsed(),
        done["files"]
    );
}
