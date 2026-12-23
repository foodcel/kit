# old and new kit: the same answers and the same files?
import sys,os,subprocess,hashlib,itertools,shutil,random
from concurrent.futures import ThreadPoolExecutor
C='/tmp/corpus/';F=sorted(os.listdir(C));random.seed(1)
def run(exe,op,args,outs):
    d=f'/tmp/cmpout/{hashlib.md5(repr((op,args)).encode()).hexdigest()}';shutil.rmtree(d,ignore_errors=True);os.makedirs(d+'/t')
    a=[d+'/'+x[1:] if x[0]=='@' else (C+x if x[0]!='=' else x[1:]) for x in args]
    p=subprocess.run([exe,'_file',op]+a,capture_output=True,cwd=d,timeout=60)
    tree=[]
    for r,_,fs in sorted(os.walk(d)):
        for f in sorted(fs): tree.append((os.path.relpath(r+'/'+f,d),hashlib.md5(open(r+'/'+f,'rb').read()).hexdigest()))
    shutil.rmtree(d)
    return p.stdout,tree,p.returncode if not p.stdout else 0
jobs=[('read',[f]) for f in F]
for f in F:
    jobs+=[('tree',[f,'@t','=6000']),('tree',[f,'@t','=400']),('tree',[f,'@t','=60000']),('quiet',[f,'@q.rbxl','@packs.json'])]
P=list(itertools.product(F,F));random.shuffle(P)
for a,b in P[:int(sys.argv[2])]: jobs+=[('diff',[a,b]),('left',[a,b]),('tidy',[a,b,'@a.rbxl','@b.rbxl']),('put_back',[a,b,'@o.rbxl'])]
def one(j):
    x,y=run('/tmp/kit-old',*j,0),run(sys.argv[1],*j,0)
    return j,x==y,x,y
bad=0;ok=0
with ThreadPoolExecutor(4) as ex:
    for j,s,x,y in ex.map(one,jobs):
        if b'"ok"' in x[0]: ok+=1
        if not s:
            bad+=1
            if bad<4: print(j,x[0][:300],y[0][:300],x[1:]==y[1:])
print(len(jobs),'asked,',ok,'answered ok,',bad,'differ')
