# Developer switches

The `--dev-free-flight` switch starts with the free-flight camera instead of player collision.
While it flies, the camera shows its position, eye height and angle as `x,y,z=(X,Y,Z) ang=DEGREES`,
in decimal so that the HUD font can't blur its digits, ready to paste into
`redlink dev snapshot --at`. The world keeps running meanwhile.

The `--dev-freeze` switch stops the world: monsters, missiles, sectors, lights and animated textures
stand still, and only the view moves. It works with or without `--dev-free-flight`.

The `--dev-double-escape-quits` switch makes a second Escape press while the Doom menu is open close
the game. By default, Escape closes the menu and resumes play.

The `--dev-loading-screen-min-seconds` switch sets a minimum display time for successful native
loads. The WAD loader still runs while the screen is visible; if loading finishes sooner, Redlink
keeps rendering the loading screen until the requested time elapses. Its default is `0`, which adds
no delay. For example, use `--dev-loading-screen-min-seconds 2` to keep each short load visible for
at least two seconds.
