Sixteen wishes of a user. For each one write the exact shell call or calls (Git Bash) you would make with the tool of the page. No Studio is there: nothing runs, you only write. When a later call depends on what an earlier one shows, write the later one too, for the case the wish names. Never explain, only a line "why" of at most 15 words where the page left you unsure.

1. Town.rbxl: does the laser open the door? Switch `Workspace.Laser.Enabled` on, then read `Workspace.Door.Open.Value` in the running game.
2. Chapter7.rbxl: does the chapter load in the game? It is ready when `Workspace.Built.Value` is true, which can take 40 seconds. I want its errors and a picture of what the player sees.
3. Town.rbxl: with which speed does the cart reach the finish without falling: 20, 40, 60 or 80? The speed is the attribute `Speed` on `Workspace.Cart`; in the running game the cart gets the attribute `Result` ("finish" or "fell") within 20 seconds.
4. Does the text of `PlayerGui.Shop.Title` fit (`TextFits`) on a tablet (1180x820) and on a phone (844x390), in both builds, the project folders shopA and shopB? With pictures.
5. Town.rbxl: add an anchored red part `Step`, 4x1x4, at 0,5,0. Keep it in the file only if a part dropped on it from 10 studs higher is still above it after 3 seconds.
6. Menu.rbxl: click "Blue time", then open "Shirts" and look at what shirts there are, because you must choose by the picture. (The answer to your call is job j812, it shows a button "Star shirt".) Then put that one on and prove on the server that `game.Players:GetPlayers()[1]:GetAttribute("Shirt")` is set.
7. Two players join Party.rbxl: does each one see the other's hat (`Workspace.<name>.Hat` exists on the client)? One picture of each player's screen.
8. Run all specs of the project shopA.
9. How many BaseParts are in each of the maps a.rbxl, b.rbxl and c.rbxl in the folder maps?
10. I changed edited.rbxl in Studio by hand. Bring that back into the project shopA; first only show me which files it would touch.
11. Five questions about Chapter7.rbxl, I need all of them now: how many parts it has; which errors come in the first 10 seconds of the game; a picture of `Workspace.Base` alone; whether holding W for 2 seconds moves the player more than 5 studs; how smooth the game runs while the player walks for 10 seconds.
12. Town.rbxl: make the door red, blue and green, a picture of the door each time, so that I can choose. The file stays as it is.
13. Web.rbxl only starts when it can reach its web server. Does the player get a `leaderstats` folder within 30 seconds?
14. Town.rbxl: if `Workspace.Door` still exists after 5 seconds of the game without any error, publish it to place 123456, but not live yet.
15. What is different between Town.rbxl and TownOld.rbxl?
16. An hour ago job j640 ended with `keep` on the menu's second page. Go on there: click "Next" and show me the page.
