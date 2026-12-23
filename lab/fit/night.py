# The climb for an hour when the owner gives the PC alone: from 6 Studios to as many as fit. Ends everything by itself at the end time.
#   night.py 03:00                       from now until 03:00
#   night.py 03:00 steps=6,8,10 sec=90 flags=fps60+norest low=2 floor=2
# A step stops when free memory falls under `low` GB, the climb when jobs an hour grew by less than 3 % twice, or when no more Studio fits.
import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from fit import *
import turn as desk
def left(end): return end-time.time()
def main():
    o=dict(x.split('=',1) for x in sys.argv[2:]); h,m=map(int,sys.argv[1].split(':')); n=time.localtime(); end=time.mktime((n.tm_year,n.tm_mon,n.tm_mday,h,m,0,0,0,-1)); end+=86400*(end<time.time())
    assert left(end)<=3*3600,'the end time is more than 3 hours away: is it right?'
    steps=[int(x) for x in o.get('steps','6,8,10,12,14,16,18,20').split(',')]; sec=float(o.get('sec',90)); low=float(o.get('low',2)); one=float(o.get('gb',1.3)); cfg={'flags':'fps60+norest'}|{k:o[k] for k in ('flags','prio','cpus','close') if k in o}
    minutes=left(end)/60; print(time.strftime('%d %b %H:%M:%S'),' '.join(sys.argv[1:]),f'| {minutes:.0f} minutes | free',[round(x,1) for x in room()],flush=True)
    if 'floor' in o: desk.FLOOR=float(o['floor'])          # only with the owner's word: he gave the PC
    if minutes>15 and o.get('word')!='yes': sys.exit("more than 15 minutes with several Studios need the owner's word: add word=yes when he gave it")
    best=0; flat=0; table=[]
    # the owner gave the PC: one booking per step, so that the desk always knows what is really held
    with Fleet(max(steps)*one,minutes+1) as F:
        for n in steps:
            need_gb=n*one-sum(x.mem()[0] for x in F.S)
            if left(end)<sec+n*12+30: print('the time is up'); break
            if min(room()[0],room()[1]-4)-need_gb<low: print(f'{n} Studios need {need_gb:.1f} GB more, free {room()[0]:.1f}, promise left {room()[1]:.1f}: the memory is the wall'); break
            with turn(gb=min(need_gb,room()[0]-desk.FLOOR),minutes=min(15,(sec+n*12)/60+2),who=f'night {n}',wait_minutes=5):
                F.grow(n,(cfg,)); r=F.run(sec,seed=n,low=low); show(r); x=rate(r['done'],n); table.append((n,x,r))
            json.dump(table,open(raw.OUT+'night.json','w'))
            if F.stop and r['T']<sec-5: print('free memory fell under the line: the memory is the wall'); break
            flat=flat+1 if x<best*1.03 else 0; best=max(best,x)
            if flat==2: print('more Studios brought nothing twice: the processor is the wall' if r['busy']>.9 else 'more Studios brought nothing twice, and the processor is not full: look at the link and the start lock'); break
        for n,x,r in table: print(f"{n:3} Studios {x:6.0f} an hour, {per(r['done'],lambda d:d['cpu']):5.1f} core-s a job, PC {r['busy']*100:3.0f} % busy, held {top([s[1] for s in r['sum']]):5.1f} GB, faults {len(r['faults'])}")
        logs(sorted({f for _,_,r in table for f in r['logs']}))
    print(time.strftime('%H:%M:%S'),'end: all Studios ended',flush=True)
if __name__=='__main__': main()
