"""The real kit with real Studios: a list of calls one after the other, the time of each as an agent sees it.
    python -I -X utf8 lab/lost/real.py <kit.exe> <home> [first|window|players|light]      `first`: only the first so many calls; `window`: a phone (4 GB); `players`: two of them (10.5 GB); `light`: a lamp above a floor, no window"""
import json, os, re, subprocess, sys, time, winreg
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from turn import turn
EXE, HOME = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(); WHAT = (sys.argv[3:] or ['99'])[0]; WINDOW = WHAT in ('window', 'players', 'light'); FIRST = 99 if WINDOW else int(WHAT)
WORK = HOME.with_name(HOME.name + '-work'); WORK.mkdir(parents=True, exist_ok=True); HOME.mkdir(exist_ok=True); (HOME / 'pause').unlink(missing_ok=True)
(WORK / 'a.rbxl').write_bytes((Path(__file__).parent.parent / 'saved.rbxl').read_bytes())
CALLS = [
    ('first call, a new Studio', ['a.rbxl', '--@ edit\nreturn #workspace:GetChildren()']),
    ('the same place, edit', ['a.rbxl', '--@ edit\nworkspace.Name = "W1"\nreturn workspace.Name']),
    ('server', ['a.rbxl', '--@ server\nreturn 1 + 1, game:GetService("RunService"):IsRunning()']),
    ('client', ['a.rbxl', '--@ client\nreturn game.Players.LocalPlayer.Character:GetPivot().Position.Y > -100']),
    ('an error', ['a.rbxl', '--@ server\nlocal x = nil\nreturn x.y']),
    ('edit and save', ['a.rbxl', '--@ edit\nInstance.new("Folder", workspace).Name = "Mine"\n--@ save']),
    ('is it in the file?', ['a.rbxl', '--@ edit\nreturn workspace:FindFirstChild("Mine") ~= nil']),
    ('keep', ['a.rbxl', '--@ server\nworkspace:SetAttribute("n", 5)\nreturn workspace:GetAttribute("n")\n--@ keep']),
    ('go on in the held game', ['{last}', '--@ server\nreturn workspace:GetAttribute("n")']),
    ('three jobs', ['a.rbxl', '--@ job one\n--@ server\nreturn 1\n--@ job two\n--@ server\nreturn 2\n--@ job three\n--@ edit\nreturn 3']),
    ('blank', ['blank', '--@ server until workspace:FindFirstChild("Baseplate")\nreturn #workspace:GetChildren()']),
    ('save as, no Studio', ['a.rbxl', '--@ save b.rbxl']),
    ('a broken file', ['bad.rbxl', '--@ edit\nreturn 1']),
]
LAMP = '''--@ edit
local function part(name, size, at) local p = Instance.new("Part") p.Name = name p.Anchored = true p.Size = size p.Position = at p.Color = Color3.new(.7, .7, .7) p.Material = Enum.Material.SmoothPlastic p.Parent = workspace return p end
local L = game:GetService("Lighting") L.ClockTime = 0 L.LightingStyle = Enum.LightingStyle.Realistic part("Floor", Vector3.new(60, 1, 60), Vector3.new(0, 210, 0)) part("Post", Vector3.new(2, 8, 2), Vector3.new(7, 214, 0))
local b = part("Bulb", Vector3.one * 2, Vector3.new(0, 215, 0)) b.Material = Enum.Material.Neon b.Color = Color3.new(1, .2, .2) b.CastShadow = false
local l = Instance.new("PointLight") l.Range = 40 l.Brightness = 6 l.Shadows = true l.Color = b.Color l.Parent = b
--@ shot of=Workspace.Bulb,Workspace.Post,Workspace.Floor to=floor.png
'''
if WINDOW:
    jobs = (Path(__file__).parent.parent / 'two' / 'window.rs').read_text('utf8'); text = lambda name: re.search(name + r'.*?r#"(.*?)"#', jobs, re.S)[1]
    CALLS = [
        ('a phone: its screen, a click', ['a.rbxl', text('const SCENE') + '''game.StarterGui.ScreenOrientation = Enum.ScreenOrientation.Portrait
--@ shot of=Workspace.Lamp to=lamp.png
--@ game size=390x844
--@ client
local v = workspace.CurrentCamera.ViewportSize
return v.X, v.Y, game:GetService("UserInputService").TouchEnabled
--@ click Buy
--@ client until game.Players.LocalPlayer.PlayerGui.Shop:FindFirstChildOfClass("TextButton").Text == "Bought 1"
--@ shot to=phone.png''']),
        ('a window, then save', ['a.rbxl', '--@ edit\nInstance.new("Folder", workspace).Name = "Mine"\n--@ save\n--@ game size=844x390\n--@ client\nreturn workspace.CurrentCamera.ViewportSize']),
        ('a tablet', ['a.rbxl', '--@ game size=1180x820\n--@ client\nreturn workspace.CurrentCamera.ViewportSize\n--@ shot to=tablet.png']),
        ('true light, without a window', ['a.rbxl', text('const SCENE') + '--@ shot of=Workspace.Lamp to=glow.png']),
        ('is it in the file? without a window', ['a.rbxl', '--@ edit\nreturn workspace:FindFirstChild("Mine") ~= nil']),
    ] if WHAT == 'window' else [('a lamp above a floor', ['a.rbxl', LAMP])] if WHAT == 'light' else [('two players', ['a.rbxl', text('const SCENE') + text('fn two_players')])]
(WORK / 'bad.rbxl').write_bytes((WORK / 'a.rbxl').read_bytes()[:20000])
now = lambda: json.loads((HOME / 'now.json').read_bytes())
def held():
    "how the owner's Studio will hold a simulated phone at its next start (F312)"
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r'Software\Roblox\RobloxStudio') as k:
        try: return winreg.QueryValueEx(k, 'rbxEmulationDeviceOrientationMode')[0]
        except FileNotFoundError: return None
last, his = '', held()
with turn(gb={'window': 4, 'players': 10.5}.get(WHAT, 2), minutes=6, who='hub', core=True):
    try:
        for name, args in CALLS[:FIRST]:
            t = time.time()
            r = subprocess.run([str(EXE), 'do', *[a.replace('{last}', last) for a in args]], cwd=WORK, env={**os.environ, 'KIT_HOME': str(HOME)}, stdin=subprocess.DEVNULL, capture_output=True, creationflags=0x08004000)
            out = r.stdout.decode('utf8', 'replace').strip(); last = (re.findall(r'^(j\d+) ', out, re.M) or [last])[-1]
            print(f'{time.time() - t:6.2f} s  {name}\n    ' + out.replace('\n', '\n    ') + r.stderr.decode('utf8', 'replace') + ('' if held() == his else f'\n!!! his phone is held {held()} now, not {his}'), flush=True)
    finally:
        (HOME / 'pause').write_text(''); end = time.time() + 60
        while time.time() < end and now()['studios']: time.sleep(0.2)
        print('at the end:', json.dumps(now())[:600])
        if not now()['studios']: subprocess.run(['taskkill', '/F', '/PID', str(now()['pid'])], capture_output=True)
        (HOME / 'pause').unlink()
for log in HOME.glob('jobs/*/prints.txt'):
    if b'TexturePack' in log.read_bytes(): print('!!! TexturePack in', log)
