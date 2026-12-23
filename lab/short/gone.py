# How soon is a windowless game gone? Studio refuses `start_stop_play` for 1.0 s after its line "Started a playtest" (269 of 272 games): does `close_place`?
# usage: gone.py [rounds]       one Studio, each way in turn; times in seconds from that line, or from the first word the server's world could say
import sys, os, time; sys.path[:0] = [os.path.dirname(os.path.abspath(__file__)), os.path.dirname(os.path.dirname(os.path.abspath(__file__))) + '/fit']
import job, probe
from turn import turn
now = time.perf_counter; ROUNDS = int((sys.argv + ['3'])[1])
def mcp(word): return lambda k, x: k == 'HeadlessMcp' and x.startswith(word)
def ask(s, tool, a, line, gap, **args):
    "asks until it is taken; gives the refusals with their times, and when the log says it is done"
    said = []
    while True:
        t = now(); c = s.L.fly(tool, studio_id=s.id, **args)
        done = s.log.find(a, mcp(line), 30, c)
        if done: return said, done[0]
        said.append((t, c.t1, c.text[:60]))
        if len(said) > 400 or "hasn't" not in c.text and 'busy' not in c.text: print('   ???', c.text[:160]); return said, (s.log.find(a, mcp(line), 5) or (0,))[0]
        time.sleep(gap)
with turn(gb=1.8, minutes=4, who='hub', core=True), job.Studio('gone', switches='fps60+norest') as s:
    for n in range(ROUNDS):
        for way in ('stop', 'close at the line', 'close from the start'):
            s.open(probe.PLACES['small']); a = len(s.log.lines); t = now(); start = s.L.fly('start_stop_play', studio_id=s.id, is_start=True)
            first = s.log.find(a, mcp('Started a headless playtest on port'), 30)[0]
            if way != 'close from the start': line = s.log.find(a, mcp('Started a playtest of'), 30)[0]
            if way == 'stop':
                no, _ = ask(s, 'start_stop_play', a, 'Stopped the playtest of', .01, is_start=False); mid = now(); no2, end = ask(s, 'close_place', a, 'Closed headless session ' + s.id, .01)
            else: no, end = ask(s, 'close_place', a, 'Closed headless session ' + s.id, .01)
            line = s.log.find(a, mcp('Started a playtest of'), 1)[0]
            print(f'{way:21} line {line - t:.2f} after the start was asked for; closed {end - line:5.2f} s after the line; {len(no)} refusals' + (f', the first took {no[0][1] - no[0][0]:.2f} s: {no[0][2]!r}, the last one came back {no[-1][1] - line:.2f} s after the line' if no else '') + f'; the start itself was answered {(start.t1 or 0) - line:.2f}', flush=True)
            s.id = None; s.ready = None
