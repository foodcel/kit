# Runs every piece of code in both worlds, Lune on the file and Studio's Edit world on a copy of it, and counts same / refused / lies.
# usage: compare.py [pieces|attack] [studio]      studio = ask Studio again (one turn, about 20 s); else its last answers are used
import sys, os, json, re, shutil, subprocess, time
HERE = os.path.dirname(os.path.abspath(__file__)).replace('\\', '/') + '/'; TMP = 'C:/tmp/kit-new/short-file/'; MAPS = ('rich', 'bare')      # never the real map: Studio uploads texture packs of its surfaces by itself
read = lambda p: open(p, encoding='utf8', newline='').read()
def pieces(f): return [(n.strip(), c) for n, c in re.findall(r'^--# (.*?)\r?\n(.*?)(?=^--# |\Z)', read(HERE + f + '.lua').replace('\r\n', '\n'), re.S | re.M)]
def lune(place, **job):
    j, o = TMP + f'job-{os.getpid()}.json', TMP + f'out-{os.getpid()}.json'
    with open(j, 'w', encoding='utf8') as f: json.dump({'here': HERE, **job}, f)
    r = subprocess.run(['lune', 'run', HERE + 'file.luau', '--', place, j, o], capture_output=True, text=True, encoding='utf8', timeout=50)
    if r.returncode: raise OSError(r.stderr[-800:])
    d = json.loads(read(o)); os.remove(j); os.remove(o); return d
def studio(jobs):
    "jobs: [(place, codes, print?, api?)] in one Studio; gives one answer each"
    sys.path[:0] = [os.path.dirname(HERE[:-1])]
    from probe import Warm, turn
    for place, *_ in jobs:
        n = lune(place, mode='plain', pieces=['local n = 0 for _, d in game:GetDescendants() do if d.ClassName == "SurfaceAppearance" or d.ClassName == "MaterialVariant" then n += 1 end end return n'])['values'][0]
        if n != '0': raise SystemExit(f'{place}: {n} surfaces: not in a Studio, it could upload texture packs')
    out = []; long = lambda s: '[=====[\n' + s + ']=====]'
    with turn(gb=1.8, minutes=2, who='short-file'), Warm('file', minutes=2) as S:
        for n, (place, codes, pr, api) in enumerate(jobs):
            p = f'{TMP}open-{os.getpid()}-{n}.rbxl'; shutil.copyfile(place, p)
            i = json.loads(S.L.fly('open_place', studio_id=S.host, file_path=p.replace('/', '\\')).wait())['studio_id']
            while 'not connected' in S.L.lua(i, 'return 1').wait(): time.sleep(.05)
            head = f'local SHOW = (function()\n{read(HERE + "show.luau")}\nend)()\nlocal PRINT = (function()\n{read(HERE + "print.luau")}\nend)()\nlocal PIECES, WANT = {long(json.dumps(codes))}, {{print = {str(pr).lower()}, api = {str(api).lower()}}}\n'
            t = S.L.lua(i, head + read(HERE + 'studio.lua')).wait(90)
            try: out.append(json.loads(t))
            except ValueError: print('Studio said:', t[-700:]); out.append(None)
            S.L.fly('close_place', studio_id=i).wait(); os.remove(p)
    return out
def judge(s, l): return 'refused' if l.startswith('REFUSED') else 'same' if s == l else 'LIE'
def main():
    what = 'attack' if 'attack' in sys.argv else 'pieces'; P = pieces(what); codes = [c for _, c in P]; keep = TMP + what + '-studio.json'; bad = 0
    if 'studio' in sys.argv:
        with open(keep, 'w', encoding='utf8') as f: json.dump(dict(zip(MAPS, studio([(TMP + m + '.rbxl', codes, False, False) for m in MAPS]))), f)
    S = json.loads(read(keep)); assert all(len(S[m]['values']) == len(P) for m in MAPS), 'the pieces changed: run with studio'
    for m in MAPS:
        for mode in ('plain', 'guard'):
            v = lune(TMP + m + '.rbxl', pieces=codes, mode=mode)['values']; r = [judge(s, l) for s, l in zip(S[m]['values'], v)]
            print(f"{m}, {mode}: {len(P)} pieces, " + ', '.join(f'{r.count(k)} {k}' for k in ('same', 'refused', 'LIE')))
            with open(f'{TMP}{what}-{m}-{mode}.txt', 'w', encoding='utf8') as f:
                for (n, _), s, l, k in zip(P, S[m]['values'], v, r): f.write(f'{k:8}{n}\n    studio {s[:600]}\n    file   {l[:600]}\n')
            if mode == 'guard': bad += r.count('LIE')
    return bad
if __name__ == '__main__': sys.exit(1 if main() else 0)
