# Two players through kit itself, as an agent calls it: twice right, once with a fault in the code, once stopped in the middle.
# For each: the time as the agent sees it, the least free memory, the most that kit's Studios held together. Afterwards: is all as it was?
# usage: python -I -X utf8 lab/two/pair.py <kit.exe> <home> [two] [again] [fail] [stop] [robbed]      8.5 GB, 5 minutes, nothing else of ours; below 3 GB free it stops its own job
import ctypes, ctypes.wintypes as w, glob, hashlib, json, os, re, subprocess, sys, threading, time
from pathlib import Path
HERE = Path(__file__).resolve().parent; sys.path.insert(0, str(HERE.parent)); import turn
EXE, HOME = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve(); WANT = sys.argv[3:] or ['two', 'again', 'fail', 'stop']
WORK = HOME.with_name(HOME.name + '-work'); WORK.mkdir(parents=True, exist_ok=True); HOME.mkdir(exist_ok=True); (WORK / 'a.rbxl').write_bytes((HERE.parent / 'saved.rbxl').read_bytes())
SCENE = re.search(r'const SCENE.*?r#"(.*?)"#', (HERE / 'window.rs').read_text('utf8'), re.S)[1]
TWO = SCENE + '''--@ game players=2
--@ server
return #game.Players:GetPlayers()
--@ client player=1
return game.Players.LocalPlayer.Name, game.Players.LocalPlayer.Character:GetPivot().Position
--@ client player=2
return game.Players.LocalPlayer.Name, game.Players.LocalPlayer.Character:GetPivot().Position
--@ click Buy player=2
--@ client player=2 until game.Players.LocalPlayer.PlayerGui.Shop:FindFirstChildOfClass("TextButton").Text == "Bought 1"
--@ client player=1
return game.Players.LocalPlayer.PlayerGui.Shop:FindFirstChildOfClass("TextButton").Text
--@ client player=1
return game.Players.LocalPlayer.Character:GetPivot().Position
--@ key W 1s
--@ client player=1
local way = (game.Players.LocalPlayer.Character:GetPivot().Position - R[9]).Magnitude
assert(way > 8, "he stands still") return way
--@ shot player=1 to=one.png
--@ shot player=2 to=two.png
'''
JOBS = {'two': TWO, 'again': TWO, 'robbed': TWO, 'fail': '--@ game players=2\n--@ server\nreturn #game.Players:GetPlayers()\n--@ client player=2\nlocal x = nil\nreturn x.y\n',
        'stop': '--@ game players=2\n--@ server\nreturn #game.Players:GetPlayers()\n--@ server until workspace:FindFirstChild("Never") max=60s\n'}
K = ctypes.WinDLL('kernel32'); K.OpenProcess.restype = w.HANDLE; K.OpenProcess.argtypes = [w.DWORD, w.BOOL, w.DWORD]; K.CloseHandle.argtypes = [w.HANDLE]
class Held(ctypes.Structure): _fields_ = [('cb', w.DWORD), ('faults', w.DWORD)] + [(f'n{i}', ctypes.c_size_t) for i in range(9)] + [('private', ctypes.c_size_t), ('shared', ctypes.c_uint64)]
K.K32GetProcessMemoryInfo.argtypes = [w.HANDLE, ctypes.POINTER(Held), w.DWORD]
def held(pid):
    h = K.OpenProcess(0x1000, False, pid); m = Held(); m.cb = ctypes.sizeof(m); ok = h and K.K32GetProcessMemoryInfo(h, ctypes.byref(m), m.cb); h and K.CloseHandle(h); return m.private / 2**30 if ok else 0
def path(pid):
    h = K.OpenProcess(0x1000, False, pid); b = ctypes.create_unicode_buffer(1024); n = w.DWORD(1024); ok = h and K.QueryFullProcessImageNameW(w.HANDLE(h), 0, b, ctypes.byref(n)); h and K.CloseHandle(h); return b.value if ok else ''
def studios():
    "kit's own Studios now: {pid: GB held}, by the path of their program"
    mine = os.path.normcase(str(HOME)); return {p: held(p) for l in turn.tree().values() for p, exe in l if 'RobloxStudio' in str(exe) and os.path.normcase(path(p)).startswith(mine)}
LOCAL = Path(os.environ['LOCALAPPDATA']) / 'Roblox'
def his():
    "what must be as before: his server.rbxl (bytes, time), the names in his folders"
    f = LOCAL / 'server.rbxl'; names = {str(p) for d in (LOCAL, LOCAL / 'tmp-capture-storage', Path.home() / 'Documents', Path.home() / 'Documents/Roblox', Path.home() / 'Desktop') if d.is_dir() for p in d.iterdir()}
    return (f.stat().st_size, f.stat().st_mtime_ns, hashlib.sha256(f.read_bytes()).hexdigest()[:12]) if f.exists() else None, names
def kit(*args): return subprocess.run([str(EXE), *args], cwd=WORK, env={**os.environ, 'KIT_HOME': str(HOME)}, stdin=subprocess.DEVNULL, capture_output=True, creationflags=0x08004000).stdout.decode('utf8', 'replace').strip()
def now():
    while True:
        try: return json.loads((HOME / 'now.json').read_bytes())
        except (PermissionError, json.JSONDecodeError): time.sleep(.02)      # the hub is just replacing it
class Pc(ctypes.Structure): _fields_ = [('cb', w.DWORD)] + [(n, ctypes.c_size_t) for n in ('promised', 'limit', 'peak', 'all', 'free', 'cache', 'kernel', 'paged', 'nonpaged', 'page')] + [(n, w.DWORD) for n in ('handles', 'programs', 'threads')]
NAMES = {}      # GB of all others by the name of their program, at the last call of where()
def where(ours):
    "GB by who has them: our Studios' own pages, the biggest shared part of one of them, everybody else's own pages, Windows' own (paged and not)"
    p = Pc(); p.cb = ctypes.sizeof(p); K.K32GetPerformanceInfo(ctypes.byref(p), p.cb); g = p.page / 2**30; rest = 0.0; NAMES.clear()
    for l in turn.tree().values():
        for pid, name in l:
            if pid not in ours: gb = held(pid); rest += gb; name = str(name); NAMES[name] = NAMES.get(name, 0) + gb
    return {'free': turn.free()[0], 'ours': sum(ours.values()), 'others': rest, 'paged': p.paged * g, 'nonpaged': p.nonpaged * g}
state = {'low': 99, 'most': 0, 'n': 0, 'over': False}
def watch():
    while not state['over']:
        t = time.time(); s = studios(); f = turn.free()[0]
        if f < state['low']: state['at'] = where(s); state['who'] = dict(NAMES); state['each'] = sorted((round(x, 1) for x in s.values()), reverse=True)
        state.update(low=min(state['low'], f), most=max(state['most'], sum(s.values())), n=max(state['n'], len(s)))
        if f < 3 and s and not state.get('hit'): state['hit'] = True; print(f'!!! {f:.1f} GB free: its job is stopped', flush=True); [kit('stop', f"j{x['job']}") for x in now()['studios'] if x.get('job')]
        time.sleep(max(0, 1 - (time.time() - t)))
def rob():
    "a game of another Studio empties the folder just when a player has taken his picture (F313): once"
    while not state['over']:
        for f in (LOCAL / 'tmp-capture-storage').glob('wob-*'):
            try: f.unlink(); print('        robbed of a picture', flush=True); return
            except OSError: pass
        time.sleep(.001)
DECOYS = [LOCAL / 'tmp-capture-storage' / n for n in ('wob-99999123456', 'kit-decoy.png')]
for d in DECOYS: d.write_bytes(b'kit'); os.utime(d, (time.time() - 86400,) * 2)      # files of nobody: does Studio clear this folder by itself?
before = his(); (HOME / 'pause').unlink(missing_ok=True)
with turn.turn(gb=8.5, minutes=5, who='window', one=True):
    T = time.time(); threading.Thread(target=watch, daemon=True).start()
    try:
        for name in WANT:
            if time.time() - T > 215 or state.get('hit'): print('no time or no memory left for', name); continue
            first = where({}); who = dict(NAMES); state.update(low=99, most=0, n=0); t = time.time(); start = turn.free()[0]; out = []
            p = threading.Thread(target=lambda: out.append(kit('do', 'a.rbxl', JOBS[name]))); p.start()
            if name == 'robbed': threading.Thread(target=rob, daemon=True).start()
            if name == 'stop':
                while p.is_alive() and not any(x.get('part') and '3' in str(x['part']) for x in now()['studios']): time.sleep(.2)
                time.sleep(3); x = [x for x in now()['studios'] if x.get('job')]; print('at the stop:', json.dumps(x)[:300]); t2 = time.time(); print('kit stop says:', kit('stop', f"j{x[0]['job']}") if x else 'nothing at work', f'({time.time() - t2:.1f} s)')
            p.join(); text = out[0]
            while (m := re.search(r'^(j\d+) WAIT', text, re.M)) and time.time() - T < 280: text = kit('wait', m[1])
            took = time.time() - t; end = time.time() + 20
            while studios() and time.time() < end: time.sleep(.2)
            print('        at the lowest, against the beginning:', ', '.join(f'{k} {state["at"][k] - first[k]:+.1f}' for k in first), 'GB; each of ours', state['each'], '; others that grew:', {k: round(v - who.get(k, 0), 2) for k, v in state['who'].items() if v - who.get(k, 0) > .05})
            print(f"{took:6.1f} s  {name}: least free {state['low']:.1f} GB (before it {start:.1f}), most held {state['most']:.1f} GB by {state['n']} Studios; all gone {time.time() - t - took:.1f} s after the answer: {not studios()}\n    " + text.replace('\n', '\n    '), flush=True)
        print('is he still signed in? an edit job without a window:', kit('do', 'a.rbxl', '--@ edit\nreturn "yes"').split('\n')[-1][:80] if time.time() - T < 270 else 'not asked')
    finally:
        (HOME / 'pause').write_text(''); end = time.time() + 40
        while time.time() < end and now()['studios']: time.sleep(.2)
        state['over'] = True; board = now()
        if not board['studios']: subprocess.run(['taskkill', '/F', '/PID', str(board['pid'])], capture_output=True, creationflags=0x08000000)
        (HOME / 'pause').unlink(); print('at the end:', json.dumps({k: board[k] for k in ('studios', 'waiting', 'trouble')}), 'Studios of ours:', studios())
print('decoys in the folder of screenshots that are still there:', [d.name for d in DECOYS if d.exists()]); [d.unlink(missing_ok=True) for d in DECOYS]
after = his(); print('his server.rbxl as before:', before[0] == after[0], '; new names in his folders:', sorted(Path(n).name[:12] + '…' for n in after[1] - before[1]) or 'none', '; gone:', len(before[1] - after[1] - {str(d) for d in DECOYS}))
