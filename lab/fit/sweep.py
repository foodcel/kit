# What does each set of flags cost or save? ONE Studio at a time: for each set a new one, a few small games and edits, there and back again (A B C C B A),
# so that a PC that gets busier does not favour anybody. usage: sweep.py fps60+noskills fps60+noskills+sleep0 ... [kinds=play small,edit small] [n=2]
#   about 45 s for each set and turn, 1.7 GB
import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from fit import *
o=dict(a.split('=',1) for a in sys.argv[1:] if '=' in a); sets=[a for a in sys.argv[1:] if '=' not in a]; ks=o.get('kinds','play small,edit small').split(','); n=int(o.get('n',2)); [flags.exe(s) for s in sets if s!='-']
out={s:[] for s in sets}; idle={s:[] for s in sets}
with turn(gb=1.7,minutes=min(15,len(sets)*2*1.2+1),who='fit sweep'):
    with Fleet(2.2,16) as F:
        for s in sets+sets[::-1]:
            cfg={} if s=='-' else {'flags':s}
            if F.S: F.S[0].end(); F.S[0].cfg=cfg; F.S[0].warm()
            else: F.grow(1,[cfg])
            x=F.S[0]; time.sleep(1)
            for k in ks*n:
                ph=[]; t=[time.time(),secs(x.pi.p)]
                def mark(name): a=[time.time(),secs(x.pi.p)]; ph.append((name,a[0]-t[0],a[1]-t[1])); t[:]=a
                try: i=x.job(len(out[s]),k,random.randint(1000,9999),mark); x.close(i); mark('close')
                except Bad as e: say(f'FAULT with {s}: {k}: {e}'); x.end(); x.warm(); continue
                out[s].append((k,ph)); idle[s].append(x.mem()[0])
for s in sets:
    for k in ks:
        q=[ph for kk,ph in out[s] if kk==k]
        if q: print(f'{s:34} {k:10} {len(q)} jobs, all {top([sum(p[1] for p in ph) for ph in q]):5.2f} s {top([sum(p[2] for p in ph) for ph in q]):5.2f} core-s |',' '.join(f'{name} {top([p[1] for ph in q for p in ph if p[0]==name]):.2f}/{top([p[2] for ph in q for p in ph if p[0]==name]):.2f}' for name in [p[0] for p in q[0]] if name not in ('copy','edit','one line')),f'| {max(idle[s]):.2f} GB after')
