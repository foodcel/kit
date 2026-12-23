# Our own copy of Studio's folder with Roblox's own switch file in it (ClientSettings/ClientAppSettings.json, what Studio's Flag Editor writes).
#   import flags; J=Job(...); J.x=flags.exe('fps60')      then Link(J.x), J.empty(...) as always
# Each set gets its own folder of hard links: no space, about 20 s once. The installed Studio and its folder are never touched.
import sys,os,json,contextlib; HERE=os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0,os.path.dirname(HERE))
import raw,link
HOME='C:/tmp/kit-new/fit/rs/'                                     # one place for all programs of this build: the copy takes 1.6 GB once
SETS={
 'fps60':{'DFIntTaskSchedulerTargetFps':'60','FFlagGameBasicSettingsFramerateCap5':'False'},          # else the owner's own setting counts (240 on this PC)
 'fps30':{'DFIntTaskSchedulerTargetFps':'30','FFlagGameBasicSettingsFramerateCap5':'False'},
 'nopack':{'FFlagEnableTexturePackGeneratorOnClient2':'False'},           # does NOT stop the uploads: 302 lines of tries on the 19 MB map with it on
 'noup':{'FFlagTexturePackUploadUnpublished':'False'},
 'tear':{'DFIntMiddleTeardownTimeoutSeconds':'1'},
 'throttle':{'FFlagStudioNoRenderThrottleWhileMcpActive':'False','FFlagStudioKeepDisplayAwakeWhileMcpActive':'False','DFIntStudioMcpRenderThrottleExemptionSeconds':'0','DFIntStudioMcpPlaytestRenderThrottleExemptionSeconds':'0','DFIntStudioMcpToolCallRenderThrottleExemptionSeconds':'0'},
 # Roblox refuses a web call of Studio's assistant (429) in nearly every new place since 23 Dec, and the place answers only when Studio's web client has rested 5 s and asked again:
 # opens 6.46 s without, 1.14 to 1.19 with this rule (lab/short/sync.py). Roblox's own list (clientsettingscdn.roblox.com/v2/settings/application/PCStudioApp, read 23 Dec) holds two rules here,
 # both for joining a live game, which a copy never does: so they need not be kept, and nothing is frozen
 'norest':{'DFStringHttpRetryOverridesDsv2':'429:GET:apis.roblox.com:/studio-assistant/v1/skills/assets:none::'},
 'sleep0':{'FIntStudioStartPlayerSleepTimeMs':'0'},
 'thr2':{'FIntTaskSchedulerAutoThreadLimit':'2','FIntTaskSchedulerThreadMin':'2'},
 'thr4':{'FIntTaskSchedulerAutoThreadLimit':'4'},
}
def exe(names):
    "the program of our copy with these sets on, like 'fps60+nopack'; '' = our copy with no switch at all"
    was,raw.OUT=raw.OUT,HOME
    try: x=link.own_folder().replace('\\','/')
    finally: raw.OUT=was
    d=os.path.dirname(x); to=d+'-'+(names or 'plain'); flags={}
    for n in filter(None,names.split('+')): flags|=SETS[n]
    if not os.path.exists(to+'/ready'):
        for a,_,files in os.walk(d):
            b=to+a[len(d):]; os.makedirs(b,exist_ok=True)
            for f in files:
                if f!='ready':
                    with contextlib.suppress(FileExistsError): os.link(a+'/'+f,b+'/'+f)      # another program makes the same folder just now
        open(to+'/ready','w').close()
    f=to+'/ClientSettings/ClientAppSettings.json'; t=json.dumps(flags,indent=1); os.makedirs(os.path.dirname(f),exist_ok=True)
    if not os.path.exists(f) or open(f).read()!=t: open(f,'w').write(t)          # never touched again: a Studio may be reading it
    return (to+'/RobloxStudioBeta.exe').replace('/','\\')
if __name__=='__main__': print(exe(sys.argv[1] if len(sys.argv)>1 else ''))
