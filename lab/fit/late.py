# Why a new place joins the link 5 s late: the request that Studio's Assistant makes at every open, and how often Roblox refuses it (429).
# Reads only Studio's logs of the last hours; shows addresses without numbers, never a line. usage: late.py [hours]      5 s, no Studio
import re,glob,os,time,sys,collections,statistics as st
L=os.path.expandvars(r'%LOCALAPPDATA%\Roblox\logs'); H=float(sys.argv[1]) if len(sys.argv)>1 else 14; opens=[]; urls=collections.Counter(); refused=[]
for f in glob.glob(L+r'\*Studio*.log'):
    t0=os.path.getctime(f)
    if time.time()-t0>H*3600: continue
    o=None; bad=None
    for l in open(f,encoding='utf8',errors='replace'):
        m=re.match(r'\S+?Z?,([\d.]+),',l)
        if not m: continue
        t=float(m[1])
        if 'Opened place session' in l: o=t; bad=None
        elif 'HttpResponse' in l and (s:=re.search(r'time:([\d.]+)ms \(net:([\d.]+)ms timeInRetryQueue:([\d.]+)ms\)\s*status:(\d+)',l)):
            u=re.search(r'https?://([^/\s"]+)(/[^\s"?]*)?',l); u=u and u[1]+re.sub(r'/[^/]*\d[^/]*','/#',u[2] or '')
            if s[4]=='429' and 'user-auth' not in l: refused.append(t0+t); urls[u]+=1; bad=(u,float(s[3])/1000) if o and not bad else bad
        elif 'AssistantVersion' in l and o is not None and t>o+.02: opens.append((t0+o,t-o,bad)); o=None
opens.sort(); print(len(opens),'opens; addresses refused with 429:'); [print('  ',n,u) for u,n in urls.most_common(8)]
for name,q in (('nothing refused before it',[x for x in opens if not x[2]]),('refused',[x for x in opens if x[2]])):
    if q: d=sorted(x[1] for x in q); print(f'{name}: {len(q)} opens, the Assistant is ready after {st.median(d):.2f} s (9 of 10 under {d[int(len(d)*.9)]:.2f}, slowest {d[-1]:.2f}); in the retry queue {st.median([x[2][1] for x in q if x[2]] or [0]):.2f} s')
print('what the late ones waited for:',collections.Counter(x[2][0] for x in opens if x[2]).most_common(3))
h=collections.defaultdict(list); [h[time.strftime('%d. %H h',time.localtime(x[0]))].append(bool(x[2])) for x in opens]; print('by hour, refused of all:',', '.join(f'{k} {sum(v)} of {len(v)}' for k,v in h.items()))
b=collections.defaultdict(list); T=[x[0] for x in opens]
import bisect
for x in opens: n=bisect.bisect(T,x[0])-bisect.bisect(T,x[0]-60); b[min(n//5*5,60)].append(bool(x[2]))
print('opens of the whole PC in the minute before -> share refused:',', '.join(f'{k} to {k+4}: {sum(v)/len(v)*100:.0f} % of {len(v)}' for k,v in sorted(b.items())))
