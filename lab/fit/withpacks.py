# It opens REAL SURFACES: ONCE, with the owner's yes of 23 Dec ("up to ten new texture files, and one open of my big map"). Does Studio still make texture packs on his account when the file names the known ones?
#   withpacks.py            no Studio: writes the copy and counts in it: ten surfaces at most may be left, whatever Studio does with them
#   withpacks.py word=yes   opens it once and watches 60 s. Ends its Studio at the first sign of a new pack. About 90 s, 2 GB
# Three guards, because Studio's log tells only of REFUSED uploads: 1. a refused try in the log, 2. a word of the pack maker in the log (its own log is switched
# on), 3. every 0.3 s the packs of all surfaces against the ones written. If the idea is wrong, some of the ten can still be made before the first sign.
# It builds with --release: it is no try-out of a change, but reads big maps, and the quick build does that 3 to 4 times slower.
import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from fit import *
SAVED='C:/tmp/kit-final/lab/rs/'; ORIGINAL='C:/AgentWork/kit-final/private/real7.rbxl'; COPY=raw.OUT+'real7-packs.rbxl'; ROOT=os.path.dirname(os.path.dirname(HERE))
have=[f for f in glob.glob(SAVED+'*.rbxl') if os.path.getsize(f)>1e7 and ' 0 packs' not in (o:=subprocess.run(['node',HERE+'/packs.mjs',f],capture_output=True,text=True).stdout) and 'packs on' in o]
r=subprocess.run(['cargo','run','-q','--release','--example','withpacks','--',ORIGINAL,COPY,*have],cwd=ROOT,capture_output=True,text=True,env=dict(os.environ,CARGO_TARGET_DIR='C:/tmp/kit-new/fit/target'))
print(f'{len(have)} saved places with packs;',r.stdout.strip() or r.stderr[-600:]); js=lambda *a: subprocess.run(['node',HERE+'/packs.mjs',*a],capture_output=True,text=True).stdout      # the second reader of the file, written apart from the first
said=js(COPY); print(said.split('\n')[0]); print('   ',js('table',COPY).strip()); left=int(re.search(r'packs on (\d+) surfaces',said)[1]); print('surfaces left, with maps or without:',left)
if r.returncode or left>10: sys.exit('more than ten surfaces: not opened')
if 'word=yes' not in sys.argv: sys.exit()
ONCE=raw.OUT+'withpacks-was-run'
if os.path.exists(ONCE): sys.exit('it was opened once already: the owner allowed one open')
LOOK='local a={} for _,s in game:GetDescendants() do if s:IsA("SurfaceAppearance") then local ok,u=pcall(function() return s.TexturePackContent.Uri end) if not ok then return "not readable" end a[#a+1]=s.Name.."="..tostring(u) end end table.sort(a) local h=0 for _,t in a do for k=1,#t do h=(h*31+string.byte(t,k))%4294967296 end end return #a.." surfaces, sum "..h'
with turn(gb=2,minutes=4,who='fit withpacks',alone=True):
    with Fleet(2.5,5) as F:
        F.grow(1,[{'flags':'fps60+packlog'}]); x=F.S[0]; t0=time.time(); first=None
        def stop(why): x.end(); say('NO: a new pack or a try:',why,'| Studio ended'); logs(x.logs); os._exit(1)
        def guard():
            while F.on:
                b=open(x.logs[-1],'rb').read()
                if b'user-auth' in b: stop('a refused upload in the log')
                if m:=re.search(rb'FLog::TexturePack(Generator|PropsetUploader)\][^\n]*?(upload|creat|generat)',b,re.I): stop(f'the pack maker speaks: {m[1].decode()}, {m[2].decode()}')
                time.sleep(.02)
        threading.Thread(target=guard,daemon=True).start()
        open(ONCE,'x').close()
        i=json.loads(x.call('open_place',{"studio_id":x.id,"file_path":copy(COPY,x.name+'_p')},60))['studio_id']; t0=time.time()
        while time.time()-t0<60:
            v=x.lu(i,LOOK)
            if 'is not connected' in v: time.sleep(.05); continue
            if first is None: first=v; say('open;',v)
            elif v!=first: stop('a surface holds another pack than we wrote')
            time.sleep(.3)
        saved=x.call('save_place',{"studio_id":i},40)[:20]; say('60 s without a sign.',saved)
        print(subprocess.run(['node',HERE+'/packs.mjs',COPY,raw.OUT+x.name+'_p.rbxl'],capture_output=True,text=True).stdout,'   right when "surfaces with more than one pack id" is 0'); logs(x.logs)
