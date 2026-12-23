# The deciding numbers: the way before (bench.py) against kit itself (real.py) for every kind of job, one call at a time.
# usage: night.py [runs] [HH:MM end] [alone] [exe=kit.exe] [kind-size ...]      results: C:/tmp/kit-new/short/night.out; the last lines are the table
# It starts nothing within 75 s of the end; each program ends its own Studio after its own minutes, so nothing is ever killed from outside.
import sys, os, re, subprocess, time
HERE = os.path.dirname(os.path.abspath(__file__)); OUT = 'C:/tmp/kit-new/short/night.out'
args = [a for a in sys.argv[1:] if a != 'alone' and '=' not in a]; exe = [a for a in sys.argv if a.startswith('exe=')]; runs = int((args + ['10'])[0]); clock = (args + ['', ''])[1]; pick = args[2:]; alone = ['alone'] if 'alone' in sys.argv else []
end = time.time() + 3600
if clock: h, m = map(int, clock.split(':')); n = time.localtime(); end = time.mktime((n.tm_year, n.tm_mon, n.tm_mday, h, m, 0, 0, 0, -1))
KINDS = [tuple(k.split('-')) for k in pick] or [('a', 'small'), ('c', 'small'), ('d', 'big'), ('a', 'big'), ('e', 'small'), ('e2', 'small'), ('f', 'small'), ('f', 'big')]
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
        if m := re.search(r'^RESULT (.*)', step('real.py', size, f'runs={n}', f'{HERE}/jobs/{kind}.luau', *exe), re.M): table.append(m[1])
    print('\n######## THE TABLE, seconds', *table, sep='\n', file=out)
print(*table, sep='\n')
