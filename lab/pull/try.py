# can Rojo take Studio edits back? syncback the untouched and the edited place into two copies; what differs between the copies is the edit
import os, shutil, subprocess, sys, time, filecmp
src, name = sys.argv[1], sys.argv[2]; here=os.path.dirname(os.path.abspath(sys.argv[0])); W=os.path.join(here,name)
shutil.rmtree(W, ignore_errors=True); os.makedirs(W)
def run(*a):
    t=time.time(); r=subprocess.run(a,capture_output=True,text=True,encoding='utf8',errors='replace',cwd=here,env={**os.environ,'NO_COLOR':'1'}); 
    print(f"{time.time()-t:5.1f} s  exit {r.returncode}  {' '.join(os.path.basename(x) for x in a)[:110]}")
    if r.returncode: print('   ', (r.stderr or r.stdout)[-900:])
    return r
skip=shutil.ignore_patterns('.git','node_modules','*.rbxl','*.png','*.jpg','*.mp4','dist','out','shots')
import json
d=json.load(open(src+'/default.project.json',encoding='utf8')); paths=set()
def walk(t):
    for k,v in t.items():
        if k=='$path': paths.add(v if isinstance(v,str) else v.get('optional'))
        elif isinstance(v,dict): walk(v)
walk(d['tree'])
for c in 'ABC':
    os.makedirs(f'{W}/{c}'); shutil.copy(src+'/default.project.json',f'{W}/{c}/')
    for p in paths:
        s=os.path.join(src,p); t=os.path.join(W,c,p); os.makedirs(os.path.dirname(t),exist_ok=True)
        if os.path.isdir(s): shutil.copytree(s,t,ignore=skip,dirs_exist_ok=True)
        elif os.path.exists(s): shutil.copy(s,t)
run('rojo','build',f'{W}/C','-o',f'{W}/base.rbxl'); r=run('lune','run','edit',f'{W}/base.rbxl',f'{W}/edited.rbxl'); print(r.stdout)
a=run('rojo','syncback','-y','-i',f'{W}/base.rbxl',f'{W}/A'); b=run('rojo','syncback','-y','-i',f'{W}/edited.rbxl',f'{W}/B')
def files(r): return {os.path.relpath(os.path.join(q,f),r).replace('\\','/') for q,_,fs in os.walk(r) for f in fs}
A,B,C=(files(f'{W}/{c}') for c in 'ABC'); same=lambda x,y,f: filecmp.cmp(f'{W}/{x}/{f}',f'{W}/{y}/{f}',shallow=False)
print('noise: files a syncback of the UNTOUCHED place would change or write:', sum(1 for f in A if f not in C or not same('A','C',f)), 'of', len(C), '| and delete:', len(C-A))
new=sorted(B-A); gone=sorted(A-B); ch=sorted(f for f in A&B if not same('A','B',f))
print('the edit, seen as the difference of both:'); [print('  new ',f) for f in new[:20]]; [print('  gone',f) for f in gone[:20]]; [print('  chg ',f) for f in ch[:20]]
