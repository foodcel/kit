# Job files through kit itself, the program an agent calls, with a home and a booking of its own: one call after the other, as one agent makes them.
# usage: real.py [small|big|file.rbxl] [alone] [core] [exe=kit.exe] [runs=n] [home=dir] job.luau...
# A try-out: it builds the quick kit (2 s after a changed line, not 72). With runs=n or alone it measures time: then the one that gets installed (--release), because the quick one reads places 3 to 4 times slower.
# Each file goes once, its whole answer is shown. With runs=n its call then goes n times with the place lying ready, and n times right behind each other.
import ctypes, json, os, re, shutil, socket, subprocess, sys, time; HERE = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, os.path.dirname(HERE)); ROOT = HERE + '/../..'
from turn import turn
import link
args = sys.argv[1:]; opt = dict(a.split('=', 1) for a in args if '=' in a); jobs = [a for a in args if a.endswith('.luau')]; runs = int(opt.get('runs', 0))
place = next((a for a in args if a in ('small', 'big') or a.endswith('.rbxl')), 'small'); home = opt.get('home', 'C:/tmp/kit-new/short/home'); work = home + '-work'
source = {'small': os.path.dirname(HERE) + '/saved.rbxl', 'big': 'C:/tmp/kit-new/short/real-harmless.rbxl'}.get(place, place)
if 'exe' not in opt:  # built first, at low priority, so that nobody holds the desk while cargo builds
    out = subprocess.run(['cargo', 'build', *['--release'] * (runs > 0 or 'alone' in args), '--message-format=json'], cwd=ROOT, check=True, creationflags=0x4000, stdout=subprocess.PIPE, text=True).stdout
    opt['exe'] = next(d['executable'] for d in map(json.loads, out.splitlines()) if d.get('executable'))
os.makedirs(work, exist_ok=True); os.makedirs(home, exist_ok=True); mine = f'{work}/kit-{os.getpid()}.exe'; shutil.copy(opt['exe'], mine); shutil.copy(source, work + '/place.rbxl')
if os.path.exists(home + '/pause'): os.remove(home + '/pause')
began = time.time()
def now():
    "the hub's board; one that an earlier hub has left behind says nothing, and its number may be somebody else's by now"
    try: said = json.load(open(home + '/now.json', encoding='utf8'))
    except (OSError, ValueError): said = {'at': 0}
    return said if said['at'] / 1000 > began else {'studios': [], 'pid': 0, 'trouble': 'no hub'}
def ask(*words): return subprocess.run([mine, *words], cwd=work, env={**os.environ, 'KIT_HOME': home}, stdin=subprocess.DEVNULL, capture_output=True, creationflags=0x08004000).stdout.decode('utf8', 'replace').strip()
def kit(file):
    "(seconds, answer) of one call; what still plays after 50 s is asked for again"
    t = time.time(); out = more = ask('do', 'place.rbxl', open(file, encoding='utf8').read())
    while jobs := sorted(set(re.findall(r'\b(j\d+) WAIT\b', more))): more = ask('wait', *jobs); out += '\n' + more
    return time.time() - t, out
def ready():
    end = time.time() + 40; time.sleep(1.2)  # now.json is written once a second
    while time.time() < end and not any(s['state'] in ('ready', 'held') for s in now()['studios']): time.sleep(.1)
def cpu():
    "core-seconds that the Studios of our hub have burnt so far"
    K = ctypes.WinDLL('kernel32'); K.OpenProcess.restype = ctypes.c_void_p; all = 0
    for s in now()['studios']:
        t = [ctypes.c_uint64() for _ in range(4)]; h = ctypes.c_void_p(K.OpenProcess(0x1000, False, s['pid'] or 0)); K.GetProcessTimes(h, *map(ctypes.byref, t)); K.CloseHandle(h); all += (t[2].value + t[3].value) / 1e7
    return all
def mid(v): v = sorted(v); return f'{v[len(v) // 2]:6.2f} middle {v[-1]:6.2f} slowest'
with turn(gb=2.4 if place == 'big' else 1.8, minutes=5 if 'alone' in args else 6, who='hub' if 'core' in args else 'short', core='core' in args, alone='alone' in args):
    for door in ('www', 'auth', 'apis'): socket.create_connection((door + '.roblox.com', 443), 5).close()  # one of them silent = no start
    try:
        for file in jobs:
            s, out = kit(file); print(f'===== {file}: {s:.2f} s\n{out}', flush=True); good = 0; lay, row = [], []
            if runs: ready(); burnt = cpu()
            for k in range(2 * runs):
                if k <= runs: ready()
                s, out = kit(file); ok = bool(re.search(r'^j\d+ OK', out, re.M)); good += ok; ok or print('NOT OK:', out, flush=True); (lay if k < runs else row).append(s)
            if runs: ready(); print(f'RESULT {os.path.basename(file)[:-5]} {place} kit    | answer, the place lies ready {mid(lay)} | right behind the last answer {mid(row)} | core-s a job {(cpu() - burnt) / (2 * runs):5.2f} | {good} of {2 * runs} OK', flush=True)
    finally:
        open(home + '/pause', 'w').close(); end = time.time() + 60
        while time.time() < end and now()['studios']: time.sleep(.2)
        left = now(); print('at the end:', len(left['studios']), 'Studios,', left['trouble'])
        if left['pid'] and not left['studios']:
            # The hub's link helper outlives it, so that nobody loses his link. Here we can look: it goes unless it owns the port of the PC (F254)
            rows = subprocess.run(['powershell', '-NoProfile', '-Command', "Get-CimInstance Win32_Process -Filter \"Name='StudioMCP.exe'\" | % { \"$($_.ProcessId)|$($_.ParentProcessId)\" }"], capture_output=True, text=True).stdout
            os.kill(left['pid'], 9)
            for pid, of in (map(int, l.split('|')) for l in rows.split('\n') if '|' in l):
                if of == left['pid'] and link.owner() != pid: os.kill(pid, 9)
        os.remove(home + '/pause')
