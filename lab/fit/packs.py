# Whose are the texture packs that Studio made by itself, and does a set of flags stop it? usage: packs.py nopack <places saved by Studio, with packs in them ...>
# No id and no name is shown. Opens the big map once, only with the given flags on. About 40 s, 1.6 GB.
import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from fit import *
import base64
node=lambda *a: subprocess.run(['node',HERE+'/packs.mjs',*a],capture_output=True,text=True).stdout.strip()
ids=node('ids',*sys.argv[2:]) if sys.argv[2:] else ''
ASK='''local me=game:GetService("StudioService"):GetUserId() local a={} for _,id in {%s} do local ok,i=pcall(function() return game:GetService("MarketplaceService"):GetProductInfo(id) end)
a[#a+1]=ok and `type {i.AssetTypeId}, made {string.sub(i.Created,1,16)}, by a {i.Creator.CreatorType}, {if i.Creator.CreatorTargetId==me then "THE LOGIN OF THIS PC" else "somebody else"}` or "no answer: "..string.gsub(string.sub(tostring(i),1,60),"%%d+","#") end return table.concat(a," / ")'''
with turn(gb=1.8,minutes=3,who='fit packs'):
    with Fleet(2.5,4) as F:
        F.grow(1,[{'flags':sys.argv[1]}]); x=F.S[0]
        def opened(src,n):
            f=copy(src,x.name+n); i=json.loads(x.call('open_place',{"studio_id":x.id,"file_path":f},60))['studio_id']
            while 'is not connected' in x.lu(i,'return 1'): time.sleep(.05)
            return i,f
        if ids:
            i,_=opened('saved.rbxl','_a'); r=x.call('execute_luau',{"studio_id":i,"datamodel_type":"Edit","code":ASK%ids},40); print(r.replace(' / ','\n').replace('\\u003c','<')[:3000],flush=True); x.call('close_place',{"studio_id":i},40)
        i,f=opened(REAL,'_b'); say('the big map is open, flags',sys.argv[1]); time.sleep(12)
        r=x.F.L.rpc('tools/call',{"name":"screen_capture","arguments":{"studio_id":i,"datamodel_type":"Edit","capture_id":"packs"}},40)
        for c in r.get('result',{}).get('content',[]):
            if c.get('data'): p=raw.OUT+f'packs-{sys.argv[1]}.'+c.get('mimeType','image/png').split('/')[1]; open(p,'wb').write(base64.b64decode(c['data'])); print('picture',p)
        print('saved:',x.call('save_place',{"studio_id":i},40)[:60]); print(node(f)); logs(x.logs)
