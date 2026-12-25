# The try of src/window.rs with real Studios, for the night: a phone (4 GB), then two players (10.5 GB). It waits at the desk until so much is free above the floor of 6.
# It says what the tests can not see: was the owner's mouse held or moved, was a Studio of ours ever heard, how much memory it took, and which settings his Studio shares it has changed (names only: a value can hold the account).
# A try-out: it builds the quick test program (2 s after a changed line), never --release: it asks if things go right, not how fast.
# usage: python -I -X utf8 lab/two/window.py [a_phone|two_players]      about 3 minutes; pictures in C:/tmp/kit-new/fit/window/home/jobs
import ctypes, json, os, shutil, subprocess, sys, threading, time, winreg; from ctypes import wintypes as w
LAB = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); sys.path.insert(0, LAB)
import turn; from link import sound
HOME = 'C:\\tmp\\kit-new\\fit\\window\\home'; OPEN = 'kit-new/fit/window/home/open'; U = ctypes.WinDLL('user32'); on = True; clips = {}; places = set(); heard = {}; listed = []; top = 0
def settings():  # what Studio keeps in the registry for this Windows user, the owner's Studio too
    out = {}
    def walk(k, way):
        names, values, _ = winreg.QueryInfoKey(k)
        for i in range(values): n, v, _ = winreg.EnumValue(k, i); out[way + n] = v
        for i in range(names):
            n = winreg.EnumKey(k, i)
            with winreg.OpenKey(k, n) as x: walk(x, way + n + '/')
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r'Software\Roblox\RobloxStudio') as k: walk(k, '')
    return out
def ours():
    kids = turn.tree(); todo, out = [os.getpid()], set()
    while todo: here = kids.get(todo.pop(), []); todo += [p for p, _ in here]; out |= {p for p, exe in here if exe.lower() == 'robloxstudiobeta.exe'}
    return out
def watch():
    global top; r, p, n = w.RECT(), w.POINT(), 0
    while on:
        U.GetClipCursor(ctypes.byref(r)); U.GetCursorPos(ctypes.byref(p)); c = (r.left, r.top, r.right, r.bottom); clips[c] = clips.get(c, 0) + 1; places.add((p.x, p.y)); n += 1
        if n % 20 == 0:
            top = max(top, turn.used(os.getpid(), turn.tree()))
            for pid, off in sound(ours()).items(): heard.setdefault(pid, []).append(off)
            listed.append(sum(OPEN in str(v).replace('\\', '/').replace('//', '/').lower() for v in settings().values()))
        time.sleep(.05)
out = subprocess.run(['cargo', 'test', '--no-run', '--message-format=json'], cwd=LAB + '/..', check=True, creationflags=0x4000, stdout=subprocess.PIPE, text=True).stdout
exe = next(d['executable'] for d in map(json.loads, out.splitlines()) if d.get('executable') and d['profile']['test'] and 'bin' in d['target']['kind']); mine = f'C:/tmp/kit-new/fit/window/{os.getpid()}.exe'; os.makedirs(HOME, exist_ok=True); shutil.copy(exe, mine)
env = {**os.environ, 'KIT_HOME': HOME, 'KIT_PLACE': LAB + '/saved.rbxl'}; bad = 0
try:
    for name, gb in (('a_phone', 4), ('two_players', 10.5)):
        if sys.argv[1:] and name not in sys.argv[1:]: continue
        with turn.turn(gb=gb, minutes=6, who='window'):
            before = settings(); on, clips, places, heard, top = True, {}, set(), {}, 0; t = threading.Thread(target=watch); t.start()
            code = subprocess.run([mine, 'window::real::' + name, '--exact', '--ignored', '--nocapture'], cwd=LAB + '/..', env=env).returncode; on = False; t.join(); bad |= code
        print(f'{name}: {"passed" if code == 0 else "FAILED"} | at most {top:.1f} GB | the pointer was in {len(places)} places (1 when nobody moves it), its cage: {clips} (one = never held)')
        after = settings(); new = [n for n in before.keys() | after.keys() if before.get(n) != after.get(n)]
        print(f'   our file stands in his list of recent files (looked once a second): {max(listed, default=0)} times at most, {listed[-1:]} at the end')
        print(f'   sound off, looked at once a second, for each Studio: {heard} (only the first may begin with False) | settings his Studio shares that are other now: {len(new)}, by the last word: {sorted({n.split("/")[-1] for n in new})}')
finally: os.remove(mine)
sys.exit(bad)
