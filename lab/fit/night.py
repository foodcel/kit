# The hour when the owner gives the PC alone: how many Studios fit, what stops them, what helps there. Ends everything by itself at the end time.
#   night.py 01:10 word=yes floor=2      from now until 01:10; 40 minutes are enough for all of it, a shorter time leaves out the last parts
#   night.py try                         the small try by day: 1 and 2 Studios, one lever, one booking of 2.6 GB for 7 minutes at most
# 1. the climb: 2, 4, 6 ... Studios, `sec` seconds each, until free memory falls under `low` GB, no more fit, or two steps brought under 3 % more
# 2. back down past the best step with other jobs: is it the best again?   3. each lever at the best step, half of the Studios each way
# 4. all Studios at normal priority against below normal, there and back: does the PC stay smooth, what does it cost
# Results: rs/night.json, written after each run. Stops all starts when a sign-in hangs (is the PC signed out?), and the climb when more jobs fail than Studios work.
import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from fit import *
import turn as desk
def main():
    o=dict(x.split('=',1) for x in sys.argv[2:])
    if sys.argv[1]=='try':
        with turn(gb=2.6,minutes=7,who='night try'): return climb(time.time()+7*60,{'steps':'1,2','sec':'15','levers':'cpus=4'}|o,lambda **k: contextlib.nullcontext())
    h,m=map(int,sys.argv[1].split(':')); n=time.localtime(); end=time.mktime((n.tm_year,n.tm_mon,n.tm_mday,h,m,0,0,0,-1)); climb(end+86400*(end<time.time()),o,turn)
def climb(end,o,turn):
    left=lambda: end-time.time()
    assert left()<=3*3600,'the end time is more than 3 hours away: is it right?'
    if left()>15*60 and o.get('word')!='yes': sys.exit("more than 15 minutes with several Studios need the owner's word: add word=yes when he gave it")
    steps=[int(x) for x in o.get('steps','2,4,6,8,10,12,14,16,18,20,22,24').split(',')]; sec=float(o.get('sec',75)); low=float(o.get('low',2)); one=float(o.get('gb',1.3)); cfg={'flags':o.get('flags','fps60+norest')}
    levers=[x.split('=',1) for x in o.get('levers','flags=fps60+norest+thr4,flags=fps30+norest,cpus=4,close=save').split(',')]
    if 'floor' in o: desk.FLOOR=float(o['floor'])          # only with the owner's word: he gave the PC
    out=[]; print(time.strftime('%d %b %H:%M:%S'),' '.join(sys.argv[1:]),f'| {left()/60:.0f} minutes | free',[round(x,1) for x in room()],flush=True)
    with Fleet(max(steps)*one,left()/60+1) as F:
        def step(what,n,**k):
            "n Studios work `sec` seconds; None: no time, no memory, or no start any more"
            more=n*one-sum(x.mem()[0] for x in F.S)
            if F.halt or left()<k.get('sec',sec)+max(0,n-len(F.S))*6+30: print('not done, the time is up:' if not F.halt else 'not done:',what,n); return
            if more>0 and min(room()[0],room()[1]-4)-more<low: print(f'{n} Studios need {more:.1f} GB more, free {room()[0]:.1f}, promise left {room()[1]:.1f}: the memory is the wall'); return
            F.less(n)
            with turn(gb=max(.1,min(more,room()[0]-desk.FLOOR)),minutes=min(15,(sec+n*6)/60+2),who=f'night {n}',wait_minutes=3):
                F.grow(n,(cfg,)); print(what,flush=True); r=F.run(k.get('sec',sec),seed=len(out)+1,low=low)
            show(r); r['what']=what; r['rate']=rate(r['done'],n); out.append(r); json.dump(out,open(raw.OUT+'night.json','w')); return r
        def again(x,c): x.end(); x.cfg=c; x.warm()
        best=flat=0; done=[]
        for n in steps:
            r=step('climb',n)
            if not r: break
            if F.stop: print('free memory fell under the line: the memory is the wall'); break
            if len(r['faults'])>n: print('more faults than Studios: stopped'); break
            done.append((r['rate'],n)); flat=flat+1 if r['rate']<best*1.03 else 0; best=max(best,r['rate'])
            if flat==2: print('more Studios brought nothing twice:','the processor is full' if r['busy']>.9 else 'and the processor is not full: look at the link and at one-line calls'); break
        if done:
            top_n=max(done)[1]; i=steps.index(top_n)
            for n in [done[k][1] for k in (i+1,i,i-1) if 0<=k<len(done)]: step('back',n)
            for key,v in levers:
                if len(F.S)!=top_n and not step('to the best',top_n,sec=5): break
                new=cfg|{key:v}; [again(x,new) for x in F.S[1::2] if not F.halt]; r=step(f'lever {key}={v}',top_n)
                if r: list(versus(r['done'],(cfg,new)))
                [again(x,cfg) for x in F.S[1::2] if not F.halt]
                if not r: break
            for p in ('below','normal','normal','below'):
                [K.SetPriorityClass(x.pi.p,0x20 if p=='normal' else 0x4000) for x in F.S]; step('priority '+p,top_n,sec=sec/2)
        for r in out: print(f"{r['what']:32} {r['n']:3} Studios {r['rate']:6.0f} an hour, {per(r['done'],lambda d:d['cpu']):5.1f} core-s a job, PC {r['busy']*100:3.0f} % busy, held {top([s[1] for s in r['sum']]):5.1f} GB, faults {len(r['faults'])}")
        logs(sorted({f for r in out for f in r['logs']}))
    print(time.strftime('%H:%M:%S'),'end: all Studios ended',flush=True)
if __name__=='__main__': main()
