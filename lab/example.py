# The starter in use: one windowless Studio, one job (edit, play, read, close), then the end. usage: example.py [name]. About 12 s, 1 GB.
import sys,os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from link import *
name=sys.argv[1] if len(sys.argv)>1 else 'example'; T=time.time()
def say(*a): print(f'{name} {time.time()-T:5.1f}s',*a,flush=True)
if free()<4: sys.exit('less than 4 GB free: not now')
J=Job(3000,minutes=3); L=Link(J.x)
try:
    say('starts'); host=J.empty(L,name); say('empty Studio is ready')
    r=L.call('open_place',{"studio_id":host,"file_path":copy('saved.rbxl',name)}); say('open:',r[:200]); i=json.loads(r)['studio_id']
    def lua(code,world='Edit'): return L.call('execute_luau',{"studio_id":i,"datamodel_type":world,"code":code},30)
    while 'is not connected' in lua('return 1') and time.time()-T<120: time.sleep(.03)
    say('edit:',lua('Instance.new("Part",workspace).Name="Mine" return #workspace:GetChildren()'))
    L.call('start_stop_play',{"studio_id":i,"is_start":True})
    while 'true' not in lua('local p=game.Players:GetPlayers()[1] return p~=nil and p.Character~=nil','Server') and time.time()-T<120: time.sleep(.1)
    say('server:',lua('return workspace:FindFirstChild("Mine")~=nil, game:GetService("RunService"):IsServer()','Server'))
    say('close:',L.call('close_place',{"studio_id":i})[:60]); J.say('   at the end')
finally: J.end(); L.end(); say('ended')
