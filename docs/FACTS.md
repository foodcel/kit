# Facts for a new Roblox Studio tool (22 Dec 2026)

For engineers who start from zero: facts about Studio, Windows, Roblox's formats and servers, and agents' shells.

**Words.** *Windowless*: Studio started with `--headless` (early access, build 0.752.400). *Windowed*: a normal Studio, also when its window sits on a hidden desktop. *MCP*: Studio's own agent link, `StudioMCP.exe`. *Play*: Studio's real test, a server world and a client world beside Edit. *One world*: section 5. *Small*: blank or tiny place. *Private*: memory only that process uses. *Commit*: memory Windows has promised.

**PC and dates.** 8 cores / 16 threads, 31 GB RAM, RTX 4070 SUPER, Windows 11 build 26300. Numbers are from 10 to 22 Dec 2026 unless a line says otherwise.

**Tags.** `M` measured on this PC. `O` official Roblox or Microsoft page. `S` seen in code comments or chats, not measured. `U` told by other users on the web. `G` guess. Behind the letter stands the source: a report in `C:/AgentWork/kit-final/audit/` (`lab 1` = lab.md part 1; `lab host.out` = raw output in `C:/tmp/kit-final/lab/`; `old-1` to `old-4` = chat-old-n; `new-1` = chat-new-1; `new-2` = chat-old-5-new-2; `mid-1`, `mid-2` = chat-mid-n; `bench` = code-windows-bench; `headless`, `win`, `cloud`, `agentcost` = research-n; the rest by file name) or a saved Roblox page in `C:/tmp/kit-headless/` (`first-post`, `eap`, `docs-mcp`, `tools.json`, `replies`). Copies of both `C:/tmp` folders stand in `C:/AgentWork/kit-final/sources/`.

**How sure.** Eight readers compared all 221 facts with their sources on 22 Dec: 50 were corrected. Nobody read them a second time, so check a fact again before you build something costly on it. F222 to F267 (sections 16 to 18) are newer and correct some older lines.

## The 21 facts that cost the most to learn
1. All Studios share one login. Its renewal works once; two renewals at one moment sign everybody out: F20.
2. A windowless Studio saves over the file it opened, maybe in a format the public cannot play: F112, F113.
3. A missing file opens an empty place, without an error: F2.
4. An edit that only sets attributes is lost, with a polite `NotNeeded`: F114.
5. Play sometimes never loads. After 8 to 10 s only a fresh Studio helps: F85.
6. Studio swallows 6 to 10 % of the stops sent right after a start: F86.
7. Never suspend a Studio: every other Studio freezes 5 s per message: F132.
8. A full graphics cache file eats 6.5 GB of free RAM in 3 s: F172.
9. Free RAM and promised memory are two different walls: F131.
10. Memory pushed out of a Studio is lent, not free: F133.
11. A new MCP helper says "no Studio" for some seconds while Studios are open: F28.
12. Find a Studio by `file`, never by `name`, and give every copy its own file name: F29.
13. Luau that never yields cannot be stopped; only ending Studio helps: F30.
14. Windowless has no plugins, no undo and no other road in than MCP: F56, F57, F3.
15. One world starts in 0.3 to 0.7 s with half the memory of Play, but proves less: F75, F76.
16. The first picture of a place costs 0.3 to 1 GB and stops the game for seconds; most of it comes back when the place closes: F66, F103, F230.
17. A process number is no identity: Windows gives it away again at once: F145.
18. A background program started from an agent's shell dies with that call: F146.
19. "Started" is not "ready": code sent too early runs in the wrong world: F87.
20. Agents cut answers with `head`. A verdict that is not in line 1 is lost: F195.
21. One windowless Studio serves one place after another, clean, for a sixth of the processor time of a fresh one (250 in a row): F222 to F239.

## 1. Start Studio and find it
- F1 Windowless start: `RobloxStudioBeta.exe -localPlaceFile C:\full\path\X.rbxl --headless`, or `-placeId <id> --headless`, or only `--headless` (then `open_place`). "Pass exactly these arguments and nothing else." [O first-post]
- F2 Windowless, "a missing file opens an empty place without an error". Windowed, a path like `\\?\C:\...` does the same (U). Check the file first, then check what opened. [O first-post; U headless 2]
- F3 `--headless` does not combine with other tasks. With `--task RunScript` or `-task StartServer` a normal window opened. With `--headless -localPlaceFile P --runScriptFile S --outputFile O --quitAfterExecution` it opened windowless but ignored the script: "Invalid Launch Intent! Too many arguments provided". So MCP is the only windowless road, and two players need windows. (once each) [M lab 8]
- F4 Every start waits for settings from Roblox: on a bad line six starts in a row each waited about 62 s for them; normally that wait is under 1.1 s. If Roblox's servers do not answer, Studio hangs at 40 to 50 MB and logs `HttpError: Timedout`. [M old-4 E9; new-1 E]
- F5 Starts are a budget. After about 1,040 starts in one night windowless starts got slower: 3.6 s before, 7.7 s after (morning of 22 Dec). Windowed starts took 4.5 s at that time; a slowdown of those was not shown. That evening blank windowless opens took 4.2 to 4.9 s again (lab 1, 7). A limit near 1,000 a day is a guess. [M new-2 E29]
- F6 Windowless open to first answer, 22 Dec: 4.7 s tiny (median of 4, 2.7 to 5.8 s). On a PC busy with other agents: 4.2 to 4.9 s blank, 4.3 to 7.2 s for an 18.9 MB map, once 13.9 s. One open costs 6 to 7 core-seconds and about 3 GB-seconds. [M new-2 B; lab 1, 2, 3, 7]
- F7 A Studio too old for `--headless`, or an account outside the program, opens a normal window instead. Start on a second desktop and end a Studio that opens a normal window. The 0.3 s start window of F8 is no reason to end it; F9 tells the two apart. [S code-studio B2]
- F8 Even a good windowless start shows a 600 x 300 window in the middle of the main screen for 0.3 s, without taking focus. [M new-2 E7]
- F9 Proof of windowless: the log line `[FLog::HeadlessMcp] Started the Assistant as a headless Host`, about 2.4 s after the start, and `headless: true` in `list_roblox_studios`. A `MainWindow::MainWindow - start` line stands in both kinds of log. [M lab 8; O first-post; tools.json]
- F10 Windowless needs one sign-in made before in normal Studio, same Windows user. Else it exits with "no user is signed in". [O first-post]
- F11 It needs build `0.752.400.7521754` or later on channel `ZHeadlessDaemon`, Windows or Mac. Joining moves the WHOLE account: no public games, Team Create only with friends who are in the same program. Leave with `No Program Selected`. [O mid-2 E1; eap]
- F12 Studio sits in `%LOCALAPPDATA%\Roblox\Versions\version-<hash>\` with `StudioMCP.exe` beside it. Every update makes a new folder and leaves the old one. Take the newest exe each time; never store the path. During an update the newest folder may be half full (guess). [S bench 18; rules-2 A1; O mid-2 E1]
- F13 An old Studio updates itself on start (windowed). The new process is not your child, so it looks lost. [S rules-2 A2]
- F14 Write down a start before you make it. If its process number was never saved, the exact command line still finds the Studio while it runs (checked on 4). This only works when the path is your own copy: a Studio started on the user's own file looks exactly like one the user opened, so leave that one alone. [M new-1 E]
- F15 Studio's crash handler is also called `RobloxStudioBeta`; its command line has `--crashHandler`. Leave it out of every count. [S bench 10]
- F16 Studio logs to `%LOCALAPPDATA%\Roblox\logs`, one file per process, UTC time in the name. "The newest log" jumps between Studios. The thread id in the first stamped line tells whose log it is, while that process lives. [S code-studio B18; rules-1 A6]
- F17 While a log is open, the size in the folder listing is late: ask the file itself. Lines arrive in halves. Log clocks are off by -250 to +580 ms per process. [S code-studio B19; bench 64; rules-1 A6]
- F18 Documented windowed starts: `--task EditFile --localPlaceFile <path>`, `--task EditPlace --placeId --universeId`, `--task RunScript --runScriptFile x.luau [--outputFile f] [--quitAfterExecution]`, `--api <path>`, `--fullApi <path>`, `--apiV2 <path>`. The page also has `--task EditPlaceRevision ... --placeVersion`, `--task TryAsset --assetId`, options to open a script, and `--background` (Mac only). What the page does not list is "for internal use only". [O headless 2]
- F19 Undocumented, seen working windowed: `-task StartServer` / `StartClient` with `-port`, `-placeId`, `-universeId`, `-creatorType 0`. `-parentPid` ends Studio with its parent, but on Windows it also stops user plugins from loading. [U headless 2]

## 2. The shared login
Both kinds of Studio.

- F20 All Studios of one Windows user share one login. It lives 15 minutes and is renewed with a token that works ONCE. When several renew at once, the losers get 401 and delete the login for everybody. (logs of three windowless starts at one moment: one won, two got 401; how the 15 min and the "once" were shown is not noted; the same race windowed was not checked in that chat) [M new-2 E12]
- F21 A start renews only when the login is old: none within 13.7 min of a renewal did (327 logs); the smallest gap was 14.1 min (194 logs, 22 Dec). So when the last renewal is older than about 13 min, let ONE start go first, wait for its sign-in, then start the rest. [M code-studio B16]
- F22 Studios of the user and of other programs renew the same login. Count them too. [S code-studio B22; code-memory 35]
- F23 Play asked for before the log showed the sign-in failed to load in 4 of 19 cases, after it in 4 of 533 (windowed, night of 19 Dec). Wait for the sign-in, then Play. [M mid-2 C5]
- F24 Ending a Studio in the middle of a renewal may also sign everybody out. Two public tools wait for a running renewal before they stop a Studio; one takes Roblox's sign-in locks before the stop and waits up to 15 s if a sign-in is running. Never seen here. [U headless 4, 7]
- F25 The log says renewed, signed in, signed out, in other words windowless than windowed. In 344 logs: 310 in, 5 out, 29 silent; 2 of 310 took over 30 s. [M new-2 E13; S code-studio B17]
- F26 `Authenticated : YES` in the log is no proof of a good login. Look for 403 answers as well. [M old-1 E5]
- F27 The account name stands in the log. Never show or store its lines. [S code-studio B20]

## 3. Studio's MCP link
Both kinds of Studio. Tool names, arguments (`*` = required) and limits come from the server's own list on build 0.752.400, 22 Dec.

- F28 A fresh `StudioMCP.exe` says "No Roblox Studio instances are connected" while Studios are open: usually 3 to 5 s, allow 10 s. An empty list in that time is not "none"; a failed list never is. Keep one helper running: a warm list call takes 21 ms. [M old-3 E6; old-4 E20; old-2 B]
- F29 The list gives a file NAME, no folder: two Studios with one file name look the same. `file` comes first, `name` about 1 s later or not at all; windowless `name` is `Game` or empty (null). Give each copy a unique file name and match on `file`. If two fit, act on neither. [M old-1 E13; new-2 E14; S code-studio B28]
- F30 `execute_luau` (`code`*, `datamodel_type`* `Edit|Client|Server`, `timeout` in s, default 300, max 900) runs on Studio's main thread. Code that never yields freezes Studio and cannot be stopped. Do about 1,000 items, then `task.wait()`. [O tools.json; M old-1 E30]
- F31 Its answer is cut at 100,000 characters: send long results in parts, never cut inside a UTF-8 character. It has plugin rights in all three worlds, and `_G` lives on between calls. [S code-studio B36, B39]
- F32 Even there a member marked `RobloxScript` is refused (38 failed runs in one log). [M code-commands 56]
- F33 MCP is off until somebody switches it on: Assistant > … > Manage MCP Servers > Enable Studio as MCP server. The switch belongs to the Roblox ACCOUNT, so a new login starts with it off, and then windowless is useless. [O docs-mcp; M old-1 E16]
- F34 While no Studio is open, files can set it: `AssistantSettings/<account>.json`, and `Assistant-ExternalMCPEnabled` in that account's `InstalledPlugins/0/settings.json`. Both held after a close (windowed). [M old-1 E17]
- F35 Start it as `StudioMCP.exe --stdio`: JSON-RPC, one message per line. One helper serves all Studios of the Windows user, also four pictures side by side. Roblox's own `cmd.exe /c %LOCALAPPDATA%\Roblox\mcp.bat` fails on a path with spaces (U). [O first-post; docs-mcp; M new-1 E; U headless 3]
- F36 A Studio started with a place is listed once that place is open; windowed 1.3 to 2.5 s after its plugins run. One started with only `--headless` is listed without a place: `mode` `Unavailable`, state `Place is not open`. `Unavailable` can also mean still loading, closing, or a Team Create session that lost its server: read `state`. [O first-post; tools.json; M old-1 E12; old-2 E22; lab host.out; S code-studio B28]
- F37 A `studio_id` can change when a place closes or opens, and with a new helper. An old id gives an error at once and never reaches another Studio. List again, match on `file`, try once more. [O docs-mcp; M old-1 E15; old-2 E23]
- F38 "Closed during this call" between Edit and Play does not mean it failed: read the state first, or Play starts twice. A call never sent did nothing; one sent and unanswered may have run. [S rules-1 A1; code-commands 40]
- F39 Never decide by words in an error. A tool's own error can hold "not connected", and two different texts describe the same empty state. [M old-3 E7; S code-studio B26]
- F40 The helper can hang for ever, and a write to a hung one blocks for ever. A Client call hangs while the game sits on a menu or has no character; an ended Studio never answers. So: own thread and own time limit for each call. [M old-3 E8; O first-post; S code-studio B33]
- F41 Roblox changes the tools without notice. On 16 Dec 2026 `screen_capture` began to demand `datamodel_type`; about 27 Oct a new token check cut every link overnight (U). Read the list at start, name what changed, and run one real check a day. [M mid-1 E2; U headless 0]
- F42 The list holds 50 tools in 120,000 characters, about 30,000 tokens: never hand it to an agent as it is. Every tool but `list_roblox_studios` needs `studio_id`. [M tools.json]
- F43 `list_roblox_studios`: id, name, mode, state, `persistedToCloud`, `placeId`, `universeId` or file, `headless`, `teamCreate`. [O tools.json]
- F44 `start_stop_play`: `is_start`*, nothing else. No run mode, so a test always has a player. `get_studio_state`, `get_console_output`: no argument. [O tools.json]
- F45 `open_place`: `file_path` (absolute), or `place_id` (`universe_id` is optional and missing in one of two lists read on 22 Dec: look in the live list); use the id it returns. `close_place`: none; windowless it saves over the file first, then ends the session (a failed save leaves the place open); windowed, with unsaved edits, it waits up to 60 s on the save prompt: save first. `list_place` (start page only): `source`* `recent|local|mine|group|shared|groups|templates|universe_places`, 25 a page, at most 100. [O tools.json]
- F46 `save_place`: `notes`. Answers `Saved`, `NotNeeded`, `NeedsUserAction`, `Busy` (windowed only: a playtest, or another save or publish) or `Failed`. Windowless a busy place answers `Failed` and says so in the message: try again; during a playtest it saves the Edit place. [O tools.json; audit/studio-link-tools.json]
- F47 `screen_capture`: `capture_id`*, `datamodel_type`* `Edit|Client`, `camera_position`, `look_at_position`. `video_capture`: `datamodel_type`* `Client`, `is_start`*; Play only, stops at 30 s; gives `recording_id`, `status` `completed|partial` and temporary files. Stop it before a picture and before the end of Play. [O tools.json; first-post]
- F48 `user_mouse_input`: `datamodel_type`* `Client|Edit`, `actions`* of `moveTo|mouseButtonDown|mouseButtonUp|mouseButtonClick|scrollUp|scrollDown|wait`, `mouse_button` `left|right`, `x`, `y` or `instance_path` (starts with game, LocalPlayer or Workspace), `wait_time_ms` 0 to 10000, `plugin_gui_id`. [O tools.json]
- F49 `user_keyboard_input`: `datamodel_type`* `Client|Edit`, `actions`* of `keyDown|keyUp|keyPress|textInput|wait`, `text_inputs`, `key_code` from a closed list (`Return`, `Space`, `A`). `keyPress` never types into a TextBox; use `textInput` on a focused one. `character_navigation`: `Client`*, `x`, `y`, `z` or `instance_path`, `speed_multiplier` 0.1 to 10. [O tools.json]
- F50 All six also need `datamodel_type`* (`Edit|Client|Server`; `multi_edit` only `Edit`). `script_read` (`target_file`*; a line range only with `should_read_entire_file` false), `script_search` (`keywords`*, 10 results), `script_grep` (`query`*, 50 matches), `multi_edit` (`file_path`*, `edits`* with `old_string`, `new_string`, `replace_all`; `className`; Edit only, all or nothing), `search_game_tree` (`max_depth` 3, at most 10, `head_limit` 200), `inspect_instance` (`path`*; if several instances have that path, at most 20 of them). [O tools.json]
- F51 `insert_asset`, `search_asset`, `store_image` (5 MB), `upload_image`, `open_cloud_invoke` (5 files of 20 MB, no `.rbxl`), `get_permissions`, `request_permission_change`, `submit_feedback` (4,000 bytes), `wait_job_finished` (at most 45 s for outside clients). [O tools.json]
- F52 These start paid or long work or other agents; keep them shut: `generate_mesh`, `_texture`, `_material`, `_animation`, `_animation_from_video`, `_avatar`, `_scene`, `_procedural_model`, `segment_mesh`, `auto_setup_avatar`, `subagent`. [O tools.json; S code-commands 57]
- F53 The rest: `list_plugin_guis`, `capture_plugin_gui`, `list_plugin_actions`, `open_plugin`, `list_roblox_skills`, `get_roblox_skill`, `create_skill`, `edit_skill`, `get_best_practices`, `http_get`. [O tools.json]
- F54 Pictures come as JPEG or PNG whatever you asked, many MB on one line, base64 sometimes URL-safe or unpadded. Errors start with `sabuiltin_Assistant.rbxm.<120 characters>:<line>:`; strip that. The helper sends pings that want an answer. [S code-studio B30; code-commands 50, 53]
- F55 The helper costs 6.5 MB of its own (26.5 shown) and did not leak in 8 h. Start it without a console, or a `conhost.exe` (7 MB) comes along. Start the new one after a Studio update. Old ones left behind cause false "no Studio" answers (U). [M old-1 B, E20; old-3 B; U headless 3]

## 4. Without a window: what works, what does not, what it costs
Build 0.752.400, 18 to 22 Dec.

- F56 No plugin loads. A tool's own code must go in through `execute_luau`. [M new-2 E1; O replies]
- F57 No undo: `SetWaypoint` gives no error, `Undo` says "ChangeHistoryService is disabled", and waiting for a recording costs the full wait. The only way back is the untouched file. [M new-2 E2; S code-studio B43]
- F58 With `Workspace.NextGenerationReplication` = `Enabled` Studio dies when Play starts (0xE06D7363) and the MCP call hangs for ever. Roblox can repeat it and will fix it (21 Dec). Read this property from the file before a Play. [U headless 1]
- F59 Also missing: `StudioTestService` ("can only be called from the edit DataModel", even in Edit), so no multi-player test; `TeleportService`; the device emulator; `HttpService:GetSecret`; purchase prompts; questions to the user. [M new-2 E3; O first-post]
- F60 Works: open, edit, save, Play, code in all three worlds, keys, mouse, walking, hover, sound, pictures, video, Team Create. The game runs as it does windowed: 240 heartbeats a second. [M new-2 E5; O first-post]
- F61 One process holds one place; "there's no set limit" on processes. A Studio started with only `--headless` was listed after 7.5 s with 427 MB; `open_place` then took 1.1 s (small place, 533 MB in all). The place gets its own `studio_id`, not its own process: a second one at the same time fails with "Studio already has a place open in a headless session. Call close_place on it first." After `close_place` the same Studio can open the next one. (memory and times: once, PC nearly full) [O first-post; M lab host.out]
- F62 Private memory, small place: 0.43 to 0.53 GB in Edit, 1.05 to 1.15 in Play, about 1.7 (commit) in Play after a picture, 0.59 to 0.69 after a Play. (RAM held after a picture is less: under 1.41 in 9 of 10 of 41 Studios, with a RAM limit on.) 18.9 MB map: 0.58 in Edit, 1.39 to 1.48 in Play (1.7 and 1.8 in two other runs), 2.05 with a picture, 0.72 after a Play. [M code-memory 11, 12, 14; lab 3, 7]
- F63 The start of a Play takes about 0.5 GB more for some 4 s (small place: 1.7, then 1.15 GB). [M code-memory 13]
- F64 Processor: an 18.9 MB map open and idle 0.12 of a core, running in one world 0.18; a tiny place in Play 0.25 (windowed 0.99). Memory runs out first. [M lab 6; new-2 B]
- F65 Whole jobs on the 18.9 MB map, open included: small edit 7.3 s, 6.7 core-s, peak 0.57 GB. One world with 3 s of game: 8.6 s, 9.5, 0.67. Real Play with 3 s: 14.7 s, 18.1, 1.39. The same plus a picture: 31.7 s, 29.5, 2.05. (once each, busy PC) [M lab 7]
- F66 The first picture of a place starts the renderer: private memory 549 -> 1,034 MB on a blank place, 570 -> 1,033 MB on the 18.9 MB map in Edit, 786 -> 1,306 MB on that map running in one world. It stays until the place closes (F230). Quality level 1 costs as much as 21. So no picture unless asked. (once each) [M lab 1, 6, 8]
- F67 After a picture, about 1 stop in 480 hangs Studio's main thread for good; only ending Studio helps. During a hang the log says "Hang In Progress ... MainThreadHangs" every 5 s, but that is no proof it is for good: one stop with three such lines went on by itself after a 17 s pause (over 20 s in all). Wait longer than that before you end Studio. [S code-studio B51; M new-2 C3, E27]
- F68 It writes no Auto-Recovery file. A crash or a kill loses everything since the last save. [S bench 70; O first-post]
- F69 The screen is always 1920 x 1080, so menus can look different than in a window. Roblox: "We will add support for device emulation and different screen sizes" (21 Dec). [O first-post; headless 1; M new-2 E4]
- F70 Pictures show true shapes but wrong light: no bloom, no ambient occlusion, no edge smoothing, blurrier textures. An unset `Lighting.Brightness` opens as 1, not 1.98 (U). Judge light windowed. [M new-2 E6; U headless 1]
- F71 `close_place` saves first, then the process ends by itself. A Studio started with only `--headless` stays and can take the next place (F222). Ending a throw-away copy takes 0.1 s. [O first-post; M lab 2, 3]
- F72 In a copy opened from a file `PlaceId`, `GameId` and `CreatorId` are 0. Saved data is then out of reach: F241. [M lab 4, 15]
- F73 Reopening a Team Create place within seconds can load the previous version: wait 30 s. [O first-post]
- F74 It is a preview: "Some tools and behaviors will change between builds", no end date given. Keep a windowed road for all that is missing here. [O headless 7]

## 5. One world: `Run` plus a local player
Windowless, build 0.752.400, 22 Dec, measured once each. The whole game runs inside the one open copy, without Play.

- F75 Through `execute_luau` in Edit: `RunService:Run()`, then `Players:CreateLocalPlayer(1)` and `LoadCharacter()`. A character stands after 0.27 s (blank) or 0.66 s (18.9 MB map); Play needs 4.0 to 6.5 s until code can run. [M lab 1, 2, 3, 7]
- F76 It can say "fine" where the real game still waits: on that map no character stood after 20 s of real Play, because the game decides when to spawn. A first filter, never the proof of the whole game. [M lab 3]
- F77 Does not work: keys and mouse ("This tool is not available in the Edit datamodel"); LocalScripts in StarterPlayerScripts and Scripts with RunContext Client do not start, so no default controls or camera. `IsServer` and `IsClient` are both true. Replication, FilteringEnabled, streaming and network ownership are not tested at all. [M lab 1]
- F78 Works: server Scripts, physics, Heartbeat and RenderStepped (about 240 a second), LocalScripts in StarterGui and StarterCharacterScripts, RemoteEvents both ways, RemoteFunctions, `Humanoid:MoveTo`, pictures. [M lab 1]
- F79 Client code can be made to run: clone the children of StarterPlayerScripts into a `ScreenGui` (`ResetOnSpawn` off) in PlayerGui, and make a LocalScript for each client-context Script. A real map's client ran this way, but showed no menu text. [M lab 4, 6]
- F80 Start over without a new open: before the run clone the children of the 9 services that hold the game (7,495 items, 0.025 s); after it `Stop()`, destroy, put clones back (0.126 s), `Run()` again. Memory 710 -> 786 MB. `_G` and `shared` live on: empty them. Terrain and Camera were skipped (neither copied nor put back), and properties and attributes of the services themselves (`Lighting`, `Workspace`) are not in such a copy: a test that changes one of these needs a fresh open or its own reset. Other leaks: not checked. [M lab 6]
- F81 `Stop`, `Pause` and `Reset` give no error and put nothing back. [M lab 4]
- F82 One player only: a second `CreateLocalPlayer` says "Local player already exists". [M lab 4]
- F83 1 of 8 such starts ended Studio after 1.3 s. It had called `StepPhysics`, held a cloned map and started client code at once; cause unknown. Throw away, run again. [M lab 6]
- F84 No fast-forward: 1.5 s of game takes 1.5 s. `workspace:StepPhysics(1/60)` does nothing while the copy is not running. [M lab 4, 6]

## 6. Real Play
- F85 Play loads within 7.4 s or never: 8 of 552 starts (1.4 %) hung (windowed, night of 19 Dec). Give up after 8 to 10 s, end Studio, open fresh, try again. Not on a very large place: there the server alone once took over 20 s (F87), so allow more. The rate without a window is unknown. [M mid-2 C5, E2]
- F86 Studio swallows stops sent right after the start: 5 of 80 `EndTest` calls, 10 of 96 MCP stops (windowed, 17 Dec). That Play then comes up. Read the state and stop again. [M mid-1 B; code-commands 6]
- F87 "Started" comes before the game exists. Windowed, the server answers about 1 s later on a small place, over 20 s on a large one; the client 1.3 to 1.6 s after the server. Code sent earlier lands in Edit and changes the place. Ready = Server and Client both answer a small call; a character may come much later (F76). [M old-4 E1; S rules-1 A1]
- F88 Windowless, until both worlds answer: 4.0 s blank, 4.7 s tiny, 5.7 to 5.8 s for an 18.9 MB map; 5.3 to 6.5 s in other runs. Stop 1.6 to 2.9 s. [M lab 3, 7; new-2 B; tests C]
- F89 `EndTest` works only from the server copy; from Edit or a client it is ignored (13 of 13). MCP's `start_stop_play` also ends a Play that still loads: 1.1 s on a big place. (windowed) [M old-1 E22; bench 63; old-4 E2]
- F90 After a stop Studio can say "Stop play hasn't finished yet" for up to 1 s: try again. Leaving Play takes Studio 0.7 to 1.6 s. [S code-studio B38; M old-1 E24; new-1 E]
- F91 The Play worlds are clones of Edit, plus a `ChatServiceRunner` Script and the character. Attributes set in Edit come along; the copies do not know their file name. [M old-1 E26; old-4 E7; S rules-1 A1]
- F92 Errors in the first lines of a server script come before any tool can listen. In Play read the log history; in Edit that history brings old lines. [M old-2 E18; S code-studio B71]
- F93 Errors of LocalScripts stay in the client: ask both worlds. A client has no HTTP; only the server has. `InvokeClient` never returns when the client freezes or leaves: add a time limit. [S old-3 E23; code-studio B54; rules-1 A1]
- F94 Edits made in Edit during a Play stay afterwards; the running test does not see them. Changes inside the test are thrown away. [O tools.json; first-post]
- F95 In Play `loadstring` can be off (in Edit it works), and there is no `plugin` global. [M old-1 E27, E28; S code-studio B68]
- F96 Under load game time runs slower than the clock. Measure movement with `time()`, not `os.clock()`. [S rules-1 A5]
- F97 Emptying the Edit copy after the start of Play frees nothing: 1,450 -> 1,461 MB (windowless, once). [M lab 8]
- F98 Two players need windowed Studios: `StudioTestService` from a plugin (at most 8 clients, one session per Studio, each window a process), or `StartServer` plus `StartClient`. MCP cannot reach such copies: "Target is not reachable" (7 Dec). It need not: F255. [M new-2 E15; O headless 3]
- F99 Local server tests share ONE file per Windows user, `%LOCALAPPDATA%\Roblox\server.rbxl`. Put the user's own aside, give it back some seconds after the server has loaded. Then a second test can start: two at once took 32 and 39 s, all 4 copies answered. Started 2 s apart they mix: F260. [M new-1 B, E; S code-studio B79]
- F100 A client not told the server's second port (`-rbxTransportPort`) waits 10 s first; the server must never get that option. The server port is UDP only: a TCP check proves nothing. [M new-1 E; old-2 E21; S code-studio B80]
- F101 Two players: 22 to 32 s to open, about 4 GB; each further player about 1.7 GB. No stop ends a test made with `StartServer` and `StartClient`, only ending the processes. One started by `StudioTestService` from an open Studio did stop and left no Studio (one run; older runs left 3 Studios, 10 of 10): count the processes afterwards. [M new-1 B; old-1 B; mid-2 C7; old-2 E20]
- F102 Team Test through MCP: one per account. The same account in the same Team Create place in a second Studio throws the first one out (16 Dec). [U headless 3]

## 7. Pictures, keys and mouse
- F103 The first picture of a Play stops the game for 0.25 to 5.3 s (3.4 to 4.2 s with an 18.9 MB map); later ones take about 0.2 s. Never in the middle of a timing test. [M new-2 E17; lab 6, 7; bench 23]
- F104 A picture shows only the view of the world you name: Client in Play, else Edit. Asked right after a start, it shows Edit, not the game. [S code-commands 48, 49]
- F105 In Play the game's camera script takes the camera back every frame. Set `Scriptable`, hold the pose on a changed signal, take the picture in the same world, give it back. Moving the server's camera answers "ok" and changes nothing. `CFrame.lookAt(p, p)` is NaN. [S code-studio B63, B64; old-4 E4]
- F106 After a camera move an 80,000-part place was half drawn after 0, 2 or 3 frames, complete after 300 ms. Small places need no wait (0 of 40 stale). (windowed) [M mid-1 E12; new-2 E20; old-1 B]
- F107 Pictures hold the 3D view and the game's own UI: no Explorer, no panels, no dialogs. [S rules-2 A1]
- F108 No size can be asked. A model pays for pixels, not bytes, so shrink: at 1280 x 688 text of 12 px is readable, 10 px hardly. [M new-1 E; S bench 46]
- F109 A black picture (mean brightness under 2 of 255) can mean "not ready", or a map that starts in a dark room. Say it in the answer. [M mid-1 E14; S bench 47]
- F110 Clicks use the client's real screen size, not the size of the shrunk picture (320 x 180 against 1450 x 812). [M old-3 E28]
- F111 "Instance not found" for a button: the live button lies under `Players.<name>.PlayerGui`, not in StarterGui. The official form is `LocalPlayer.PlayerGui...` (a path starts with game, LocalPlayer or Workspace: F48). Mouse steps were the worst action of the last tool (14 of 48 failed) and failed 19 of 118 times in the one before; one click said `ok` with "no change at the target". Report whether something changed. [M real-use C; S code-commands 53]

## 8. Saving, change tracking, file formats
- F112 `save_place` writes over the file Studio opened; windowless, `close_place` does too. Windowed, `close_place` does not save: with unsaved edits it waits up to 60 s on the save prompt. A place opened by id is saved to Roblox as a new version. Open a private file copy every time and put the result in place yourself. [O tools.json; studio-link-tools.json; first-post]
- F113 In an early access program Roblox saves files in "a new format that regular players cannot use"; publish one and "nobody will be able to play your game". "Do NOT open or change your live, published games". Here a blank place saved windowless came out as a normal, readable `.rbxl` (once). Until it is proven on live servers, never publish a file a preview Studio wrote. [O eap; M lab 4]
- F114 An edit that only sets attributes counts as nothing: `save_place` answers `NotNeeded` and the edit is lost. Camera moves too. Make and destroy a `Folder` first, then it writes. Property, tag and script edits do count. [M old-2 E1, E2; O first-post]
- F115 Do not trust the word: `Saved` has come with an unchanged file. Compare the file. A `save_place` you gave up on goes on inside Studio. [S code-files Saving]
- F116 `save_place` takes 44 to 206 ms on a small place, 1.6 to 1.9 s at 73 to 76 MB (windowed). [M old-2 B; old-3 B]
- F117 File work needs no Studio: read an 18.9 MB map, take it apart, add a folder, write it back = 0.23 s and 175 MB with Lune. Through Studio: 6.7 to 7.2 s to open, 590 MB. (once) [M lab 5]
- F118 The Rust reader `rbx_binary` 3.0.1 asked for 4.3 to 17.2 GB on damaged files: 33 aborts of the whole process in 707 files. Deep XML overflows the stack. It takes 33 MB for a small place, 243 MB for a large one, and never frees its string cache. Read places in a child process. [M old-1 E42, B; S code-files]
- F119 Once one instance has a property, the file stores it for EVERY instance of that class, the others with the default. Taken as edits, one change became 535 (17 Dec). Old names come back as new ones: `BrickColor` as `Color`, `size` as `Size`. [M code-files Format]
- F120 A Studio save changes what nobody edited: `UniqueId`, `HistoryId`, `ScriptGuid`, `NeedsPivotMigration`, `InsertionHash`, the editor camera. It adds `RBX*` attributes and an empty `SerializedOverrides`. Leave them out of every comparison. [M new-2 E22; S code-memory 44; code-files]
- F121 Siblings may share one name (Toolbox models are full of them) and names may hold dots. A dotted path is no address. [M old-1 E38; S code-studio B72]
- F122 Roblox keeps adding properties: one new one on 65 surfaces broke an exact match. Keep and write back what your class list does not know. [M mid-2 C6, E2]
- F123 Services cannot be made from model bytes, moved or swapped: set their values one by one. `Terrain`, `StarterPlayerScripts`, `CurrentCamera` and TextChatService's own children must stay; change what is inside. No script can read or set `Lighting.Technology`. [M old-2 E15; S code-files; code-memory 40, 46]
- F124 Asking for a service by path (such as `Teams`) creates it, so a read can change the place. Services can be renamed: use `GetService`. [M old-1 E29; S rules-1 A3]
- F125 A used Studio cannot be made equal to a fresh one: teams, settings, lighting, terrain, threads and event hooks stay, and real maps failed an exact comparison 4 of 4 times. Another place = another Studio, or `close_place` and `open_place` (F226: that comes out clean, windowless). Even two fresh ones differed in lighting mode in 2 of 5 runs. (windowed) [M mid-2 E2; new-1 E]
- F126 Replacing an instance breaks every link to and from it: set links last. `Serialized` is false for Size and Color, so it cannot say what to compare. [S code-files; code-studio B70]
- F127 NaN is never equal to itself, and JSON carries neither NaN nor infinity. String attributes read back as bytes. [S code-files]
- F128 A `.rbxl` header holds the number of instances at byte 20. The file extension must match the bytes: Rojo and Studio trust it. XML may begin with a BOM, spaces and `<?xml ?>`. [S bench 67; code-files]
- F129 From mid-January 2027 Roblox saves cloud places as `.rbx` archives by default, then models: a ZIP without compression with `manifest.jsonl` and `objects/`. Old readers may find empty scripts and give no error (U). Read both from the first day. [O headless 7]
- F130 A script holds at most 200,000 characters. One that is open in the editor takes new text only through `UpdateSourceAsync`. [M real-use E; S code-files]

## 9. Memory and CPU of Studio
- F131 Free RAM and commit are two walls. Emptying a Studio gives RAM back, never commit; when commit is gone, Windows refuses memory to EVERY program. Check both before a start. (22 Dec: limit 95.1 GB, 58.7 used) [M win 1f; mid-2 E3; S code-memory 1]
- F132 Never suspend a Studio. The others send it small messages; after 8 unread ones each further message blocks its sender for 5 s. 107 blocks in an hour made first commands hang 22 to 76 s; none after it was switched off. (windowed; windowless probably the same) [M mid-2 C1]
- F133 Memory pushed out with `EmptyWorkingSet` is lent: an idle Edit went 813 -> 60 -> 830 MB in 120 s. Only half shows as free: 1.5 GB given, 0.75 gained, 0.4 went into compressed memory. Count it as still in use. (windowed) [M rules-1 A8; new-1 B2]
- F134 Commit per Studio: windowless 1.6 GB (one), 1.7 in Play after a picture; windowed 2.7 to 3.0 idle, 3.4 to 3.7 in Play, 5.1 in heavy use (one). Nothing we tried lowered it. [M win 1f; code-memory 11; mid-2 B; new-1 B2]
- F135 Windowed on a hidden desktop, private: small place 0.9 GB in Edit, 1.75 in Play; real maps 2.3 to 4.3 GB in Play. The start itself takes 2.0 to 2.4 only with a hard working-set limit of 896 MB on it (about 1 s slower; lift it before Play); without the limit it took 8.8 GB of free RAM. Windowless is the reverse: cheap to open, dear in Play. [M new-2 B, E8; new-1 B2; lab 2; mid-2 B, E2; code-memory 10]
- F136 Count the PRIVATE working set over the whole process tree (`PrivateWorkingSetSize`, Windows 11 22H2 or later). The plain working set adds about 6 GB of shared pages. "Available" already contains the cache: subtract nothing twice. [S rules-2 A1; rules-1 A8]
- F137 Two starts must not use the same reading of free RAM: a new Studio takes its memory only seconds later. Book its full size first. [S code-memory 4, 5, 9]
- F138 Studio grows: 0.7 GB in the first hours, later 0.17 GB of commit an hour (windowed). Users saw 5 -> 10 GB in two hours of editing, and a map that went from 3.8 to over 14 GB while loading (U). Size at opening is not the peak. [M old-3 E18; mid-1 E21; U headless 5]
- F139 An idle windowed Studio burns 0.4 to 0.6 of a core. Ignoring its 1 ms timer (`IGNORE_TIMER_RESOLUTION`) brings that to about 0.2; short sleeps then last up to 16 ms, so never in Play. [M new-1 B1; code-memory 25; bench 30; O win 2e]
- F140 Script Analysis can eat memory (users, windowed): one idle Studio grew 1.1 GB a minute with it on (0.730) and not at all with it off, but only switching it off BEFORE the start helped. Another passed 100 GB with big data modules (since fixed). [U headless 5]
- F141 Pushing memory out while Studio loads, downloads or works makes it stall. Leave a two-player server alone too: suspended, it drops its clients; whether pushing memory out does the same is not shown. (windowed) [S rules-1 A8; code-memory 30]
- F142 Others take the RAM you free: type checks and light bakes of agents 0.9 to 1.4 GB each, 30 agent chats about 6 GB, the user's programs swing by 4 GB. [M new-2 E41, E42; S code-memory 6]
- F143 Windows itself held about 7 GB that looks leaked, two days after boot (6.4 million file objects, 1.7 million login tokens), growing maybe 0.25 GB an hour (guess from 6 minutes; part may be slow clean-up). A restart should give back 2.7 GB. Cause unknown. [M win 0]
- F144 With 12 GB left beside Windows and other programs, 3 of them kept free, so 9 GB for Studios: 5 to 8 windowless Plays at once, or about 20 idle ones. [G win 7]

## 10. Windows: processes, memory, files, pipes, focus
- F145 A process number alone is no identity. Windows reuses it at once; a guard once took another program for a Studio. Keep number + creation time + exe name, check before every action, hold an open handle from the check to the kill. [M mid-1 E25; S bench 1, 5]
- F146 A background program started from an agent's shell sits in the shell's job and dies with that call, its Studios too. Start it with `CREATE_BREAKAWAY_FROM_JOB`; if Windows refuses (error 5), start it without and say so. [M old-2 E25; old-4 E29]
- F147 A child inherits open handles, so a caller reading a pipe waits for the child's whole life (8.1 s against 0.1 s). Pass only the handles you mean. Use "no window", not "detached", or consoles of grandchildren pop up. [M bench 19; S bench 21]
- F148 Only `Roblox*`, `msedgewebview2` and `QtWebEngineProcess` under a Studio belong to it; a browser opened from Studio does not. A web view may be shared with another Studio: to close, kill only `RobloxStudioBeta` and do not wait for web views. A "child" older than its parent is a stranger. [M new-2 E25; S bench 2, 7, 8; rules-2 A1]
- F149 Exit code 259 looks like "still running", and a dead process with an open handle still shows. Wait on the handle. [S bench 4; rules-2 A1]
- F150 A killed Studio is gone in about 0.3 s; with RAM full up to 11 s was measured, and a code comment says 11 to 15 s (11 of 591 closes): wait at least 15 s before you call it failed. (windowed) Its files stay locked a little longer: retry the delete 12 times, 250 ms apart. [M mid-2 B, C4; S rules-2 A1; code-studio B75]
- F151 `WM_CLOSE` does not end a windowed Studio: 50 of 50 copies ignored it. Killing a throw-away copy at once lost nothing. [M old-1 E1, E2; old-3 E4]
- F152 A killed Studio leaves a harmless `.lock` file, and sound temp files `RBX<hex>`: 20 GB in a day. Delete the sound files only while no Studio and no launcher runs; while a Roblox Player runs, only those over 24 h old. An empty process list means "unknown": delete nothing. [M old-1 E3; S code-memory 32]
- F153 `taskkill` can hang on a full PC, and `taskkill //F //PID` from Git Bash killed nothing, silently. End processes through the Windows API. [M old-4 E36; S new-1 E]
- F154 A job object with `KILL_ON_JOB_CLOSE` ends every Studio in it when its owner dies: unsaved work is lost, so our report says not to use it for Studios. For throw-away copies it may fit (guess, not tried); a browser opened from Studio would die with it. A job memory limit caps commit; Studio would likely crash at it (guess). [O win 1c; G bench H4]
- F155 A hard working-set limit (`SetProcessWorkingSetSizeEx`, `QUOTA_LIMITS_HARDWS_MAX_ENABLE`) outlives the program that set it. Lift it before Play. [M mid-2 E2, E3; S bench 25, 26; O win 1b]
- F156 Size and time do not prove a file is unchanged: they caught 1 of 12 replacements, file id + change time + size all 12. Read again when the stamp is under 60 ms old. Folder times and listings come late. [M mid-2 E3; S code-files Windows]
- F157 Replacing a file fails at once while another program reads it ("os error 5"). Write beside it on the same drive, retry after 25, 50, 75 ms. `ReplaceFileW` keeps the old bytes, so you see whether somebody saved in between; it is not one step (F268). [M old-3 E33; new-1 E; S code-files Windows; code-studio B77]
- F158 A crash leaves NUL bytes in files being written: readers must skip bad lines. Several writers on one log lost 48 % of the lines: one writer only. [M mid-1 E26; old-2 E29]
- F159 `Map.rbxl` and `map.rbxl` are one file; junctions and hard links give a second path. Compare file ids. A folder walk that asks "is it a folder" skips a junction. [M old-3 E35; mid-2 E3; S code-files Windows]
- F160 Opening or reading a pipe or `\\.\CON` can block for ever, and "is it a file" says yes for a pipe. Check the name before you open, then the open handle's type; put a time limit on reads. [M old-1 E48; old-2 E31; S code-files Windows]
- F161 A folder watch can lose events (0 bytes, or error 1022): then read everything again. [S bench 52, 54]
- F162 Windows empties `%TEMP%`: 52 of 67 pictures were gone after 8 days. Folders under `C:\` are readable by every account, `%LOCALAPPDATA%` is not. [M rules-2 A1; old-2 E39]
- F163 Connecting to a closed local port takes about 2 s, because Windows tries again. The socket option `SIO_TCP_INITIAL_RTO` without retries makes it 0.2 ms. [M old-2 E26]
- F164 Closed connections stay about 120 s, and there are 16,384 outgoing ports. Loops of failed connects held 14,000 to 18,000. Pause between tries. [M old-2 E27; old-3 E30; new-2 E34]
- F165 Since 16 Dec 2026 a Studio plugin may call `localhost` but not `127.0.0.1`. `localhost` tries `::1` first: without a listener there each request costs 200 ms more, and another program on that port gets your calls. (windowed) [M mid-1 E1; S code-commands 28, 29]
- F166 Any web page can reach a local web server: refuse `Origin` and a foreign `Host`. One page with 80 `preconnect` links filled all 64 connection slots of a small server: 8 of 13 calls failed over 40 s. If your server is down, whatever answers on its port gets the token. [M old-1 E44, E46; S code-commands 86]
- F167 A server that hangs up early on a big request loses its own answer (0 of 20 arrived): wait 100 ms. One open socket shared by several threads froze in 3 of 3 runs, separate ones never. [M old-3 E32; new-2 E35]
- F168 Studios on a second desktop never showed a window to the user (43,613 looks in 25 min, 30 Studios). The desktop dies with its last handle: hold it. [M mid-1 E11; S bench 14]
- F169 All desktops share one mouse pointer: a first-person game on the hidden desktop locked the user's mouse at Play. Cure: give Studio a copy of the window station handle without the right to write attributes; its desktop name must not begin with `WinSta0\`. (windowed) [M mid-1 E9; S bench 12, 13]
- F170 On a full PC an empty command needs 0.35 to 9.8 s to start; with 16 busy loops a windowed Studio took 30 to 35 s, not 8 to 9: time limits must stretch. A listing of all processes costs 4 to 10 ms: one per round, not one per Studio. [M new-1 E; mid-2 B; old-4 B; S code-commands 70]
- F171 Command lines: double the backslashes before a quote and at the end, quote empty arguments. 32,000 characters work, 40,000 fail (`os error 206`). [M old-2 B; S rules-2 A1]

## 11. Graphics driver cache (NVIDIA)
- F172 The driver keeps shader files in `%LOCALAPPDATA%\NVIDIA\DXCache\*.nvph`: 16 or 256 MB, later exactly 8 GB. The Studio that gets the full one reads all of it: 6.5 GB of free RAM gone in 3 s, 12 to 27 s lost. [M new-2 E30; code-memory 18; win 3b]
- F173 Windowed this happens at the start; windowless at the first picture, or the first of a Play. A memory limit only delays it: lifted 3 s after a picture in Play, the read came at the stop (3 of 6). With a full file, keep the limit until 15 s after Play. [M new-2 E19; S code-studio B47; code-memory 23]
- F174 Delete files of 1 GB and more while no Studio uses them; the driver makes a small new one. Then no memory limit is needed, and a windowed open took 4.6 s, not 8.2. [M new-2 E30, E32; S code-memory 20, 21]
- F175 Each Studio running at once uses its own file: the last 8 hex digits of the name count up. Windows refuses to delete one in use. [S code-memory 19, 20]
- F176 This memory is not in private bytes: working set 7,854 MB, private 1,717. Watch free RAM, not only your own sums. [M new-2 E31]

## 12. Rojo and project files
Rojo 7.7.1. No Studio involved.

- F177 `Position` in a project file is lost: every part of the opened place sits at 0,0,0. Most sources say Studio drops it at the open, one says Rojo does; so your own builder must not write it either. Write `CFrame` (100 of 100 parts stayed). [M new-2 E21; mid-1 E15; S rules-1 A5; old-1 E41]
- F178 `rojo syncback --list -y` really writes and deletes files. It re-sorts `default.project.json` and wrote 627 files where 1 had changed. [M old-2 E36; mid-1 E16]
- F179 The end of a file name gives the script class; `init.*` turns its folder into the script. `.json` becomes a Lua table with sorted keys, `.txt` a StringValue, `\r\n` becomes `\n`. `.csv`, `.toml`, `.yaml`, `.jsonc`, `.plugin` scripts, `emitLegacyScripts: false` and `syncRules` exist too: name what you do not support. [M old-2 E43; S code-files Rojo]
- F180 Globs: `*` crosses folders, `**/` may match nothing, `!` keeps, the last match wins. [S code-files Rojo]
- F181 `Source` in a meta file beats the script file. A model file must have exactly one top. A nested `default.project.json` takes over its folder. Links use `Rojo_Id`, `Rojo_Target_*`, `$id`. Real projects use `"Attributes"` and `"Tags"`. [S code-files Rojo]
- F182 It writes colour codes even into a pipe when `TERM` and `NO_COLOR` are unset. A `rojo.exe` on PATH wins over the version a project pins with Rokit. [M old-3 E43; old-1 E40]
- F183 A build of the bench project took 110 ms, 96 of them in the Rojo process (start and work together). If your tool is killed, a Rojo it started goes on and still writes its output later (shown with a stand-in `rojo.exe`): end it with your tool. [M old-4 B; old-2 E35]

## 13. Roblox's servers (Open Cloud)
- F184 A Luau task in the cloud (beta): 5 new ones a minute per owner and address, 10 unfinished per place (then 429), 1 to 300 s, script 4 MB, result 4 MB, binary in 100 MiB and out 256 MiB, links live 15 min, only the last 450 KB of logs. Reads: 200 state and 45 log calls a minute. [O cloud 1]
- F185 One user also met an hourly limit no page names, for the whole account: 30 tasks on 23 Sep (then `retry-after: 3252`), called fixed on 6 Oct, back on 26 Oct, about 6 tasks on 16 Dec. Not known for our account. Obey `retry-after` and remember until when it is closed. [U cloud 1]
- F186 Such a task has no physics and no player, and the place's scripts do not start. It sees only saved versions and writes the game's REAL data stores: use a separate test game. [O cloud 1]
- F187 Tiny place, 7 and 8 Dec: a task 3.0 s (slowest 7.4, 11 runs), an upload 1.4 s (14 runs). [M cloud 5]
- F188 Game Server API (beta, 17 Dec): a `TEAM_TEST` server without any Studio. 5 per place, 1 start a second, 12 a minute, 45 other calls a minute; ends after 3 idle minutes; 404 in its first seconds; no stack traces, no word of players or pictures. Never tried here. [O cloud 2; headless 6]
- F189 Publish without Studio: `PATCH https://apis.roblox.com/assets/v1/assets/{placeId}`, 120 a minute, a USER's key (a group's cannot), `published` = `true` or it only saves; then poll. One user says it fails while a Team Create server runs. [O cloud 2; headless 6; replies]
- F190 That road does not update unions (`PartOperation`), `SurfaceAppearance`, `EditableMesh`, `EditableImage`, `BaseWrap`: such maps need Studio. Two uploads of one place can get the same version number. [O cloud 2; headless 6; M bench 72]
- F191 Roblox revokes keys when their owner is moderated: 5 of 11 were dead. This PC's key was refused 27 times (403) from 7 to 16 Dec; today's state is unknown. [M old-4 E38; cloud 0]
- F192 Repeat a write only after 429 or curl exit 1, 3, 5, 6, 7, 26, 35, 60; else it may have happened already. Hand curl the key by standard input; `-q` must be its first option. [S code-commands 90-92]
- F193 `HttpService` in Play: 500 requests a minute, calls to your own PC count too (488 worked). [M old-2 E8; old-3 E10]
- F194 Terms from 1 Nov 2026: no decompiling, no extra accounts or keys around limits; limits count per owner. [O cloud 3; headless 7]

## 14. How agents use a shell
Counted in 387 chats, 16 Oct to 22 Dec.

- F195 Agents cut 64 % of game calls (4,635 of 7,214) with `head`, `tail` or `cut`; that hides the exit code too. Verdict in line 1, reason in line 2, verdict again at the end. [M real-use B; agentcost 2; S rules-2 A1]
- F196 12 ordinary jobs took 127 calls; about 30 would do (a judgement). [M agentcost 2]
- F197 Agents wait by hand: 957 sleeps (190 min), 227 of them after Play, 236 wait loops (104 min). Answer when it is ready, not when it has begun. [M real-use B]
- F198 312 calls ran into the shell's 60 s limit or beyond. Claude Code gives 2 min by default. Codex waits at most 30 s at first, then the agent must wait again; the command runs on. When a shell call dies, the agent sends the same call again. [M real-use B; O agentcost 5; S code-memory 49]
- F199 The end of a background command wakes Claude Code, not Codex: there 28 % of 10,932 requests were empty looks (one user). [O agentcost 5; U]
- F200 Git Bash fails over about 6 KB a command (`unexpected EOF`). PowerShell 5.1 strips quotes, `>` writes UTF-16, files get a BOM. Take Luau from a file or standard input. [M real-use D; S rules-2 A1]
- F201 In an older tool 57 % of 347 failed steps were the interface: no target 53, not connected yet 45, wrong input 34, dead id 34, wrong world 26. The agent's code 15 %, RAM 8 %. [M real-use C]
- F202 Goals, counted by eye (plus or minus 30 %, one goal can count twice; trust the order, not the numbers): run code and read about 450, change and test 300, look 280, measure 115, click menus 70, two players 58, publish 29. [S real-use A]
- F203 106 of 260 opens (41 %) came after the same chat had closed its own Studio. 1 call in 5 only asked for the state. [M real-use A, B]
- F204 Agents do what an error text says, to the letter: never print a ready command you are unsure of. `close` follows `stop` in 165 of 165 scripts: a failed stop must not keep the close from happening. [M code-commands 82; S new-1 E; code-commands 81]
- F205 One page of manual is enough: fresh agents wrote the calls for 14 real jobs right in 28 of 28 (Opus), 27 (Sonnet) and 15 (Haiku). Closing gaps in the page helped (Haiku 31 of 42), the command's form did not. (judged by a model, no job ran) [M lab 9]
- F206 A small model errs about time: it reads the server right after a click (6 of 11 errors), or calls a button visible without looking at its parents (3). End a click or key only when the game has answered. [M lab 9]
- F207 Callers vanish often: a cancelled open left 3 GB for 2 h, a batch ran on for 144 s. [M mid-2 C9]
- F208 One bad UTF-8 byte in a log line or result breaks the whole JSON. "Lost" was then said of code that had run; a retry would run it twice. [M old-1 C7, E31]
- F209 Most log lines are Roblox's own asset noise: 95 % on a tiny place, about 98 % in older logs. On one real map 73 of 76 ERROR lines were "Failed to upload TexturePack ... 429": fold and count them. [M old-1 B; old-3 B; lab 2]
- F210 A wrapper line before the agent's Luau shifts every error line by one; `getfenv` makes a hash loop 5.2 times slower. [M old-1 E36]
- F211 One more turn re-reads about 142,000 tokens: $0.03 warm, $0.71 cold. The cache lives 5 min in a helper, 1 h in a main chat. [O agentcost 1, 5]
- F212 "Under 0.01 % errors" at 95 % certainty needs 29,956 clean calls in a row (arithmetic). [G tests G]
- F213 Middle values on this PC move 10 to 25 % from one block of runs to the next: compare A and B in turns. 5 to 10 runs cannot show a 5 % difference. [M old-4 B; new-1 E]

## 15. Several people and programs on one PC
- F214 A second tool, or a second home folder of yours, still shares RAM, the login, the Studio list, the plugin folder, `server.rbxl` and Studio's settings. [S mid-1 E20; new-2 E28]
- F215 The user's Studio is in every list and can show 9 to 10 GB in use (plain working set; an idle one at 9 GB had reserved only 3.2 to 3.4 GB, so most is not its own). One your tool started on a file looks the same from outside: write down what you started, touch nothing else. [M mid-1 B; old-4 B, E21; S new-1 E]
- F216 All Studios of a Windows user share one set of settings (the MCP switch is per Roblox account: F33), written at exit and 1 to 2 s after a save; you can put them back only while no Studio runs. One id in `GlobalSettings_13.xml` changes at every run. [M old-4 E13, E14; old-1 E7]
- F217 A file in `%LOCALAPPDATA%\Roblox\Plugins` loads in the user's Studio too, and two versions fight over it. All plugin settings share ONE file; writes at the same moment wiped it (17 Dec). `HttpEnabled` is saved in the place: setting it changes the user's game. [M old-3 E13; S rules-1 A3]
- F218 Any game script can read `ReplicatedStorage`: a key put there was read and worked. [M old-1 E32]
- F219 Windows remembers mute per program, so it silences the user's Studio too. Studio's own Mute is a toggle; only its reply tells the state. A copy of Studio's folder has a switch of its own: F264. [S rules-2 A2]
- F220 Sending keys resets Windows' idle clock, and typing moves no mouse: neither tells you that the user is away. [M old-1 E49]
- F221 `ClientSettings\ClientAppSettings.json` beside the exe sets fast flags (not tried here): allowed, but Roblox may change or remove a flag any week. Needs a restart, counts for all Studios, gone with each update. The supported way is Studio's own Flag Editor. [O headless 5; win 3c]

## 16. One warm Studio, many places (windowless, 22 Dec, 21:32 to 21:47, busy PC)
- F222 Start Studio with only `--headless`: 4.9 to 7.5 s, 421 to 429 MB, 4.3 core-seconds; idle it uses 7 % of a core. Then `open_place {studio_id: <its id>, file_path: <your copy>}`, work with the id it returns, `close_place`, next one. 31 places in 5 Studios without a failure. [M lab 10]
- F223 A place is ready in 1.0 to 1.8 s (small, 24 times) or 1.8 to 2.7 s (18.9 MB, 3 times). Open, one edit and close: 1.6 to 2.2 s and 1.0 core-second (14 in a row); a fresh Studio costs 6 to 7. [M lab 10]
- F224 With a real Play (open, start, read server and client, close): small 6.1 to 7.3 s and 5.9 to 7.5 core-seconds (7 times), the 18.9 MB map 11.2 s and 14.3 (once). [M lab 10]
- F225 `close_place` works while the game runs (11 of 11): 1.05 to 1.2 s small, 2.9 to 3.2 s big. So no stop is needed, and F86 cannot bite. With an edit and no Play the big map took 4.3 s; once, after pictures, 11.4 s. So answer first, close after, with its own time limit. [M lab 10, 11]
- F226 The next place was clean 17 of 17 times: `_G`, `shared`, an attribute, `Lighting.Brightness`. A thread and a `Heartbeat` hook that burned 69 % of a core were gone. Not checked: terrain, tags, plugin memory, the log. [M lab 10]
- F227 Studio's own settings stay: `settings():GetService("RenderSettings").QualityLevel` set in one place was still set in the next. [M lab 10]
- F228 The empty Studio grows: 424 MB at first, 556 after 14 places, 710 after 10 places with 8 Plays. [M lab 10]
- F229 After `open_place` the new id says "is not connected" for 0.02 to 1.2 s: ask until it answers. `open_place` took 1.02 s and `close_place` 0.52 s nearly every time, as if they wait a fixed time. [M lab 10]
- F230 The first picture of each PLACE costs 0.83 to 0.94 s in Edit, 1.24 s in a small game, 3.05 s in the big one, and 0.3 to 1 GB. Most comes back at `close_place`: 1,032 -> 766, 1,647 -> 900, 2,039 -> 976 MB. Later pictures: 0.12 to 0.15 s. Always 1920 x 1080. [M lab 11]
- F231 The first picture in the real game was nearly black, because the game faded in; the third was normal. Wait for the game, not only for the picture. [M lab 11]
- F232 `execute_luau` hands back only the FIRST value of `return a, b`; a table comes as JSON with string keys; `print` is not in the answer; an error text ends in `AssistantCommand:<line>: ...` behind a long prefix. [M lab 12]
- F233 In a Studio with its window on a second desktop the link is alive: `user_keyboard_input` and `screen_capture` answered. `execute_luau` and `start_stop_play` most likely work too: the old tool called them 35 and 41 times by itself, mostly in such Studios. A whole job: F262. That Studio held 3.1 GB private for a blank place in Edit; windowless holds 0.55. [M lab 12]

## 17. Warm Studios: longer, several at once, and the web switch (windowless, 22 Dec, 22:28 to 22:48)
- F234 One warm Studio served 250 places in 13 minutes (50 real Plays, 19 times the 19 MB map) without a failure. Every place was clean of the dirt of the one before: `_G`, `shared`, attributes, terrain, tags, gravity, light, CoreGui, teams, sound groups, log lines, threads. Small edit job 1.60 s (slowest 2.20), small Play 5.67 s (slowest 8.67), no slower at the end. [M lab 13]
- F235 It grows: empty 857 MB after 20 places, 968 after 100, 1,057 after 200, 1,091 after 240. [M lab 13]
- F236 Four warm Studios behind ONE `StudioMCP.exe` finished 57 mixed jobs in 102 s (2,015 an hour), six finished 56 in 83 s. No answer wrong or lost, with an endless script and a killed Studio among them. Private memory 3.7 and 5.7 GB on average, 5.2 and 7.4 at the peak. For the same mix of jobs, without the two faults: about 2,400 and 3,200 an hour. More than six was never tried. [M lab 14]
- F237 After Luau that never yields the link stays silent for this Studio, also for `close_place`. A dead Studio is not reported either: the call just stays open. So watch the process, give each call its own limit, end the Studio. Others on the same link go on; a new one answers 2 to 4 s later. [M lab 13, 14]
- F238 An empty windowless Studio starts in 2.0 to 3.3 s on a calmer PC (about 15 times), up to 7.5 s on a busy one. [M lab 10, 13, 14]
- F239 The 19 MB map often needs 5 to 12.7 s to close, whatever was changed. The log says "2 owners of its DataModel left 10 s after teardown": a wait of Roblox. After a `save_place` (0.80 s; small place 0.04 s) the close took 0.5 s (once each). [M lab 13, 15]
- F240 `HttpService.HttpEnabled = false`, set in Edit before the Play, shuts the web for every script of the game; no game script can switch it on. Switched on again in Edit while the game runs, the game stays shut. Code sent through the link is refused on the server, but in Edit it reaches the web whatever the switch says. [M lab 15]
- F241 Saved data is out of reach in a copy: `GetAsync` in a Play gives "You must publish this place to the web to access DataStore." [M lab 15]
- F242 A windowless Play that only waits costs 32 to 47 % of a core and 1.3 to 1.6 GB; all three worlds run at 239 frames a second. No public switch made it cheaper. [M lab 15]
- F243 A COPY of Studio's program folder (1.7 GB, 8.7 s to copy) starts windowless with its own `StudioMCP.exe` and plays. Roblox keeps only the newest version on this PC. Whether an old copy still starts after the next update: unknown. [M lab 15]
- F244 `<place>.lock` beside an open place holds the process number of the Studio that has it open. [M lab 15]
- F245 Pauses of agents inside one running game (5,042 real ones): half under 5 s, 90 % under 48 s, 95 % under 82 s, 98 % under 3 minutes. [M lab 15]
- F246 Without a window Studio mutes the game itself: the log says "Muted a headless playtest's client: true" at each Play. [M log of lab 13]
- F247 The game answers before `start_stop_play` says "started": asking at once saves 0.3 to 1 s (10 Plays, none failed). [M sources/lab/early.py]
- F248 The real past, 1,663 jobs on 29 days: 14.9 s of Studio per job; while a job ran it was alone 97 % of the time; the busiest hour ever had 42 jobs and 22 minutes of Studio time in all. Yet Studios were held for 111 hours, 10 of them inside a call. An empty Studio kept for 10 minutes plus one in reserve would hold 143 GB-hours over those days, one that ends after 1 to 3 minutes 26 to 49. [a sum over real calls, lab 17]
- F249 A windowless Studio that stays open does not renew the login by a clock: 0 renewals in 34 minutes, with a login up to 31 minutes old. 33 of 33 small local jobs went well, also after another Studio had renewed the login. Not shown: what it does when it needs the login (private textures, publishing). [M lab 16]
- F250 The link's list says nothing about the process behind an empty Studio, nor does its log. But each Studio holds one connection to the link's port (13469 here), and Windows' table of connections names the process: 4 on the list, 4 processes there. So a new id is ours when it is the only new one and our process the only new one on that port. [M lab 18]
- F251 Two programs that start a Studio at the same moment: when each looked at the link's list before it had the start lock, one took the other's empty Studio and its open failed. With both looks, before and after the start, under the lock, both were right. A look counts only when list and port agree twice in a row, as many numbers as Studio processes; then exactly one new number and one new process, ours. Two at once with that rule: both right, after 7.3 and 14.8 s (one try each). [M lab 20]
- F252 The log line `Login ready to enter User scope` marks a finished sign-in: in 395 of the last 400 Studio logs, in the middle 1.8 s after the start. The 5 without it lived longer than 10 s, so waiting for it needs a limit. [M lab 20]
- F253 `save_place` works while the game runs: 0.40 s and 0.1 core-s small, 1.18 s and 1.1 core-s for the 19 MB map. The file holds the edits exactly, random values and attributes too, and nothing the game made; the game goes on. Opened again after a close: 1.0 and 2.1 s, all there, and it plays. [M lab 21, once each]
- F254 The link's port (13469) belongs to ONE `StudioMCP.exe` of the whole PC, the first that came, also another agent's; all Studios and all later helpers go through it. 2,311 calls in 9 minutes through such a foreign one: none failed, the slowest 0.39 s. When it ends: F266. [M lab 22]

## 18. With a window, two players, sound (23 Dec, 00:06 to 00:29)
- F255 **Two players need no plugin, no port and no log.** A silent Studio with a window opens the copy; the link puts a server script and a player script into it and calls `StudioTestService:ExecuteMultiplayerTestAsync(2, args)` in Edit. The server script asks each player in order and ends with `EndTest(table)`; the call returns that table. From nothing to the answer with a click and two pictures of each player: 23.5 s (14.5 s after the test began). Six tests did all of it right. [M lab 23]
- F256 Such a test with two players: 4 Studio processes, 8.7 to 10.2 GB promised at the peak, about 5.6 GB less free memory, 98 core-s (empty map). The copies are children of the Studio that asked, so its job object holds them; they end by themselves 1.5 to 9 s after the answer. [M lab 23]
- F257 A click in a hidden window: three window messages, sent by a thread that stands on that desktop (`SetThreadDesktop`), to the innermost child window as big as the player's view, at `AbsolutePosition` + half the size + `GetGuiInset()` (58 points). From another desktop nothing arrives and nothing complains. The view of a fresh copy is 1 x 1 for 2 to 7 s: wait for a real size. A key goes the same way (`WM_KEYDOWN`, wait, `WM_KEYUP`): `W` for 1 s moved both players 16 studs. [M lab 23]
- F258 A player's own picture: `CaptureService:TakeScreenshotCaptureAsync` (`UICaptureMode.All` shows Roblox's buttons too), 0.2 to 0.35 s. The PNG lies in `%LOCALAPPDATA%\Roblox\tmp-capture-storage\wob-<process number><6 digits>` and stays there: delete your own. Windows' ways to copy a window give an empty view; `CreateEditableImageAsync` refuses the picture; without a window the call never comes back. [M lab 23]
- F259 `ExecuteMultiplayerTestAsync` works only from a Studio with a window. Without one: "can only be called from the edit DataModel", whether the place came through `open_place` or the start line. [M lab 23]
- F260 Two such tests that start 2 s apart get mixed: both servers and all four players loaded the second one's `server.rbxl`. Hold a lock from before the start until your own server script has said its number; a wrong number is a wrong place. The tool chat found it from its side, too: 6 of 496 two-player tests since 6 Dec look like that. [M lab 23, once]
- F261 A tool ended in the middle of such a test leaves the user's `server.rbxl` aside. Write down first what you borrow; the next start gives it back. [M lab 23, once]
- F262 Studio's link carries a whole job in a Studio with a window on a hidden desktop: edit, true light, a phone, Play, code on both sides, click, key, picture, stop (4 runs). 9.6 s from nothing until the place answers; 2.6 to 3.4 GB in Edit, 3.4 to 3.8 GB in the game (small place). [M lab 24]
- F263 A phone's screen: `StudioDeviceSimulatorService` through the link in Edit, only with a window. Without `SetScalingModeAsync(ActualResolution)` the picture shrinks to fit Studio's window. The game then sees touch. [M lab 24]
- F264 Windows keeps the sound switch per program path. A copy of Studio's folder (1.6 GB) switched off once stays off in later starts, also for all copies of a test with two players, and the installed Studio keeps its own. [M lab 25]
- F265 A Studio with a window takes one place in its life: `open_place` refuses while a place is open, and `close_place` never answers there (40 s after a game, 12 s untouched). [M lab 24]
- F266 When the helper that owns the link's port ends, every Studio on the PC loses its link in that second. Four of four came back by themselves within 14 s through the next helper. So never end a helper while any Studio hangs on it, also a stranger's; one helper is enough (F236). [M lab 26, once]
- F267 In Studio's log `Failed ws recv ... "No error"` is one closed place, not a fault; "forcibly closed" is a helper that ended. [M lab 26]
- F268 **`ReplaceFileW` is two moves.** A program that replaced small files as fast as it could was killed 400 times: 148 times the file was gone from its place, the old one and the new one both lay beside it; never a half or an empty file. So the next start has to make the second move. [M lab 27]
- F269 A player's own script sees clicks and keys posted into its hidden window (`UserInputService.InputBegan`), each once: so a lost one is noticed without any help from the game. The server's line that asks for them is read 4 to 120 ms after it was written. [M lab 23, one run; the times in all]

## 19. Found while building the new tool (23 Dec, build 0.752.400, windowless, our own copy of Studio's folder where it says so)
- F270 **Code sent through the link does not see the game's own modules.** `require` there gives a fresh copy, `_G` is empty, on the server and on the client. A real `Script` (client: `LocalScript` in `PlayerScripts`) made through the link WHILE the game runs starts in the same call and sees the game's modules and `_G`. It has a game script's rights only (no CoreGui). A mistake in its spelling is silence for the maker, a line in the log. [M lab/whose.py]
- F271 **Studio uploads by itself.** For every SurfaceAppearance or MaterialVariant whose file names no texture pack it makes one at each open, in Edit, from 0.8 s before to 3 s after the place is there, and sends it to `apis.roblox.com/assets/user-auth/`. Most are refused (429: 212,068 tries in 400 logs), some succeed: 252 different packs for 142 surfaces after one night, assets of the account signed in on this PC. A success is never logged. `FFlagEnableTexturePackGeneratorOnClient2=False` does not stop it. A copy whose surfaces were turned into empty items has nothing left to upload (proof run pending). [M lab/fit/packs.mjs, nopbr.py]
- F272 Studio's windowless worlds ran at 240 frames a second because the owner's own Studio setting says so. In a copy of the folder with `ClientSettings/ClientAppSettings.json` (`DFIntTaskSchedulerTargetFps` 60, `FFlagGameBasicSettingsFramerateCap5` False) all three run at 59; an open place burns 9 % of a core, not 18. Jump, fall and `task.wait` stay right. The copy can be made of hard links: no space, no time. [M lab/fit/flags.py]
- F273 A warm empty Studio with a place open stands twice on the link's list (itself and the place) and has two connections on the port, both of one process. Count connections, not processes. [M attack, lab/link.py]
- F274 Studio's log is quicker than the link: a print is in the file 20 to 45 ms later; "place open" and "closed" stand there 0.4 s before the link says so; the first values of server and client came 2.2 s after a game was asked for (link 3.0, `start_stop_play` 3.9). [M lab/short]
- F275 The link's own time limit kills what the code had spawned, too. Send `timeout` 900 and wait inside for a few seconds only. [M lab/lost]
- F276 A save can be one move: a Windows file transaction writes the target and the answer together, 240 of 240 kills right, and while a second program saved the same file all the time none of its 805 saves was lost. With a look and a rename 11 of 563 were. 12 ms small, 110 ms at 19 MB; NTFS only. [M lab/lost]
- F277 One in five windowless places waited over 0.5 s, one in twenty over 2.5 s, for an answer of Studio's own assistant service. [M lab/short, 800 places in two days' logs]
- F278 **The 5 s of a refused web call can be switched off.** Since 23 Dec 10:29 Roblox refuses (429) `apis.roblox.com/studio-assistant/v1/skills/assets` for nearly every place opened on this PC. Studio's web client then rests 5 s and asks again, and only then the place answers its first trip: an open costs 6.5 s, not 1.1. One more rule in our own switch file ends the rest, see F286 (opens 1.14, 1.16, 1.19 s, 6 calls refused, none rested; without it 6.46). `FFlagAssistantSkillsCloudSync` False does not help. It is not our number of opens: on 22 Dec 1,307 in one hour (401 in 5 minutes) had no refusal, and 94 refusals fell between 17:11 and 18:59 that day while no windowless Studio ran. [M lab/short/sync.py, logs of 22 and 23 Dec]
- F279 A value or a print that is not valid UTF-8 (`string.char(255,254)`, a binary attribute) makes `execute_luau` never answer. [M attack]
- F280 `open_place` on a missing file says `opened=true` with an empty place. A damaged file fails in 0.57 s with an error. `.rbxlx` took 6.8 s even at 200 bytes. [M attack]
- F281 Four pictures in Edit pushed an empty warm Studio from 432 to 876 MB of promised memory. [M attack]
- F282 A log line of Studio is cut at about 940 letters. [M lab/short]
- F283 The surfaces' packs (F271) are type 63, made by the login of this PC, not for sale, no price. `TexturePackContent` of a SurfaceAppearance holds the number; `rbx_binary` reads and writes it. 146 of 151 surfaces of the 19 MB map already have a known one. The switch `FFlagEnableTexturePackGeneratorOnClient2` does not stop the uploads. A copy without the surfaces (`lab/fit/nopbr.py`): 0 tries, and it closes in 3.0 s, not 5 to 12. [M lab/fit]
- F284 Today's tool gives such wrong answers (F270) with an OK: the game's scripts printed 299 and 76, both of its `run` steps returned 0. [M exam job 41]
- F285 `rojo build` on this PC: 169 files 2.6 s (one 25 MB model in XML), 878 files 0.45 s, 3,969 files (451 MB) 3.2 to 4.0 s. Looking at size and time of all those files: 1, 39 and 83 ms. [M]
- F286 The way around F278: one more rule in Roblox's own list of retry rules, only for that address: `DFStringHttpRetryOverridesDsv2` and `FStringHttpRetryOverridesDsv2Static`, both = Roblox's own value + `|429:GET:apis.roblox.com:/studio-assistant/v1/skills/assets:none::`. The first one alone, with only our rule in it, does nothing (rested 5 to 5.45 s in 8 Studios of 8). Roblox's own value stands in `%LOCALAPPDATA%/Roblox/ClientSettings/StudioAppSettings.json`; `studio.rs` reads it there at every start. In the same minute an open took 6.46 s without it and 1.14 to 1.19 s with it; six calls were refused, none rested. [M lab/short]
- F287 Whose is a new number on the link's list? Ask each new one to open a file in a folder that does not exist: the log of OUR Studio names that file (0.45 s). No table of connections needed. [M lab/short]
- F288 The same open place can be used again after a game: stop 1.8 s and play 3.5, against close, open, play 12.2 (9 MB, with the wall). Nothing of the game was left in Edit (3 of 3: attributes, collision groups, `_G`). [M attack]
- F289 By day, PC 97 % busy with others, 60 frames, the big map without its surfaces: 2 Studios made 711 jobs an hour, 4 made 1,135 (one run each), 4.2 and 5.4 core-s a job, 1.2 and 2.5 GB. The link answered in 0.08 s in both. Cleaned of its surfaces the big map closes 0.08 s after the call in Studio's log, not after 10 s. [M lab/fit]
- F290 The log carries every answer whole: 936,000 letters in one value from server and client, 41 answers among 26,771 lines of noise in 1 s, two sides in one moment: none lost, none out of order, no noise line missing. A line is cut at about 940 letters, so ours have 800. [M lab/short/ask.py]
- F291 In Edit `_G` lives on from one trip to the next; `Script.Source` can be set by a trip into the running server and client, `loadstring` is off there. Keys and clicks sent through the link reach a game without a window (key down seen after 59 ms, click after 452). [M lab/short/base.py]
- F292 Studio takes no stop before the player's side has loaded, however early the server has answered: 2.3 s after the first word on a small place, 4 to 6 s on the 19 MB map. Until then a stop says "Start play hasn't finished yet" and a close "The place is busy". The end itself takes 0.5 to 1.3 s (2.2 to 2.8 on the big map); the log says `Stopped the playtest` 1 s before the link answers, and Edit takes the next trip at once. [M lab/short/after.py]
- F293 Through kit itself, one Studio, PC busy, four jobs in a row that read one value on the server: from answer to answer 6.4 s and 3.6 core-s on the same open place, 7.8 s and 5.5 core-s with close and open. Edit parts only: 1.6 s, 1.0 core-s. Does Edit still hold what the file holds? Count only the services a file has: `MemStorageService` changes by itself (136, then 134). [M lab/short/real.py, one run]
- F294 Right after a refused `open_place` Studio refuses the next one, too, for some 40 ms: "already has a place open in a headless session". Ask again. [M]
- F295 Studio writes its own process number into its log 1.5 s after it was born, before it signs in: `Constructing UIThreadNotifier for process '4711'` (120 of 120 logs, with and without a window). So a log and its Studio belong together without a guess. The sign-in line came 3 s after the birth on a quiet PC, once after 53 s on a full one. [M]
- F296 What a script prints in Edit during `execute_luau` stands in the log before the link has the answer, whole, also when the script then hangs for ever; the link's own answer is cut at about 100,000 letters. [M lab/short/real.py]

## Sources disagree
- D1. How long may `execute_luau` run? 60 s whatever you ask [S rules-2 A1, older Studio], or 300 s by default and 900 at most [O tools.json]. Test: `timeout` 120 with `task.wait(90)`.
- D2. Is an edit that only sets attributes lost? Yes [O first-post; M old-2 E1]. No, three windowless files were right [M new-2 E10], but that tool may add a folder first. Test: set one attribute, `save_place`, read the file.
- D3. Save during Play: saves the Edit place [O first-post], or answers `Busy` [O tools.json]. Test: save 5 s into a Play, read answer and file.
- D5. A file that is open in another Studio: opens read-only [O tools.json], or fails with "couldn't open place ... open in another Studio" [O first-post]. Test: open one file twice.
- D6. When does a Studio's id change? After Play, Stop or a restart [S rules-2 A1], or when its place closes [O docs-mcp]. Test: list before, during and after one Play.
- D7. Memory of a windowless Play: 1.05 to 1.8 GB here [M F62]; elsewhere 0.9 GB, or "about 4 GB" and "never run two" [U headless 5]. Test: your biggest map, private and commit.
- D8. Can a picture in Edit pull in the 8 GB cache file? No, 2 of 2 [M new-2 E18]; yes [S code-studio B47]. Test: one Edit picture with a full file, free RAM every 0.2 s.
- D9. Two-player tests: one at a time, since they share `server.rbxl` [M mid-2 C7], or two at once (F99) [M new-1 B]. Started 2 s apart they mixed (F260). Test: ten pairs, the second once the first server has said its number.
- D10. Cloud tasks: 5 a minute [O cloud 1], about 30 or about 6 an hour [U cloud 1]. The page also says both that a task can save the place and that it cannot. Test (owner's yes): one task every 12 s until the first 429; one `SavePlaceAsync` in a test game.
- D11. `.rbx` for an old reader: take the `.rbxl` inside it (staff), or scripts may be missing there [U headless 7]. Test: save one real place as `.rbx`, count its scripts with your reader.
- D12. 500 web requests a minute: shared by plugin and game [M old-2 E8], or per caller (a guess, old-3 E10)? One probe made 600 in 2.5 s [M old-2 E9]. Test: in one Play 300 from a game script and 300 from MCP code.

## Nobody knows yet
- N1. Does a map saved by the preview Studio work on live servers (F113)? Save, open in a normal Studio, publish to a test game, join.
- N2. How often is one world wrong, in both directions (F76)? 50 cases with known answers, also in real Play.
- N3. What leaks after many restarts of one world, and why did 1 of 8 end Studio (F80, F83)? 100 restarts, private memory and exit code each time.
- N4. Windowless: how often does Play never load, how often is a stop lost (F85, F86)? 500 Play and stop pairs.
- N5. The cause of F67. 1,000 stops after a picture, 1,000 without one.
- N7. Where does one `StudioMCP.exe` slow down? Six Studios were fine (F236). Add 5 at a time up to 40, time one small call.
- N8. Does suspending a windowless Studio, or pushing its memory out, hurt the same way (F132, F133)? One of three for 60 s; time calls to the other two.
- N9. Does Script Analysis eat memory windowless (F140)? The map with the biggest modules, 10 min idle.
- N10. Does an old windowless Studio still start after an update, or does it update itself (F13)? A copy of today's folder is kept in `C:/tmp/kit-final/lab/rs/studio-0.752.400.7521760`: start it after the next update.
- N11. Does a windowless Studio make any sound? Studio mutes the game itself (F246); nobody has listened. Play one sound, read the Windows mixer.
- N12. What slows starts after about 1,000 (F5)? 1,200 blank starts after a PC restart, as a curve.
- N13. Can the driver's cache be limited for Studio alone? NVIDIA's `PS_SHADERDISKCACHE_MAX_SIZE_ID` (`0x00AC8497`, in MB, default 16 GB) [O win 3b]. Set 256 for Studio's exe, look at the files after a picture.
- N14. What eats Windows' own memory (F143)? Read the pools after a restart, again after 100 starts.
- N15. Does `BELOW_NORMAL_PRIORITY_CLASS` (children inherit it [O win 2a]) keep the PC smooth without slowing Studio? 8 Studios at once, with and without.
- N16. Game Server API: start time, and do scripts and physics run (F188)? One start in a test game (owner's yes).
- N17. Does ending a Studio in mid-renewal sign everybody out (F24)? Only with the owner beside you: one end within 1 s of a renewal.
- N18. Is the crash with new replication fixed (F58)? After each update one Play with the property on.
- N19. How often does a second try fail right after a first one? 250 places in one Studio were clean (F234), so failures are too rare to tell. 1,000 real jobs over a night, on several Studios.
- N22. The helper that owns the link's port ends (F266): how many seconds are all others cut off, do their numbers stay, what does a call under way get? `sources/lab/owner.py`, one minute, only while no other helper runs (the hub of today's tool has one all day).
