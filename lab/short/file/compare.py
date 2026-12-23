# Runs every piece of code in both worlds, Lune on the file and Studio's Edit world on a copy of it, and counts same / refused / lies.
# usage: compare.py pieces|attack [studio]      studio = ask Studio again (one turn, about 20 s); else its last answers are used
#        compare.py save | times <place> | api
# The places come first: rich.lua in a Studio (saved as TMP/rich.rbxl), `lune run bare.luau -- TMP/bare.rbxl`
import sys, os, json, re, shutil, subprocess, time
HERE = os.path.dirname(os.path.abspath(__file__)).replace('\\', '/') + '/'; TMP = 'C:/tmp/kit-new/short-file/'; MAPS = ('rich', 'bare')      # never the real map: Studio uploads texture packs of its surfaces by itself
LUNE = os.path.expanduser('~/.rokit/tool-storage/lune-org/lune/0.11.0/lune.exe')      # the program itself: the `lune` on the PATH is rokit's starter, which costs time
CALLBACKS = 'OnInvoke OnServerInvoke OnClientInvoke ProcessReceipt OnIncomingMessage OnBubbleAdded OnChatWindowAdded ShouldDeliverCallback'.split()      # Studio's own list of members leaves these out
BIG = 'plain' if os.path.exists(TMP + 'plain.rbxl') else 'bare'      # 19 MB, generated, no surfaces
read = lambda p: open(p, encoding='utf8', newline='').read()
def pieces(f): return [(n.strip(), c) for n, c in re.findall(r'^--# (.*?)\r?\n(.*?)(?=^--# |\Z)', read(HERE + f + '.lua').replace('\r\n', '\n'), re.S | re.M)]
def lune(place, **job):
    j, o = TMP + f'job-{os.getpid()}.json', TMP + f'out-{os.getpid()}.json'
    with open(j, 'w', encoding='utf8') as f: json.dump({'here': HERE, **job}, f)
    r = subprocess.run([LUNE, 'run', HERE + 'file.luau', '--', place, j, o], capture_output=True, text=True, encoding='utf8', timeout=50)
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
def dump(f, d):
    with open(TMP + f, 'w', encoding='utf8') as h: json.dump(d, h)
def pieces_or_attack(what):
    P = pieces(what); codes = [c for _, c in P]; keep = what + '-studio.json'; bad = 0
    if 'studio' in sys.argv: dump(keep, [codes, studio([(TMP + m + '.rbxl', codes, False, False) for m in MAPS])])
    old, S = json.loads(read(TMP + keep)); assert old == codes, 'the pieces changed: run with studio'
    for m, answer in zip(MAPS, S):
        for mode in ('plain', 'guard'):
            v = lune(TMP + m + '.rbxl', pieces=codes, mode=mode)['values']; r = [judge(s, l) for s, l in zip(answer['values'], v)]
            print(f"{m}, {mode}: {len(P)} pieces, " + ', '.join(f'{r.count(k)} {k}' for k in ('same', 'refused', 'LIE')))
            with open(f'{TMP}{what}-{m}-{mode}.txt', 'w', encoding='utf8') as f:
                for (n, _), s, l, k in zip(P, answer['values'], v, r): f.write(f'{k:8}{n}\n    studio {s[:900]}\n    file   {l[:900]}\n')
            if mode == 'guard': bad += r.count('LIE')
    return bad
def save():
    "the same edit twice: by Studio on the original, by Lune in the file. Then Studio reads every property of every instance in both"
    jobs = []
    for m, edit in (('rich', 'workspace.House.Wall.Transparency = .5 return 1'), (BIG, 'local s = game.ServerScriptService:FindFirstChildWhichIsA("LuaSourceContainer", true) s.Source = "print(2)" return 1')):
        a, b = TMP + m + '.rbxl', TMP + m + '-saved.rbxl'; assert lune(a, mode='guard', pieces=[edit], save=b)['values'] == ['1']; jobs += [(a, [edit], True, False), (b, [], True, False)]
    r = studio(jobs); dump('save-studio.json', r); bad = 0
    for k in (0, 2):
        a, b = r[k], r[k + 1]; d = sorted(x for x in a['print'].keys() | b['print'].keys() if a['print'].get(x) != b['print'].get(x)); bad += len(d)
        print(f"{jobs[k][0]}: {len(a['print'])} properties of classes compared, {len(d)} differ"); [print('   ', x, '|', a['detail'].get(x), '|', b['detail'].get(x)) for x in d]
    return bad
def times(place):
    "10 whole jobs, process start included: ask, and edit + save"
    ask = 'local n = 0 for _, r in {game.ReplicatedStorage, game.ServerScriptService} do for _, d in r:GetDescendants() do if d:IsA("LuaSourceContainer") and d.Source:find("TODO", 1, true) then n += 1 end end end return n'
    edit = 'local s = game.ServerScriptService:FindFirstChildWhichIsA("LuaSourceContainer", true) s.Source = "print(2)" return 1'
    print(place, 'free GB and load now:', subprocess.run(['powershell', '-NoProfile', '-Command', '(Get-CimInstance Win32_Processor).LoadPercentage'], capture_output=True, text=True).stdout.strip(), '% of all cores')
    for name, code, out in (('ask', ask, None), ('edit and save', edit, TMP + 'times.rbxl')):
        rows = []
        for _ in range(10): t = time.perf_counter(); c = lune(place, pieces=[code], mode='guard', **({'save': out} if out else {})); rows.append({'whole': time.perf_counter() - t, **c['clock']}); assert not c['values'][0].startswith('REFUSED'), c['values']
        mid = lambda k: sorted(r[k] for r in rows)[5]
        print(f'  {name}: ' + ', '.join(f"{k} {mid(k):.3f} / {max(r[k] for r in rows):.3f}" for k in ('whole', 'total', 'read', 'parse', 'answer', 'make', 'write') if k in rows[0]) + '   (s, middle / slowest of 10)')
def main():
    if 'save' in sys.argv: return save()
    if 'times' in sys.argv: return times(sys.argv[-1])
    if 'api' in sys.argv:      # the names Studio knows: again after each new Studio
        with open(HERE + 'names.txt', 'w', encoding='utf8', newline='\n') as f: f.write('\n'.join(studio([(TMP + 'rich.rbxl', [], False, True)])[0]['names'] + CALLBACKS) + '\n')
        return 0
    return pieces_or_attack('attack' if 'attack' in sys.argv else 'pieces')
if __name__ == '__main__': sys.exit(1 if main() else 0)
