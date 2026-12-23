# The texture packs that Studio makes by itself on the owner's account. Two questions, nothing is changed and no id or name is shown:
# 1. What are the ones that exist (places saved by Studio that hold some, on the command line)?   2. Does Studio still try with a map that nopbr.py cleaned?
# It opens only places without a single SurfaceAppearance or MaterialVariant, so it can make no pack. usage: packs.py [saved.rbxl ...]      40 s, 1.6 GB
import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from fit import *
ids=subprocess.run(['node',HERE+'/packs.mjs','ids',*sys.argv[1:]],capture_output=True,text=True).stdout.strip() if sys.argv[1:] else ''
ASK='''local me=game:GetService("StudioService"):GetUserId() local a={} for _,id in {%s} do local ok,i=pcall(function() return game:GetService("MarketplaceService"):GetProductInfo(id) end)
if ok then a[#a+1]=`type {i.AssetTypeId}, made {string.sub(i.Created,1,16)}, by a {i.Creator.CreatorType}, this PC's login: {i.Creator.CreatorTargetId==me}, free for all: {i.IsPublicDomain}, for sale: {i.IsForSale}, price: {i.PriceInRobux}, sales: {i.Sales}, name like: {string.gsub(string.sub(i.Name,1,40),"%%d","#")}`
else a[#a+1]="no answer: "..string.gsub(string.sub(tostring(i),1,60),"%%d+","#") end end return table.concat(a," / ")'''
assert nopbr.pbr(open(REAL,'rb').read())==0
with turn(gb=1.8,minutes=3,who='fit packs'):
    with Fleet(2.5,4) as F:
        F.grow(1,[{'flags':'fps60'}]); x=F.S[0]; tries=lambda: open(x.logs[-1],'rb').read().count(b'user-auth')
        def opened(src,n):
            f=copy(src,x.name+n); i=json.loads(x.call('open_place',{"studio_id":x.id,"file_path":f},60))['studio_id']
            while 'is not connected' in x.lu(i,'return 1'): time.sleep(.05)
            return i
        if ids:
            i=opened('saved.rbxl','_a'); r=x.call('execute_luau',{"studio_id":i,"datamodel_type":"Edit","code":ASK%ids},40); print(r.replace(' / ','\n')[:4000],flush=True); x.call('close_place',{"studio_id":i},40)
        i=opened(REAL,'_b'); say('the cleaned big map is open:',x.lu(i,'local n,m=0,0 for _,d in game:GetDescendants() do if d:IsA("SurfaceAppearance") or d:IsA("MaterialVariant") then n+=1 end if d:IsA("MeshPart") then m+=1 end end return `{n} PBR instances, {m} mesh parts`'))
        time.sleep(8); print('   upload tries after 8 s in Edit:',tries()); x.call('screen_capture',{"studio_id":i,"datamodel_type":"Edit","capture_id":"packs"},40); time.sleep(4); print('   after a picture:',tries())
        x.call('start_stop_play',{"studio_id":i,"is_start":True},60); time.sleep(10); print('   after 10 s of game:',tries()); t=time.time(); x.call('close_place',{"studio_id":i},40); print(f'   closed in {time.time()-t:.1f} s'); logs(x.logs)
