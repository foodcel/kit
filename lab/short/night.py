# The deciding numbers: the way before (bench.py) against kit itself (real.py: src/ in a real Studio) for every kind of job, one Studio at a time.
# usage: night.py [runs] [HH:MM end] [alone] [kind size ...]      results: C:/tmp/kit-new/short/night.out; the last lines are the table
# It starts nothing within 75 s of the end; each program ends its own Studio after its own minutes, so nothing is ever killed from outside.
import sys, os, re, subprocess, time
HERE = os.path.dirname(os.path.abspath(__file__)); OUT = 'C:/tmp/kit-new/short/night.out'; SCRATCH = 'C:/tmp/kit-new/short/'
args = [a for a in sys.argv[1:] if a != 'alone']; runs = int((args + ['10'])[0]); clock = (args + ['', ''])[1]; pick = args[2:]; alone = ['alone'] if 'alone' in sys.argv else []
end = time.time() + 3600
if clock: h, m = map(int, clock.split(':')); n = time.localtime(); end = time.mktime((n.tm_year, n.tm_mon, n.tm_mday, h, m, 0, 0, 0, -1))
KINDS = [tuple(k.split('-')) for k in pick] or [('a', 'small'), ('c', 'small'), ('d', 'big'), ('a', 'big'), ('e', 'small'), ('e2', 'small'), ('f', 'small'), ('f', 'big')]
def mid(v): v = sorted(v); return f'{v[len(v) // 2]:6.2f} middle {v[-1]:6.2f} slowest'
table = []
with open(OUT, 'w', encoding='utf8') as out:
    def step(*cmd):
        if end - time.time() < 75: print('left out, the time is over:', *cmd[:3], file=out, flush=True); return ''
        t = time.time(); print(f"\n######## {time.strftime('%H:%M:%S')}", *cmd[:3], file=out, flush=True)
        said = subprocess.run([sys.executable, '-I', '-u', '-X', 'utf8', f'{HERE}/{cmd[0]}', *cmd[1:], *alone], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, encoding='utf8', errors='replace')
        print(said.stdout, f'######## {time.time() - t:.0f} s, code {said.returncode}', file=out, flush=True); return said.stdout
    for kind, size in KINDS:
        n = runs if size == 'small' else max(1, runs // 2)
        if m := re.search(r'^RESULT (.*)', step('bench.py', kind, size, str(n)), re.M): table.append(m[1])
        # kit itself: the job stands n + 1 times in one file; the first one opens the place, for the others the job before must first be cleared away
        text = open(f'{HERE}/jobs/{kind}.luau', encoding='utf8').read(); f = f'{SCRATCH}night-{kind}.luau'
        with open(f, 'w', encoding='utf8') as o: [print(f'--@ job {k}\n{text}', file=o) for k in range(n + 1)]
        said = step('real.py', 'play::real', size, f); good = len(re.findall(r'^\d+ OK$', said, re.M))
        rows = [tuple(map(float, r)) for r in re.findall(r'^ready after ([\d.]+) s, over after ([\d.]+) s, ([\d.]+) core-s', said, re.M)][1:]
        if rows: table.append(f'{kind} {size} kit    | answer, the place lies ready {mid([o - r for r, o, _ in rows])} | from answer to answer {mid([o for _, o, _ in rows])} | core-s {mid([c for *_, c in rows])} | {len(rows)} runs, {good} of {n + 1} OK')
    print('\n######## THE TABLE, seconds', *table, sep='\n', file=out)
print(*table, sep='\n')
