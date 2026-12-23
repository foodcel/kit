# Where a Studio's time goes between the last word of one job and the first word of the next, from Studio's own logs. Starts nothing.
# usage: turnover.py <part of the folder's name, like n1798049230> [HH:MM from, UTC]      it shows times and counts only, never a line of a log
import glob, os, re, sys
word = sys.argv[1].encode(); since = (sys.argv + ['00:00'])[2].replace(':', '')
EVENTS = [('word', re.compile(rb'\] (KIT[0-9a-f]+)\|(\d+)\|(\w+)\|')), ('open', re.compile(rb'HeadlessMcp\] Opened (?!place session).* in headless session')), ('close', re.compile(rb'HeadlessMcp\] Closed')),
          ('started', re.compile(rb"HeadlessMcp\] Started a playtest of")), ('stopped', re.compile(rb"HeadlessMcp\] Stopped a headless playtest's DataModel"))]
rows = []; busy = {'play': 0.0, 'turn': 0.0}; jobs = 0; studios = 0
for path in glob.glob(os.environ['LOCALAPPDATA'] + '/Roblox/logs/*_Studio_*_last.log'):
    m = re.search(r'_(\d{8})T(\d{4})\d\dZ_', path)
    if not m or m[2] < since or os.path.getmtime(path) < 0: continue
    data = open(path, 'rb').read()
    if word not in data: continue
    studios += 1; at = []
    for line in data.split(b'\n'):
        for kind, rx in EVENTS:
            if b'HeadlessMcp' not in line and b'KIT' not in line: break
            if hit := rx.search(line):
                try: t = float(line.split(b',')[1])
                except (IndexError, ValueError): break
                at.append((t, kind, hit)); break
    job = None  # name, first word, last word, had it a game
    after = []
    for t, kind, hit in at:
        if kind != 'word':
            after.append((t, kind)); continue
        name = hit[1]
        if job and job['name'] != name:
            jobs += 1; tail = [e for e in after if e[0] >= job['last']]; first = lambda k: next((x for x, y in tail if y == k), None); last = lambda k: next((x for x, y in reversed(tail) if y == k), None)
            r = {'game': job['game'], 'late': (first('started') or job['last']) - job['last'], 'stopped': last('stopped'), 'close': last('close'), 'open': last('open'), 'from': job['last'], 'next': t, 'whole': t - job['last'], 'long': job['last'] - job['first']}
            rows.append(r); busy['turn'] += r['whole']; busy['play'] += r['long']; job = None
        if job is None: job = {'name': name, 'first': t, 'last': t, 'game': False}; after = []
        job['last'] = t; job['game'] |= any(k in ('started', 'stopped') for _, k in after)
        if any(k == 'started' for _, k in after): job['game'] = True
    # a game whose playtest began before its first word: seen at the stop
def mid(v): v = sorted(v); return f'{v[len(v) // 2]:5.2f} middle {v[int(len(v) * .9)]:6.2f} at 90 %' if v else '-'
print(f'{studios} Studios, {jobs} turns, words of jobs {busy["play"]:.0f} s, between jobs {busy["turn"]:.0f} s')
for name, pick in (('after a game, new place', lambda r: r['stopped'] and r['open']), ('after a game, same place', lambda r: r['stopped'] and not r['open']), ('after edits only, new place', lambda r: not r['stopped'] and r['open']), ('nothing in between', lambda r: not r['stopped'] and not r['open'])):
    these = [r for r in rows if pick(r)]
    if not these: continue
    print(f'\n{name}: {len(these)} turns, whole {mid([r["whole"] for r in these])}')
    if these[0]['stopped']:
        print('   answer -> Studio says the game has started', mid([r['late'] for r in these])); print('   -> the game is stopped                     ', mid([r['stopped'] - r['from'] - r['late'] for r in these]))
    if these[0]['open']:
        base = lambda r: r['stopped'] or r['from']
        shut = [r for r in these if r['close']]
        print('   -> closed                                  ', mid([r['close'] - base(r) for r in shut])); print('   -> the next place is open                  ', mid([r['open'] - r['close'] for r in shut]))
    print('   -> first word of the next job              ', mid([r['next'] - (r['open'] or r['stopped'] or r['from']) for r in these]))
