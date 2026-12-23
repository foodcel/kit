# How often does a windowless Studio hang while it closes a place? Counts only, from its logs: with and without a picture, at quality level 1 and 21 (? = kit's own folder).
# usage: python -I -X utf8 lab/fit/hangs.py <hours back>      no Studio, 40 s for all logs
import glob,os,re,sys,time,collections
from concurrent.futures import ThreadPoolExecutor
L=os.environ['LOCALAPPDATA']+r'\Roblox\logs'; N=collections.Counter(); H=[]
def look(f):
    try: b=open(f,'rb').read()
    except OSError: return
    if b'HeadlessMcp' not in b and b'zheadless' not in b: return
    q='21' if b'+q21' in b else '?' if b'fps60+' not in b else '1'
    ev=[]
    for m in re.finditer(rb'^\d{4}-(\d\d-\d\dT\d\d:\d\d:\d\d)[^\n]*?(resizing main targets|Finished waiting on lock|Hang Detected|Releasing a headless session|Started a playtest)',b,re.M): ev.append((m[1].decode(),m[2]))
    pic=False; closing=False; r=collections.Counter()
    for t,e in ev:
        if e==b'resizing main targets': pic=True
        elif e.startswith(b'Releasing'): closing=True; r['closes',q,'pictures' if pic else 'none']+=1
        elif e==b'Hang Detected': r['HANG in a close' if closing else 'hang elsewhere',q,'pictures' if pic else 'none']+=1; H.append((t,os.path.basename(f)[-20:],q,pic,closing))
        elif e.startswith(b'Started'): closing=False
        if e==b'resizing main targets': closing=False
    return r
fs=[f for f in glob.glob(L+r'\*Studio*.log') if time.time()-os.path.getmtime(f)<float(sys.argv[1])*3600]; t=time.time()
with ThreadPoolExecutor(8) as p:
    for r in p.map(look,fs):
        if r: N.update(r); N['logs']+=1
print(len(fs),'files',round(time.time()-t),'s'); [print(v,k) for k,v in sorted(N.items(),key=str)]; [print(h) for h in sorted(H)[-15:]]
