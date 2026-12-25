"""When memory is short a running game gives back what it does not touch (F361). Does it still play the same?
python -I -X utf8 pack.py <kit.exe> <folder for the homes> <place> <job> [pairs] [GB to book]
The same job at the same moment in several homes: half of them have room, the others are told by the file `floor` that more memory shall stay
free than the PC has, so kit packs their game as soon as it has loaded. What each Studio holds then, how long the job runs, what it says last."""
import json, os, statistics, subprocess, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from turn import turn
exe, root, place, job = sys.argv[1:5]; pairs = int(sys.argv[5]) if len(sys.argv) > 5 else 2; gb = float(sys.argv[6]) if len(sys.argv) > 6 else pairs * 3
text = open(job, encoding='utf8').read()
def read(path):
    try: return json.load(open(path, encoding='utf8'))
    except (OSError, ValueError): return None
homes = {f'{root}/{how}{i}': how for i in range(pairs) for how in ('room', 'short')}; held, new, done = {h: [] for h in homes}, {}, {}
for h, how in homes.items():
    os.makedirs(h, exist_ok=True)
    if os.path.exists(h + '/pause'): os.remove(h + '/pause')
    if how == 'short': open(h + '/floor', 'w').write('60')
    new[h] = set(os.listdir(h + '/jobs')) if os.path.isdir(h + '/jobs') else set()
with turn(gb=gb, minutes=6, who='lead, packed games'):
    t = time.time()
    for h in homes:
        f = h + '/job.luau'; open(f, 'w', encoding='utf8', newline='\n').write(f'{text.rstrip()}\n-- {time.time()}\n')
        subprocess.Popen([exe, 'do', place, f], env={**os.environ, 'KIT_HOME': h}, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, creationflags=0x08000000)
    while len(done) < len(homes) and time.time() - t < 340:
        time.sleep(1)
        for h in homes.keys() - done.keys():
            held[h] += [s['gb'] for s in (read(h + '/now.json') or {}).get('studios', []) if s['state'] == 'plays']
            its = [n for n in (os.listdir(h + '/jobs') if os.path.isdir(h + '/jobs') else []) if n not in new[h]]
            if its and (a := read(f'{h}/jobs/{its[0]}/answer.json')): done[h] = its[0], a
    for h in homes: open(h + '/pause', 'w').close()
for h, how in sorted(homes.items(), key=lambda p: p[1]):
    if h not in done: print(f'{how:5} NO ANSWER'); continue
    n, a = done[h]; late = held[h][len(held[h]) // 2:] or [0]
    book = [json.loads(l) for d in os.listdir(h + '/days') for l in open(f'{h}/days/{d}', encoding='utf8') if f'"job":{n},' in l]; r = book[-1] if book else {}
    said = [str(p['value']) for p in a['parts'] if p.get('value')]
    print(f"{how:5} {a['verdict']:4} ran {a['ms'] / 1000:5.1f} s, held {max(held[h] or [0]):.2f} GB at most, {statistics.median(late):.2f} in its second half, packed {r.get('packed')} | {max(said, key=lambda v: 'deaths' in v)[:170] if said else a['why'][:170]}")
