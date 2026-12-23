# How much does the ONE link helper carry? 1, 4, 16 and 48 askers at once send one-line calls into the open places of a few Studios, 6 s each.
# Prints calls a second, how long one takes, and what the helper itself burns. A job needs about 10 calls. usage: calls.py [Studios=2]      about 60 s, 1.3 GB for each Studio
import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from fit import *
n=int(sys.argv[1]) if len(sys.argv)>1 else 2
with turn(gb=1.3*n,minutes=3,who='fit calls'):
    with Fleet(1.5*n,4) as F:
        F.grow(n,({'flags':'fps60+norest'},)); ids=[x.job(k,'edit small',1000+k,lambda *_:0) for k,x in enumerate(F.S)]; h=K.OpenProcess(0x1000,False,owner()); quiet=pc()
        for m in (1,4,16,48):
            took=[]; bad=[]; t=time.time(); c=secs(h); s=sum(secs(x.pi.p) for x in F.S)
            def ask(i):
                while time.time()-t<6:
                    a=time.time(); r=F.L.call('execute_luau',{"studio_id":ids[i%n],"datamodel_type":"Edit","code":f"return {i}+1"},20); took.append(time.time()-a); r.strip()==str(i+1) or bad.append(r[:80])
            th=[threading.Thread(target=ask,args=(i,)) for i in range(m)]; [a.start() for a in th]; [a.join() for a in th]; T=time.time()-t
            print(f'{m:3} askers, {n} Studios: {len(took)/T:6.0f} calls a second, one takes {top(took)*1000:.0f} ms (slowest {max(took)*1000:.0f}), wrong or lost {len(bad)}; the helper burns {(secs(h)-c)/T:.2f} processors, the Studios {(sum(secs(x.pi.p) for x in F.S)-s)/T:.2f}',bad[:1],flush=True)
