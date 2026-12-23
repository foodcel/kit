# Can a Studio WITHOUT a window start the test with several players? Both ways of opening the place. usage: two_less.py      about 15 s, 1 GB. (23 Dec: no, both times)
import sys,os; sys.path.insert(0,os.path.join(os.path.dirname(os.path.abspath(__file__)),'..'))
from link import *
T=time.time(); me=f'twoless{os.getpid()}'; ASK='local ok,e=pcall(function() return game:GetService("StudioTestService"):ExecuteMultiplayerTestAsync(1,{}) end) return tostring(ok).." "..tostring(e)'
if free()<4: sys.exit('less than 4 GB free: not now')
J=Job(3000,minutes=2); L=Link(J.x)
def ask(i,how):
    while L.call('execute_luau',{"studio_id":i,"datamodel_type":"Edit","code":"return 1"}).strip()!='1' and time.time()-T<60: time.sleep(.05)
    print(f'{time.time()-T:5.1f}s',how,'->',L.call('execute_luau',{"studio_id":i,"datamodel_type":"Edit","code":ASK},30)[:200],flush=True)
try:
    ask(json.loads(L.call('open_place',{"studio_id":J.empty(L,me),"file_path":copy('saved.rbxl',me+'a')}))['studio_id'],'place opened in an empty Studio')
    J.start(['-localPlaceFile',copy('saved.rbxl',me+'b'),'--headless'],me+'b'); i=None
    while not i and time.time()-T<60: i=next((x['id'] for x in L.studios() if me+'b' in json.dumps(x)),None)
    ask(i,'Studio started with the place')
finally: J.end(); L.end()
