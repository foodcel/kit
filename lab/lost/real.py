"""The real kit with real Studios: a list of calls one after the other, the time of each as an agent sees it.
    python -I -X utf8 lab/lost/real.py <kit.exe> <home> [first|window]      `first`: only the first so many calls; `window`: the jobs that need a Studio with a window (4 GB)"""
import json, os, re, subprocess, sys, time
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from turn import turn
EXE, HOME = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(); WINDOW = sys.argv[3:] == ['window']; FIRST = int(sys.argv[3]) if len(sys.argv) > 3 and not WINDOW else 99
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
if WINDOW:
    SHOP = '''--@ edit
local g = Instance.new("ScreenGui") g.Name = "Shop" g.Parent = game:GetService("StarterGui")
local b = Instance.new("TextButton") b.Name = "Buy" b.Text = "Buy" b.Size = UDim2.fromOffset(160, 60) b.Position = UDim2.new(1, -180, 1, -90) b.Parent = g
local s = Instance.new("LocalScript") s.Source = "local b, n = script.Parent.Buy, 0 b.Activated:Connect(function() n += 1 b.Text = 'Bought ' .. n end)" s.Parent = g
local L = game:GetService("Lighting") L.ClockTime = 0
local n = Instance.new("Part") n.Name = "Lamp" n.Shape = Enum.PartType.Ball n.Anchored = true n.Size = Vector3.one * 4 n.Material = Enum.Material.Neon n.Color = Color3.fromRGB(255, 60, 60) n.Position = Vector3.new(0, 8, -20) n.Parent = workspace
local p = Instance.new("PointLight") p.Range = 40 p.Brightness = 4 p.Color = n.Color p.Parent = n
'''
    CALLS = [
        ('a phone: its screen, a click', ['a.rbxl', SHOP + '''--@ shot of=Workspace.Lamp to=lamp.png
--@ game size=390x844
--@ client
local v = workspace.CurrentCamera.ViewportSize
return v.X, v.Y, game:GetService("UserInputService").TouchEnabled
--@ click Buy
--@ client until game.Players.LocalPlayer.PlayerGui.Shop.Buy.Text == "Bought 1"
--@ shot to=phone.png''']),
        ('a window, then save', ['a.rbxl', '--@ edit\nInstance.new("Folder", workspace).Name = "Mine"\n--@ save\n--@ game size=844x390\n--@ client\nreturn 1']),
        ('is it in the file? without a window', ['a.rbxl', '--@ edit\nreturn workspace:FindFirstChild("Mine") ~= nil']),
    ]
(WORK / 'bad.rbxl').write_bytes((WORK / 'a.rbxl').read_bytes()[:20000])
now = lambda: json.loads((HOME / 'now.json').read_bytes())
last = ''
with turn(gb=4 if WINDOW else 2, minutes=6, who='hub', core=True):
    try:
        for name, args in CALLS[:FIRST]:
            t = time.time()
            r = subprocess.run([str(EXE), 'do', *[a.replace('{last}', last) for a in args]], cwd=WORK, env={**os.environ, 'KIT_HOME': str(HOME)}, stdin=subprocess.DEVNULL, capture_output=True, creationflags=0x08004000)
            out = r.stdout.decode('utf8', 'replace').strip(); last = (re.findall(r'^(j\d+) ', out, re.M) or [last])[-1]
            print(f'{time.time() - t:6.2f} s  {name}\n    ' + out.replace('\n', '\n    ') + r.stderr.decode('utf8', 'replace'), flush=True)
    finally:
        (HOME / 'pause').write_text(''); end = time.time() + 60
        while time.time() < end and now()['studios']: time.sleep(0.2)
        print('at the end:', json.dumps(now())[:600])
        if not now()['studios']: subprocess.run(['taskkill', '/F', '/PID', str(now()['pid'])], capture_output=True)
        (HOME / 'pause').unlink()
for log in HOME.glob('jobs/*/prints.txt'):
    if b'TexturePack' in log.read_bytes(): print('!!! TexturePack in', log)
