# What size does the player's side see at its very first moment? A menu game (nobody spawns, so no part waits for a character), through kit itself.
# usage: python -I -X utf8 lab/two/early.py <home> <kit.exe> [<kit.exe> ...]      4 GB, 1 minute for each program: one with a window, one without
import json, os, subprocess, sys, time
from pathlib import Path
HERE = Path(__file__).resolve().parent; sys.path.insert(0, str(HERE.parent)); from turn import turn
HOME = Path(sys.argv[1]).resolve(); WORK = HOME.with_name(HOME.name + '-work'); (WORK / 'a.rbxl').write_bytes((HERE.parent / 'saved.rbxl').read_bytes())
JOB = '''--@ edit
game.Players.CharacterAutoLoads = false
local s = Instance.new("LocalScript") s.Parent = game:GetService("ReplicatedFirst")
s.Source = [[local c, t = workspace.CurrentCamera, os.clock() local function say() print(`view {c.ViewportSize} after {math.floor((os.clock() - t) * 100) / 100} s`) end say() c:GetPropertyChangedSignal("ViewportSize"):Connect(say)]]
--@ game%s
--@ client
local first = workspace.CurrentCamera.ViewportSize task.wait(3)
return `first {first}, 3 s later {workspace.CurrentCamera.ViewportSize}`
'''
def now():
    while True:
        try: return json.loads((HOME / 'now.json').read_bytes())
        except (PermissionError, json.JSONDecodeError): time.sleep(.02)
with turn(gb=4, minutes=5, who='window'):
    for exe in sys.argv[2:]:
        (HOME / 'pause').unlink(missing_ok=True)
        try:
            for size in (' size=844x390', ''):
                t = time.time(); r = subprocess.run([exe, 'do', 'a.rbxl', JOB % size], cwd=WORK, env={**os.environ, 'KIT_HOME': str(HOME)}, stdin=subprocess.DEVNULL, capture_output=True, creationflags=0x08000000).stdout.decode('utf8', 'replace')
                print(f'{Path(exe).stem}{size or " no window"}: {time.time() - t:.1f} s', [l.strip()[:200] for l in r.split('\n') if 'R[' in l or 'FAIL' in l or 'BROKEN' in l], flush=True)
                for l in r.split('\n'):
                    if 'prints.txt' in l: print('    the game says:', [x.strip()[:80] for x in open(l.split(': ', 1)[1].strip(), encoding='utf8') if 'view ' in x])
        finally:
            (HOME / 'pause').write_text(''); end = time.time() + 40
            while time.time() < end and now()['studios']: time.sleep(.2)
            if not now()['studios']: subprocess.run(['taskkill', '/F', '/PID', str(now()['pid'])], capture_output=True, creationflags=0x08000000)
            (HOME / 'pause').unlink()
