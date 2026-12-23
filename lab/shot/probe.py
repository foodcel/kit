# What Studio's own screen_capture does with the camera, in Edit and in a running game: does it hold it, does it give it back, how long, how soon is it drawn.
import sys, os, json, time, base64
HERE = os.path.dirname(os.path.abspath(__file__)); sys.path[:0] = [HERE + '/..', HERE + '/../fit']
import raw, flags
from link import Job, Link, copy
from turn import turn
OUT = 'C:/tmp/kit-new/shot/'; T = time.time()
def say(*a): print(f'{time.time() - T:6.2f}', *a, flush=True)
CAM = 'local c=workspace.CurrentCamera local p=c.CFrame.Position return string.format("%s | %.2f %.2f %.2f | fov %.1f | focus %s | subject %s | view %s",c.CameraType.Name,p.X,p.Y,p.Z,c.FieldOfView,tostring(c.Focus.Position),tostring(c.CameraSubject),tostring(c.ViewportSize))'
with turn(gb=2.1, minutes=4, who='shot'):
    T = time.time(); J = Job(3500, minutes=4); J.x = flags.exe('fps60+norest'); L = Link(J.x)
    try:
        host = J.empty(L, 'shot'); i = json.loads(L.call('open_place', {'studio_id': host, 'file_path': copy('saved.rbxl', f'shot{os.getpid()}')}))['studio_id']
        def lua(code, world='Edit', t=30): return L.call('execute_luau', {'studio_id': i, 'datamodel_type': world, 'code': code}, t)
        def pic(name, world, **k):
            t = time.time(); r = L.rpc('tools/call', {'name': 'screen_capture', 'arguments': {'studio_id': i, 'datamodel_type': world, 'capture_id': name, **k}}, 40)
            c = [x for x in r.get('result', {}).get('content', []) if x.get('type') == 'image']
            if not c: return say(name, json.dumps(r)[:300])
            b = base64.b64decode(c[0]['data']); open(f'{OUT}p-{name}.jpg', 'wb').write(b); say(name, f'{time.time() - t:.2f} s', len(b), b[:4], [x for x in r['result']['content'] if x.get('type') != 'image'])
        while lua('return 1').strip() != '1': time.sleep(.03)
        say('camera as the place opens', lua(CAM)); say('scene', lua(open(HERE + '/scene.luau', encoding='utf8').read()))
        for n in range(4): pic(f'edit{n}', 'Edit')
        A = dict(camera_position=[70, 30, 90], look_at_position=[45, 3, 60]); pic('editaim', 'Edit', **A); say(lua(CAM))
        pic('editafter', 'Edit')
        L.call('start_stop_play', {'studio_id': i, 'is_start': True})
        while 'true' not in lua('local p=game.Players.LocalPlayer return p~=nil and p.Character~=nil', 'Client'): time.sleep(.1)
        say('game', lua(CAM, 'Client'))
        for n in range(4): pic(f'play{n}', 'Client')
        say(lua(CAM, 'Client')); pic('playaim', 'Client', **A); say('after aim', lua(CAM, 'Client')); pic('playafter', 'Client')
        say('hold', lua('''local c=workspace.CurrentCamera local at=CFrame.lookAt(Vector3.new(70,30,90),Vector3.new(45,3,60))
_G.hold=c.Changed:Connect(function() end) game:GetService("RunService"):BindToRenderStep("kit",3000,function() c.CFrame=at end) return "bound"''', 'Client'))
        pic('playheld', 'Client'); say(lua(CAM, 'Client')); say(lua('game:GetService("RunService"):UnbindFromRenderStep("kit") task.wait() task.wait() return 1', 'Client')); say('released', lua(CAM, 'Client'))
        # one script that holds until told: does the picture get through meanwhile?
        import threading
        t = threading.Thread(target=lambda: say('long one', lua('for n=1,40 do workspace.CurrentCamera.CFrame=CFrame.lookAt(Vector3.new(0,60,1),Vector3.zero) task.wait() end return "over"', 'Client'))); t.start(); time.sleep(.1); pic('during', 'Client'); t.join()
        say('inset', lua('local a,b=game:GetService("GuiService"):GetGuiInset() local w=game.Players.LocalPlayer.PlayerGui.Shop.Window return tostring(a)..tostring(b).." "..tostring(w.AbsolutePosition).." "..tostring(w.AbsoluteSize)', 'Client'))
        say('rays', lua('local t=os.clock() for n=1,2000 do workspace:Raycast(Vector3.new(0,50,0),Vector3.new(n/100,-60,0)) end return os.clock()-t', 'Client'))
        J.say('end')
    finally: J.end(); L.end(1)
