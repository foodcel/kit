# Our own copy of Studio's folder with Roblox's own switch file in it (ClientSettings/ClientAppSettings.json, what Studio's Flag Editor writes).
#   import flags; J=Job(...); J.x=flags.exe('fps60')      then Link(J.x), J.empty(...) as always
# Each set gets its own folder of hard links: no space, about 20 s once. The installed Studio and its folder are never touched.
import sys,os,json,contextlib; HERE=os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0,os.path.dirname(HERE))
import raw,link
HOME='C:/tmp/kit-new/fit/rs/'                                     # one place for all programs of this build: the copy takes 1.6 GB once
SETS={
 'fps60':{'DFIntTaskSchedulerTargetFps':'60','FFlagGameBasicSettingsFramerateCap5':'False'},          # else the owner's own setting counts (240 on this PC)
 'norest':{k:'503:POST:gamejoin.roblox.com:/v1/{join-endpoint}:linear:10:6|429:POST:gamejoin.roblox.com:/v1/{join-endpoint}:linear:10:6|429:GET:apis.roblox.com:/studio-assistant/v1/skills/assets:none::' for k in ('DFStringHttpRetryOverridesDsv2','FStringHttpRetryOverridesDsv2Static')},   # Roblox's own value and one rule more: no 5 s rest after a refused call of the assistant (F286)
 'fps30':{'DFIntTaskSchedulerTargetFps':'30','FFlagGameBasicSettingsFramerateCap5':'False'},
 'nopack':{'FFlagEnableTexturePackGeneratorOnClient2':'False'},           # does NOT stop the uploads: 302 lines of tries on the 19 MB map with it on
 'noup':{'FFlagTexturePackUploadUnpublished':'False'},
 # never tried, and not to be tried on a map with surfaces: if it fails, assets are made on the owner's account. Use nopbr.py
 'quiet':{'FFlagEnableTexturePackGeneratorOnClient2':'False','FFlagTexturePackUploadUnpublished':'False','FFlagTexturePackShadowUploadPropertySets':'False','FIntTexturePackShadowUploadPropertySetsHundredthPercent':'0','DFIntPropsetCreationAttempts':'0'},
 'noskills':{'FFlagAssistantSkillsCloudSync':'False','FFlagAssistantUserSkills2':'False'},      # at every open the Assistant asks Roblox for the account's skills; refused (429) it retries 5 s before the place joins the link (late.py) ; no gain on top of norest
 'packlog':{'FLogTexturePackGenerator':'7','FLogTexturePackPropsetUploader':'7'},
 'tear':{'DFIntMiddleTeardownTimeoutSeconds':'1'},
 'throttle':{'FFlagStudioNoRenderThrottleWhileMcpActive':'False','FFlagStudioKeepDisplayAwakeWhileMcpActive':'False','DFIntStudioMcpRenderThrottleExemptionSeconds':'0','DFIntStudioMcpPlaytestRenderThrottleExemptionSeconds':'0','DFIntStudioMcpToolCallRenderThrottleExemptionSeconds':'0'},
 'sleep0':{'FIntStudioStartPlayerSleepTimeMs':'0'},          # no gain
 'nosrv':{'FFlagDebugDontLoadServerCoreScriptsNoMatterWhat':'True'},          # no gain
 'notel':{'FFlagStudioMCPTelemetryEnabled':'False','DFIntHttpPointsReporterTimerInterval':'3600','DFIntAnalyticsDeferredEventIngestReportingIntervalSeconds':'3600'},
 # what the start of a game does besides the game (lab/short/start.py): none of them pays (F311, F312)
 'nohelp':{k:'False' for k in ('FFlagAssistantTestAutomation2','FFlagAssistantForceTestAutomation2','FFlagPlaytestSubagentBetaFeature','FFlagEnablePlaytestSubagent')},
 'plugcache':{'FFlagCachelessPluginLoading3':'False'},
 'nopre':{'FFlagStudioHeadlessPlaceDownloadsPreloadedImages':'False'},
 'noview':{'FFlagStudioHeadlessKeepScreenshotView':'False'},
 'nocore':{'FFlagStudioHeadlessPlaytestCoreScripts':'False'},          # only to know what Roblox's own menus cost: a game that calls SetCore would behave differently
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
