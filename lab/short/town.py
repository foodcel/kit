# The town has 21,852 files on order after its first picture. Do they ever come?   python -I -X utf8 town-queue.py edit|game
import sys, time, json, base64
LAB = 'C:/tmp/kit-new/next/lab'; sys.path[:0] = [LAB + '/short', LAB + '/fit', LAB]
import job
from turn import turn
now = time.perf_counter; which = sys.argv[1]; W = 'Edit' if which == 'edit' else 'Client'
def note(*a): print(*a, flush=True)
STATE = '''local C = game:GetService("ContentProvider")
if not _G.ids then
	local seen, all = {}, {}
	for _, d in workspace:GetDescendants() do
		local these = if d:IsA("MeshPart") then { mesh = d.MeshId, texture = d.TextureID } elseif d:IsA("SurfaceAppearance") then { color = d.ColorMap, normal = d.NormalMap } elseif d:IsA("ImageLabel") then { image = d.Image } else {}
		for k, v in these do if v ~= "" and not seen[v] then seen[v] = k table.insert(all, v) end end
	end
	_G.ids, _G.kind, _G.step = all, seen, math.max(1, #all // 1500)
end
local n = {}
for i = 1, #_G.ids, _G.step do local k = _G.kind[_G.ids[i]] .. " " .. C:GetAssetFetchStatus(_G.ids[i]).Name n[k] = (n[k] or 0) + 1 end
local t = {} for k, v in n do table.insert(t, k .. " " .. v) end table.sort(t)
local bad = {} for i = 1, #_G.ids, _G.step do if C:GetAssetFetchStatus(_G.ids[i]).Name ~= "Success" and #bad < 4 then table.insert(bad, _G.ids[i]) end end
return "queue " .. C.RequestQueueSize .. ", " .. #_G.ids .. " files named, of a sample: " .. table.concat(t, ", ") .. " | not there: " .. table.concat(bad, " ")'''
with turn(gb=6.4, minutes=5, who='hub', one=True), job.Studio('townqueue', cap=9500, switches='fps60+norest') as s:
    t0 = now(); s.open('C:/tmp/kit-new/fast/town-quiet.rbxl'); note(f'open {now() - t0:.1f} s')
    def lua(code, world=W):
        while 'not connected' in (r := s.L.lua(s.id, code, world).wait(60)): time.sleep(.05)
        return r
    def pic(name):
        t = now(); c = s.L.fly('screen_capture', studio_id=s.id, datamodel_type=W, capture_id='kit'); c.wait(40)
        for x in c.content:
            if x.get('data'): open(f'C:/tmp/kit-new/fast/queue-{which}-{name}.jpg', 'wb').write(base64.b64decode(x['data'].replace('-', '+').replace('_', '/').rstrip('=') + '==='))
        note(f'{now() - t0:6.1f} s  picture {name}: {now() - t:.2f} s')
    if which == 'game':
        g = s.L.fly('start_stop_play', studio_id=s.id, is_start=True); g.wait(60); note('game', g.text[:80])
        for _ in range(4): time.sleep(3); note(f'{now() - t0:6.1f} s ', lua(STATE)[:400])
    note(f'{now() - t0:6.1f} s ', lua(STATE)[:600]); pic('1')
    end = now() + 70
    while now() < end: note(f'{now() - t0:6.1f} s ', lua(STATE)[:600]); time.sleep(5)
    pic('2'); note(f'{now() - t0:6.1f} s ', lua(STATE)[:600]); pic('3')
