import glob,os,re,time,collections
L=os.path.join(os.environ['LOCALAPPDATA'],'Roblox','logs'); per=collections.Counter(); st=collections.Counter(); codes=collections.Counter(); host=collections.Counter(); rows=[]
H=re.compile(rb'^(\d{4}-\d\d-\d\dT\d\d:\d)\d[^\n]*?HttpResponse\(#(\d+) [^\n]*?(?:status:(\d+)|error:(\d+))[^\n]*?url:\{ "https?://([^/"]+)',re.M)
files=[f for f in glob.glob(L+'/*Studio*') if time.time()-os.path.getmtime(f)<8*3600]; print(len(files),'logs')
for f in files:
    t=open(f,'rb').read(); first=re.search(rb'(\d{4}-\d\d-\d\dT\d\d:\d)\d',t[:4000])
    if not first: continue
    st[first[1]]+=1; last=0
    for m in H.finditer(t):
        n=int(m[2]); 
        if n>last: per[m[1]]+=n-last; last=n
        codes[m[1],m[3] or b'net']+=1; host[m[3] or b'net',m[5]]+=1
    rows.append((last,t.count(b'Opened place session'),t.count(b'Started a playtest of')))
print('UTC     calls  Studios  429  403  no-net')
for k in sorted(set(per)|set(st))[-36:]: print(k[11:].decode()+'0',f'{per[k]:6}{st[k]:6}{codes[k,b"429"]:7}{codes[k,b"403"]:6}{codes[k,b"net"]:6}')
print(host.most_common(10))
r=[x for x in rows if x[1]]; print('Studios with a place',len(r),'calls',sum(x[0] for x in r),'opens',sum(x[1] for x in r),'games',sum(x[2] for x in r))
e=[x[0] for x in rows if x[1]<=1 and x[2]==0 and x[0]]; print('calls of a Studio with at most one open, no game: middle',sorted(e)[len(e)//2] if e else None)
