# Pictures as an agent asks for them: one `kit do` after the other, own home and hub, ended afterwards. Starts nothing before `from` or that could not end by `until`.
# usage: night.py kit.exe 00:20 00:25 [place jobs.luau]...      the answers go to standard output, the pictures lie where the answer says
import json, os, re, subprocess, sys, time, socket
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)) + '/..')
from turn import turn
EXE, FROM, UNTIL, CALLS = os.path.abspath(sys.argv[1]), sys.argv[2], sys.argv[3], [(a, os.path.abspath(b)) for a, b in zip(sys.argv[4::2], sys.argv[5::2])]
HOME = 'C:/tmp/kit-new/shot/home3'; W = 'C:/tmp/kit-new/shot/work'; os.makedirs(HOME, exist_ok=True); os.makedirs(W, exist_ok=True)
def left(at): h, m = map(int, at.split(':')); n = time.localtime(); return (h * 3600 + m * 60 - n.tm_hour * 3600 - n.tm_min * 60 - n.tm_sec + 43200) % 86400 - 43200
def now():
    try: return json.loads(open(HOME + '/now.json', 'rb').read())
    except (OSError, ValueError): return {'studios': [], 'pid': 0}
def kit(*a):
    r = subprocess.run([EXE, *a], cwd=W, env={**os.environ, 'KIT_HOME': HOME}, stdin=subprocess.DEVNULL, capture_output=True, creationflags=0x08004000); return (r.stdout + r.stderr).decode('utf8', 'replace')
if os.path.exists(HOME + '/pause'): os.remove(HOME + '/pause')
if left(FROM) > 600: sys.exit(f'nothing started: {left(FROM)} s to {FROM}, call me at most 10 minutes before')
time.sleep(max(0, left(FROM)))
if left(UNTIL) < 90: sys.exit(f'nothing started: {left(UNTIL)} s to {UNTIL}')
with turn(gb=2.6, minutes=4, who='shot', wait_minutes=(left(UNTIL) - 90) / 60):
    for door in ('www', 'auth', 'apis'): socket.create_connection((door + '.roblox.com', 443), 5).close()      # one silent = an error here, and no Studio starts
    open(W + '/Town.raw', 'w').write('mine')
    try:
        for place, jobs in CALLS:
            if left(UNTIL) < 75: print(f'not started, {left(UNTIL)} s left: {place} {jobs}'); continue
            t = time.time(); said = kit('do', place, jobs)
            while (more := re.findall(r'^.*?\b(j\d+)\b.*\bWAIT\b|^WAIT.*?\b(j\d+)\b', said, re.M)) and left(UNTIL) > 25: print(said); said = kit('wait', *{a or b for a, b in more})
            print(f'== {time.time() - t:.1f} s  {place} {jobs}\n{said}', flush=True)
    finally:
        open(HOME + '/pause', 'w').close(); end = time.time() + 40
        while time.time() < end and now()['studios']: time.sleep(.2)
        print('at the end:', json.dumps(now())[:300])
        if not now()['studios'] and now()['pid']: subprocess.run(['taskkill', '/F', '/PID', str(now()['pid'])], capture_output=True)
        # The hub's link helper outlives it. Ours is what runs from our own folder; the one that listens stays: all Studios of the PC hang on it.
        tidy = '''$listens = (Get-NetTCPConnection -LocalPort 13469 -State Listen -EA SilentlyContinue).OwningProcess
foreach ($p in Get-CimInstance Win32_Process -Filter "Name='StudioMCP.exe'") { if ($p.ExecutablePath -like '*\\kit-new\\shot\\home3\\*') {
if ($listens -and $listens -ne $p.ProcessId) { Stop-Process -Id $p.ProcessId -Force; "link helper $($p.ProcessId) ended" } else { "link helper $($p.ProcessId) stays: it listens, or nobody does" } } }'''
        if not now()['studios']: print(subprocess.run(['powershell', '-NoProfile', '-Command', tidy], capture_output=True, text=True, creationflags=0x08000000).stdout.strip())
        os.remove(HOME + '/pause')
print('Town.raw says:', open(W + '/Town.raw').read() if os.path.exists(W + '/Town.raw') else 'GONE')
