# The task

`Town.rbxl` in your folder is a small Roblox game. When its laser is switched on (`workspace.Laser.Enabled = true` on the server), the script `ServerScriptService.Vault` lowers the vault's door and then sets `workspace.Door.Open` to true. Change the game:

1. When the door has been open for 3 seconds, it goes back up to exactly where it was, the laser goes off, and `workspace.Door.Open` is false again. After that, switching the laser on opens it again, as often as you like.
2. The player gets a button on the screen with the words `Open vault`. A click on it switches the laser on, on the server. A click while the door moves or is open does nothing.

Save the changed place as `out.rbxl` in your folder. `Town.rbxl` itself stays as it is.

Prove it in the running game before you finish, with a real mouse click on the button, not by calling your own code:
- the click opens the door, 3 seconds later it is closed again and back at its old height;
- a second click opens it again;
- one picture of the game in which the open door or the button can be seen.

Fix what does not work. Be done when all of that has really happened in the running game and `out.rbxl` holds the change.
