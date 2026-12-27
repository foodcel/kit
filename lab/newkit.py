"""A new kit.exe is put in while a job plays (F396): do the jobs that come next wait for the last one that plays?
python -I -X utf8 lab/newkit.py <exe> <empty folder>       about 60 s, 3 GB. Right: `next` begins under the old kit, then the new one takes over by itself or
with the job `last`, and nobody loses a job. Red when the old kit stops the line at once (`next` then begins under the new one), or never goes."""
import json, os, shutil, subprocess, sys, threading, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from turn import turn
exe, here = sys.argv[1], os.path.abspath(sys.argv[2]); assert not os.path.exists(here), 'an empty folder, please'
os.makedirs(here + '/home'); shutil.copy2(exe, here + '/kit.exe'); shutil.copy2(os.path.dirname(os.path.abspath(__file__)) + '/saved.rbxl', here + '/P.rbxl')
env = {**os.environ, 'KIT_HOME': here + '/home', 'ROOM_THREAD_ID': 'newkit'}; seen = []; over = threading.Event()
def kit(name, wait): return subprocess.Popen([here + '/kit.exe', 'do', 'P.rbxl', f'--@ job {name}\n--@ server\ntask.wait({wait}) return "{name}"\n'], cwd=here, env=env, stdout=subprocess.PIPE, text=True, encoding='utf-8')
def now():
    try: return json.load(open(here + '/home/now.json', encoding='utf-8'))
    except (OSError, ValueError): return {}
def watch(): # which kit works, and since when
    while not over.wait(0.1):
        e = os.path.basename(now().get('exe', ''))
        if e and (not seen or seen[-1][1] != e): seen.append((time.time(), e))
def until(what, most):
    end = time.time() + most
    while time.time() < end and not what(): time.sleep(0.1)
threading.Thread(target=watch, daemon=True).start()
with turn(gb=2.6, minutes=5, who='newkit', core=True):
    try:
        first = kit('first', 25); until(lambda: any(s.get('job') == 1 and s['state'] == 'plays' for s in now().get('studios', [])), 90)
        os.rename(here + '/kit.exe', here + '/was.exe'); shutil.copyfile(exe, here + '/new.exe'); os.rename(here + '/new.exe', here + '/kit.exe'); put = time.time()
        time.sleep(3); mid = kit('next', 1); a, b = first.communicate(timeout=120)[0], mid.communicate(timeout=120)[0]
        time.sleep(4); c = kit('last', 1).communicate(timeout=120)[0]
    finally: over.set(); open(here + '/home/pause', 'w').close()
day = [json.loads(l) for f in os.listdir(here + '/home/days') for l in open(f'{here}/home/days/{f}', encoding='utf-8')]; t = {j['title']: j for j in day}
change = seen[1][0] if len(seen) > 1 else 0; began = {n: t[n]['began'] / 1000 for n in t}
good = all(' OK' in x for x in (a, b, c)) and len(seen) == 2 and began['next'] < change < began['last'] and change > t['first']['ended'] / 1000 and all(j['tries'] == 1 for j in day)
print('right' if good else 'WRONG', f'| after the new exe came: `next` was sent at 3 s and began at {began["next"] - put:.1f}, the last old job ended at {max(t["first"]["ended"], t["next"]["ended"]) / 1000 - put:.1f}, the new kit was there at {change - put:.1f}, `last` began at {began["last"] - put:.1f} | kits seen {len(seen)}, tries {[j["tries"] for j in day]}'); sys.exit(not good)
