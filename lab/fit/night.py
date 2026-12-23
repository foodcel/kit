# The hour when the owner gives the PC alone: how many Studios fit, what stops them, what helps there. Ends everything by itself at the end time.
#   night.py 01:10 word=yes      from now until 01:10; about 35 minutes for all of it, a shorter time leaves out the last parts
#   night.py try                 the small try by day: 1 and 2 Studios, one lever, 2.6 GB for 7 minutes at most
# 1. the climb: 2, 4, 6 ... Studios, `sec` seconds each, until free memory falls under `low` GB, no more fit, or two steps brought under 3 % more
# 2. back down past the best step with other jobs: is it the best again?   3. each lever at the best step, half against half, then the halves change places
# 4. all Studios at once, there and back: below normal priority against normal, 4 processors for each
# Results: rs/night.json, written after each run. All starts stop when a sign-in hangs (is the PC signed out?), the climb when more jobs fail than Studios work.
import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from fit import *
def main():
    o=dict(x.split('=',1) for x in sys.argv[2:])
    if sys.argv[1]=='try': o={'steps':'1,2','sec':'15'}|o; end=None
    else:
        h,m=map(int,sys.argv[1].split(':')); n=time.localtime(); end=time.mktime((n.tm_year,n.tm_mon,n.tm_mday,h,m,0,0,0,-1)); end+=86400*(end<time.time())
        assert end-time.time()<=3*3600,'the end time is more than 3 hours away: is it right?'
        if o.get('word')!='yes': sys.exit("needs the owner's word: add word=yes when he gave the PC")
    # one small booking for the whole time: the desk sees the real free memory anyway, and nobody can get in between two steps and end the hour
    with turn(gb=2.6,minutes=(end-time.time())/60 if end else 7,who='night climb',wait_minutes=60 if not end else 5): climb(end or time.time()+7*60,o)
def climb(end,o):
    left=lambda: end-time.time(); steps=[int(x) for x in o.get('steps','2,4,6,8,10,12,14,16,18,20,22,24').split(',')]; sec=float(o.get('sec',75)); low=float(o.get('low',2)); one=float(o.get('gb',1)); cfg={'flags':o.get('flags','fps60+norest')}
    levers=[x.split('=',1) for x in o.get('levers','close=save,flags=fps60+norest+thr4').split(',')]; out=[]; done=[]; best=flat=0
    print(time.strftime('%d %b %H:%M:%S'),' '.join(sys.argv[1:]),f'| {left()/60:.0f} minutes | free',[round(x,1) for x in room()],flush=True)
    with Fleet(max(steps)*1.4,left()/60+6) as F:          # its own alarm rings later: at the end time nobody may be in the middle of a sign-in
        took=lambda: top(F.starts,.9) or 12
        def step(what,n,cfgs=(cfg,),s=sec):
            "n Studios work `s` seconds, the odd ones with the second way; None: no time, no memory, no start any more"
            nonlocal one
            changed=[x for x in F.S[:n] if x.cfg.get('flags')!=cfgs[x.k%len(cfgs)].get('flags')]; more=max(0,n-len(F.S))
            if F.halt: print('not done, no start any more:',what,n); return
            if left()<s+(more+len(changed))*took()+45: print('not done, the time is up:',what,n,flush=True); return
            if more and min(room()[0],room()[1]-4)-more*one<low: print(f'{more} Studios more need {more*one:.1f} GB, free {room()[0]:.1f}, promise left {room()[1]:.1f}: the memory is the wall',flush=True); return
            try:
                F.less(n)
                for x in F.S: x.cfg=cfgs[x.k%len(cfgs)]; x.tune()
                for x in changed: x.end(); x.warm()
                F.grow(n,cfgs)
            except (SystemExit,OSError) as e: print('not done:',what,n,e,flush=True); return
            print(what,flush=True); r=F.run(s,seed=len(out)+1,low=low); show(r); r|=dict(what=what,rate=hour(r),missing=missing(r['done'])); out.append(r); one=max(.7,max(x[1] for x in r['sum'])/n); json.dump(out,open(raw.OUT+'night.json','w'))
            if len(cfgs)>1: list(versus(r['done'],cfgs))
            return r
        for n in steps:
            r=step('climb',n)
            if not r: break
            if F.halt: break
            if F.stop: print('free memory fell under the line: the memory is the wall'); break
            if len(r['faults'])>n: print('more faults than Studios: stopped'); break
            done.append((r['rate'],n)); flat=flat+1 if r['rate']<best*1.03 else 0; best=max(best,r['rate'])
            if flat==2: print(f"more Studios brought nothing twice; the processors were {r['busy']*100:.0f} % busy, one line in a game took {top([p[1] for d in r['done'] for p in d['ph'] if p[0]=='one line'])*1000:.0f} ms, a start {took():.0f} s"); break
        if done:
            b=max(done)[1]; i=steps.index(b)
            for k in (i+1,i,i-1):
                if 0<=k<len(done): step('back',steps[k])
            for key,v in levers: step(f'lever {key}={v}',b,(cfg,cfg|{key:v})); step(f'lever {key}={v}, halves changed',b,(cfg|{key:v},cfg))
            for more in ({},{'prio':'normal'},{'cpus':4},{'cpus':4},{'prio':'normal'},{}): step(f'all {more or "as always"}',b,(cfg|more,),sec*.6)
        for r in out: print(f"{r['what']:46} {r['n']:3} Studios {r['rate']:6.0f} an hour, {per(r['done'],lambda d:d['cpu']):5.1f} core-s a job, PC {r['busy']*100:3.0f} % busy, held {top([s[1] for s in r['sum']]):5.1f} GB, faults {len(r['faults'])}, wakes late {top(r['late'],.99)*1000:.0f} ms{' NONE of '+', '.join(r['missing']) if r['missing'] else ''}")
        print('   starts, middle and slowest:',round(top(F.starts),1),round(max(F.starts or [0]),1),'s of',len(F.starts)); logs(sorted({f for r in out for f in r['logs']}))
    print(time.strftime('%H:%M:%S'),'end: all Studios ended',flush=True)
if __name__=='__main__': main()
