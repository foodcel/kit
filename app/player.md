# The Roblox Player tab: what the tool behind it writes

The tab shows every Roblox Player that agents have open and what they do in it. It opens, starts and installs nothing: it
reads a folder. The tool that opens the players does not exist yet; when it writes this folder, the tab lives.

- Folder: `KIT_PLAYER_HOME`, else `%LOCALAPPDATA%\kit-player`.
- The files are kit's own, name for name: `now.json` (new every second), `line/`, `jobs/<n>/`, `days/<day>.jsonl`, `pause`.
- `now.json`, `studios`: one entry for each open player, however many: `pid`, `state` (`plays` with `job`, `part` and
  `since`; `empty` when it is open and free), `gb`, `cpu`. Optional `name`: what the tool calls that player, "Player 3".
  Never the name of a Roblox account.
- A picture that a job takes lies in `jobs/<n>/`, as with kit. The newest one is what the tab shows.
- Pause: the file `pause`. Stop: the program that `now.json` names in `exe`, called as `stop j<n>` with `KIT_HOME` set to this folder.
- It asks nothing: a publish goes through kit alone.
