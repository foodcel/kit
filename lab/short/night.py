# The deciding numbers, with the PC alone: old against new for every kind of job, 10 runs each, then the same jobs through kit itself (src/play.rs).
# usage: night.py [runs] [minutes at most]      results: C:/tmp/kit-new/short/night.out      takes about 22 minutes with 10 runs
import sys, os, subprocess, time
HERE = os.path.dirname(os.path.abspath(__file__)); runs = (sys.argv[1:] + ['10'])[0]; end = time.time() + 60 * float((sys.argv[2:] + ['24'])[0]); OUT = 'C:/tmp/kit-new/short/night.out'
STEPS = [['bench.py', k, size, runs] for k, size in (('a', 'small'), ('c', 'small'), ('e', 'small'), ('e2', 'small'), ('f', 'small'), ('a', 'big'), ('d', 'big'), ('f', 'big'))]
STEPS += [['many.py', 'a', '1'], ['many.py', 'a', '2'], ['many.py', 'c', '1'], ['many.py', 'c', '2']]
STEPS += [['real.py', 'play::real', size, *[f'{HERE}/jobs/{k}.luau' for k in kinds for _ in range(int(runs))]] for size, kinds in (('small', ('a', 'c', 'f')), ('big', ('a', 'd')))]
with open(OUT, 'a', encoding='utf8') as out:
    for step in STEPS:
        left = end - time.time(); t = time.time(); print(f"\n######## {time.strftime('%H:%M:%S')} {' '.join(step[:4])}", file=out, flush=True)
        if left < 100: print('left out: the time is over', file=out, flush=True); continue
        # each program ends its own Studios after its own minutes, so nothing here is ever killed from outside
        code = subprocess.run([sys.executable, '-I', '-u', '-X', 'utf8', f'{HERE}/{step[0]}', *step[1:]], stdout=out, stderr=out).returncode
        print(f'######## {time.time() - t:.0f} s, code {code}', file=out, flush=True)
