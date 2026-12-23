# Our own copy of Studio's folder with Roblox's own switch file in it (ClientSettings/ClientAppSettings.json, what Studio's Flag Editor writes).
# Each set gets its own folder of hard links: no space, 0.1 s. The installed Studio and its folder are never touched.
import sys,os,json; HERE=os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0,os.path.dirname(HERE))
import raw,link
SETS={
 'fps60':{'DFIntTaskSchedulerTargetFps':'60','FFlagGameBasicSettingsFramerateCap5':'False'},          # else the owner's own setting counts (240 on this PC)
 'fps30':{'DFIntTaskSchedulerTargetFps':'30','FFlagGameBasicSettingsFramerateCap5':'False'},
 'nopack':{'FFlagEnableTexturePackGeneratorOnClient2':'False'},
 'noup':{'FFlagTexturePackUploadUnpublished':'False'},
 'tear':{'DFIntMiddleTeardownTimeoutSeconds':'1'},
 'throttle':{'FFlagStudioNoRenderThrottleWhileMcpActive':'False','FFlagStudioKeepDisplayAwakeWhileMcpActive':'False','DFIntStudioMcpRenderThrottleExemptionSeconds':'0','DFIntStudioMcpPlaytestRenderThrottleExemptionSeconds':'0','DFIntStudioMcpToolCallRenderThrottleExemptionSeconds':'0'},
 'sleep0':{'FIntStudioStartPlayerSleepTimeMs':'0'},
 'thr2':{'FIntTaskSchedulerAutoThreadLimit':'2','FIntTaskSchedulerThreadMin':'2'},
 'thr4':{'FIntTaskSchedulerAutoThreadLimit':'4'},
}
def exe(names):
    "the program of our copy with these sets on, like 'fps60+nopack'; '' = our copy with no switch at all"
    x=link.own_folder().replace('\\','/'); d=os.path.dirname(x); to=d+'-'+(names or 'plain'); flags={}
    for n in filter(None,names.split('+')): flags|=SETS[n]
    if not os.path.exists(to+'/ready'):
        for a,_,files in os.walk(d):
            b=to+a[len(d):]; os.makedirs(b,exist_ok=True)
            for f in files:
                if f!='ready' and not os.path.exists(b+'/'+f): os.link(a+'/'+f,b+'/'+f)
        open(to+'/ready','w').close()
    os.makedirs(to+'/ClientSettings',exist_ok=True); json.dump(flags,open(to+'/ClientSettings/ClientAppSettings.json','w'),indent=1)
    return (to+'/RobloxStudioBeta.exe').replace('/','\\')
if __name__=='__main__': raw.OUT='C:/tmp/kit-new/fit/rs/'; print(exe(sys.argv[1] if len(sys.argv)>1 else ''))
