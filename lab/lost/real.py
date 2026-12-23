"""The real kit with real Studios: a list of calls one after the other, the time of each as an agent sees it.
    python -I -X utf8 lab/lost/real.py <kit.exe> <home> [first]      `first`: only the first so many calls"""
import json, os, re, subprocess, sys, time
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from turn import turn
EXE, HOME = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(); FIRST = int(sys.argv[3]) if len(sys.argv) > 3 else 99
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
(WORK / 'bad.rbxl').write_bytes((WORK / 'a.rbxl').read_bytes()[:20000])
now = lambda: json.loads((HOME / 'now.json').read_bytes())
last = ''
with turn(gb=2, minutes=6, who='hub', core=True):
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
