import subprocess,time,statistics as st,os
K={'old':'/tmp/mut0/target/release/kit','new':'/tmp/mut1/target/release/kit'}
A,B='/tmp/big/a.rbxl','/tmp/big/b.rbxl'
ops={'diff':[A,B],'left':[A,B],'tidy':[A,B,'/tmp/big/x','/tmp/big/y'],'tree':[A,'/tmp/big/t','6000'],'quiet':[A,'/tmp/big/q.rbxl','/tmp/big/packs.json'],'put_back':['/tmp/big/q.rbxl','/tmp/big/q.rbxl','/tmp/big/o.rbxl']}
os.makedirs('/tmp/big/t',exist_ok=True)
for op,a in ops.items():
    t={'old':[],'new':[]}
    for n in range(9):
        for k in (('old','new') if n%2 else ('new','old')):
            s=time.perf_counter(); r=subprocess.run([K[k],'_file',op]+a,capture_output=True); t[k].append((time.perf_counter()-s)*1000); assert b'"ok"' in r.stdout,(op,r)
    print(f"{op:9} old {st.median(t['old']):7.1f} ms   new {st.median(t['new']):7.1f} ms")
