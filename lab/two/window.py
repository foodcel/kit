# The try of src/window.rs with real Studios, for the night: a phone with true light (4 GB), then two players (10.5 GB). It waits at the desk until so much is free above the floor of 6.
# It says what the tests can not see: was the owner's mouse held or moved, was a Studio of ours ever heard, how much memory it took, is his scaling mode what it was.
# usage: python -I -X utf8 lab/two/window.py [a_phone_with_true_light|two_players]      about 3 minutes; pictures in C:/tmp/kit-new/fit/window/home/jobs
import base64, ctypes, glob, json, os, shutil, subprocess, sys, threading, time, winreg; from ctypes import wintypes as w
LAB = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); sys.path.insert(0, LAB)
import turn; from link import sound
HOME = 'C:\\tmp\\kit-new\\fit\\window\\home'; U = ctypes.WinDLL('user32'); on = True; clips = {}; places = set(); heard = {}; top = 0
def scaling():
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r'Software\Roblox\RobloxStudio') as k:
        todo = [k]
        for i in range(winreg.QueryInfoKey(k)[0]): todo.append(winreg.OpenKey(k, winreg.EnumKey(k, i)))
        for x in todo:
            try: return winreg.QueryValueEx(x, 'ViewportScalingMode')[0]
            except OSError: pass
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
        time.sleep(.05)
out = subprocess.run(['cargo', 'test', '--no-run', '--message-format=json'], cwd=LAB + '/..', check=True, creationflags=0x4000, stdout=subprocess.PIPE, text=True).stdout
exe = next(d['executable'] for d in map(json.loads, out.splitlines()) if d.get('executable')); mine = f'C:/tmp/kit-new/fit/window/{os.getpid()}.exe'; os.makedirs(HOME, exist_ok=True); shutil.copy(exe, mine)
env = {**os.environ, 'KIT_HOME': HOME, 'KIT_PLACE': LAB + '/saved.rbxl'}; bad = 0
try:
    for name, gb in (('a_phone_with_true_light', 4), ('two_players', 10.5)):
        if sys.argv[1:] and name not in sys.argv[1:]: continue
        with turn.turn(gb=gb, minutes=6, who='window'):
            before = scaling(); on, clips, places, heard, top = True, {}, set(), {}, 0; t = threading.Thread(target=watch); t.start()
            code = subprocess.run([mine, 'window::real::' + name, '--exact', '--ignored', '--nocapture'], cwd=LAB + '/..', env=env).returncode; on = False; t.join(); bad |= code
        print(f'{name}: {"passed" if code == 0 else "FAILED"} | at most {top:.1f} GB | the pointer was in {len(places)} places (1 when nobody moves it), its cage: {clips} (one = never held)')
        print(f'   sound off, looked at once a second, for each Studio: {heard} (only the first may begin with False) | his scaling mode before {before}, after {scaling()}')
finally: os.remove(mine)
for f in glob.glob(HOME + '/jobs/*/light.b64'): b = base64.b64decode(open(f).read()); open(f[:-4] + ('.jpg' if b[:2] == b'\xff\xd8' else '.png'), 'wb').write(b)
sys.exit(bad)
