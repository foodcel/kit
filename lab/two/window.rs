//! The try of src/window.rs with real Studios, compiled as its test module `real`. At night: `python -I -X utf8 lab/two/window.py`.

use super::*;
use crate::answer::{Answer, Shown, Verdict, text};
use crate::folder::Folder;
use crate::play::End;

const SCENE: &str = r#"--@ edit
local g = Instance.new("ScreenGui") g.Name = "Shop" g.Parent = game:GetService("StarterGui")
local b = Instance.new("TextButton") b.Name = "Buy" b.Text = "Buy" b.Size = UDim2.fromOffset(160, 60) b.Position = UDim2.new(1, -180, 1, -90) b.Parent = g
local s = Instance.new("LocalScript") s.Source = "local b = script.Parent.Buy local n = 0 b.Activated:Connect(function() n += 1 b.Text = 'Bought ' .. n end) b.MouseEnter:Connect(function() b.Name = 'Hot' end)" s.Parent = g
local L = game:GetService("Lighting") L.ClockTime = 0
local bloom = Instance.new("BloomEffect") bloom.Intensity = 1 bloom.Size = 56 bloom.Threshold = .8 bloom.Parent = L
local n = Instance.new("Part") n.Shape = Enum.PartType.Ball n.Anchored = true n.Size = Vector3.one * 4 n.Material = Enum.Material.Neon n.Color = Color3.fromRGB(255, 60, 60) n.Position = Vector3.new(0, 220, -6) n.Name = "Lamp" n.Parent = workspace
"#;

/// What the device simulator does, step by step.
const PROBE: &str = r#"
local s, out, pick = game:GetService("StudioDeviceSimulatorService"), {}, nil
local function now(what)
	task.wait(.7)
	table.insert(out, `   {what}: view {workspace.CurrentCamera.ViewportSize}, set to {s:GetResolutionAsync()}, {s:GetOrientationAsync().Name}`)
end
for _, d in s:GetDeviceListAsync() do pick = pick or string.find(string.lower(d), "iphone") and d end
now("at first") s:SetDeviceAsync(pick) now("device " .. pick)
s:SetOrientationAsync(Enum.ScreenOrientation.Portrait) now("upright")
s:SetResolutionAsync(390, 844) now("390 x 844")
s:SetOrientationAsync(Enum.ScreenOrientation.LandscapeRight) now("on its side")
s:SetOrientationAsync(Enum.ScreenOrientation.Portrait) now("upright again")
s:SetResolutionAsync(844, 390) now("844 x 390")
return table.concat(out, "\n")"#;

fn play(name: &str, job: &str) -> (Answer, Folder) {
    let home = Home::open().unwrap();
    let place = PathBuf::from(std::env::var_os("KIT_PLACE").unwrap());
    let folder = Folder { dir: home.dir.join("jobs").join(name), n: 1 };
    let _ = fs::remove_dir_all(&folder.dir);
    fs::create_dir_all(&folder.dir).unwrap();
    let words = format!("{SCENE}{job}");
    fs::write(folder.path("job.luau"), &words).unwrap();
    let parts = crate::job::read(&words).unwrap().remove(0).parts;
    let began = Instant::now();
    let mut studio = start(&home, &place, &parts).unwrap();
    let id = studio.file().map(std::path::Path::to_path_buf);
    println!("window, place, sound off after {:.1} s", began.elapsed().as_secs_f64());
    studio.open(&place).unwrap(); // as the hub does: nothing may happen, its place lies there already (F265)
    assert_eq!(studio.file(), id.as_deref(), "it was opened a second time");
    if game(&parts).1.is_some() {
        println!("{}", edit(&studio, PROBE).unwrap_err());
        for (w, h) in [(390, 844), (1920, 1080), (2796, 1290), (844, 390)] {
            let t = Instant::now();
            let said = phone(&studio, w, h);
            println!("a screen of {w}x{h}: {said:?}, {:.1} s", t.elapsed().as_secs_f64());
        }
    }
    println!("{name}: ready after {:.1} s", began.elapsed().as_secs_f64());
    folder.begin().unwrap();
    let answer = match studio.play(&folder, &parts) {
        End::Done { answer, .. } => answer,
        End::Dead(why) => panic!("DEAD {why}"),
    };
    println!(
        "over after {:.1} s, {:.1} core-s",
        began.elapsed().as_secs_f64(),
        studio.program.cpu()
    );
    assert!(studio.close().is_err());
    studio.end();
    assert!(studio.program.pids().is_empty());
    assert_eq!(fs::read_dir(home.dir.join("open")).unwrap().count(), 0, "a copy is left");
    let file = folder.path("answer.json");
    println!("{}", text(&[Shown { n: 1, title: name.into(), answer: answer.clone(), file }], ""));
    assert_eq!(answer.verdict, Verdict::Ok, "{}", answer.why);
    (answer, folder)
}

#[test]
#[ignore = "starts a real Studio with a window"]
fn a_phone_with_true_light() {
    let job = r#"--@ shot light of=Workspace.Lamp
--@ game size=844x390
--@ client
local v = workspace.CurrentCamera.ViewportSize
return `{v.X}x{v.Y} {game:GetService("UserInputService").TouchEnabled}`
--@ click Buy
--@ client until game.Players.LocalPlayer.PlayerGui.Shop:FindFirstChildOfClass("TextButton").Text == "Bought 1"
--@ shot
"#;
    let (answer, _) = play("phone", job);
    assert!(answer.parts.iter().any(|p| p.value.as_deref() == Some("843x388 true")));
}

#[test]
#[ignore = "starts four real Studios with a window"]
fn two_players() {
    let job = r#"--@ game players=2
--@ server
return #game.Players:GetPlayers()
--@ client player=2
return game.Players.LocalPlayer.Name
--@ click Buy player=2
--@ client player=2 until game.Players.LocalPlayer.PlayerGui.Shop:FindFirstChildOfClass("TextButton").Text == "Bought 1"
--@ client
return game.Players.LocalPlayer.PlayerGui.Shop:FindFirstChildOfClass("TextButton").Text
--@ hover Buy
--@ client until game.Players.LocalPlayer.PlayerGui.Shop:FindFirstChild("Hot")
--@ client
return game.Players.LocalPlayer.Character:GetPivot().Position
--@ key W 1s
--@ client
assert((game.Players.LocalPlayer.Character:GetPivot().Position - R[10]).Magnitude > 8, "it stands still")
--@ shot
--@ shot player=2
--@ server
for _, p in game.Players:GetPlayers() do p.CameraMode = Enum.CameraMode.LockFirstPerson end
--@ wait 3s
"#;
    let (answer, folder) = play("players", job);
    let said = |n: usize| answer.parts.iter().find(|p| p.n == n).unwrap().value.as_deref();
    assert_eq!((said(3), said(4), said(7)), (Some("2"), Some("Player2"), Some("Buy")));
    let [one, two] = [13, 14].map(|n| fs::read(folder.path(&format!("{n}-shot.jpg"))).unwrap());
    assert_ne!(one, two);
}
