# (g) ten jobs of one agent on the same place, sent at once: one Studio after the other job, or two Studios that take turns? usage: many.py <kind> <studios 1|2> [jobs]
import sys, os; sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from job import *
import queue, contextlib
@contextlib.contextmanager
def each(them):
    with contextlib.ExitStack() as x: yield [x.enter_context(t) for t in them]
kind, n = sys.argv[1], int(sys.argv[2]); jobs = int((sys.argv[3:] + ['10'])[0]); TEXT = open(f'{LAB}/short/jobs/{kind}.luau', encoding='utf8').read(); P = raw.HERE + 'saved.rbxl'
with turn(gb=(1.2 if kind == 'a' else 1.7) * n, minutes=3, who='short'), each(Studio(f'many{k}', minutes=4) for k in range(n)) as SS:
    for S in SS: S.open(P)
    c0 = sum(S.J.cpu() for S in SS); t = now(); q = queue.Queue(); [q.put(k) for k in range(jobs)]; done = []
    def work(S):
        while True:
            try: q.get_nowait()
            except queue.Empty: return
            a = S.run(P, TEXT, again=q.qsize() > 0); done.append((now() - t, a['word']))
    ts = [threading.Thread(target=work, args=(S,)) for S in SS]; [x.start() for x in ts]; [x.join() for x in ts]
    print(f"{jobs} x {kind}, {n} Studio(s): answers at", ' '.join(f'{x:.2f}' for x, _ in done), {w for _, w in done}, end=' '); [S.behind and S.behind.join() for S in SS]
    print(f'| all closed {now() - t:.2f} s, {(sum(S.J.cpu() for S in SS) - c0) / jobs:.2f} core-s a job')
