# Which number has an empty Studio of ours on the link? Many small questions at once are a mark: only the log of the asked Studio counts them.
# usage: whoami.py       two Studios of ours, one is the stranger: how many messages does each log count, how long does it take, do both still open?
import re, sys, os, time; sys.path[:0] = [os.path.dirname(os.path.abspath(__file__)), os.path.dirname(os.path.dirname(os.path.abspath(__file__))) + '/fit']
import flags, job, probe
from turn import turn
now = time.perf_counter; flags.SETS['socket'] = {'DFLogWebSocketTrace': '7'}
def studio(name): return job.Studio(name, switches='fps60+norest+socket')
def heard(s): return open(s.log.f.name, 'rb').read().count(b'WebSocketTrace] ws: 1 received')
with turn(gb=3.6, minutes=3, who='hub', core=True), studio('who1') as a, studio('who2') as b:
    for many in (1, 10, 20, 40, 20, 20):
        was = heard(a), heard(b); t = now(); calls = [a.L.fly('get_studio_state', studio_id=a.host) for _ in range(many)]; first = calls[0].wait(); [c.wait() for c in calls]; t = now() - t
        n = []
        for wait in (0, .02, .1): time.sleep(wait); n.append(heard(a) - was[0])
        print(f'{many:3} questions: {t * 1000:.0f} ms, {first[:40]!r}; the asked one counts {n} after 0, 20 and 120 ms, the other one {heard(b) - was[1]}', flush=True)
    was = heard(a); [a.L.studios() for _ in range(20)]; print('20 lists asked:', heard(a) - was, 'messages')
    there = [x['id'] for x in a.L.studios()]; print('both still on the list:', a.host in there, b.host in there)
    for s in (a, b): t = now(); s.open(probe.PLACES['small']); print(f'open after it: {now() - t:.2f} s')
