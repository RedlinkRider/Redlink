# Developer switches

Options > Developer Tools has most of these switches too. Free-Flight Camera and Freeze World last
until the next level, which starts as the command line says, and are never saved. Show Position,
Show Renderer Info, Show World Tics, Hide Weapon and Double Escape Quits are saved in `redlink.cfg`. Builds without
the `devtools` feature leave the category out and ignore the saved values.

Show Position shows the line described below while playing too. Hide Weapon draws the view without
the weapon in hand, which still works and fires.

Show World Tics shows the current level's 35 Hz simulation count below messages and position
text. The count resets on a new level or restart and stays still whenever the world is paused.

Show Renderer Info adds lines at the top right, updated with the frame rate: the graphics backend,
the [clusters](../architecture/visibility.md) drawn of those tested, and the draw calls,
all per frame. When the GPU culls, the CPU never learns how many clusters were drawn, so the lines
say so and give the number tested. They stay empty while `redlink dev frame-stats` measures,
because both read the same counters.

The `--dev-free-flight` switch starts with the free-flight camera instead of player collision.
While it flies, the camera shows its position, eye height and angle as `x,y,z=(X,Y,Z) ang=DEGREES`,
in decimal so that the HUD font can't blur its digits, ready to paste into
`redlink dev snapshot --at`. The world keeps running meanwhile.

The `--dev-freeze` switch stops the world: monsters, missiles, sectors, lights and animated textures
stand still, and only the view moves. It works with or without `--dev-free-flight`.

The `--dev-double-escape-quits` switch makes a second Escape press while the Doom menu is open close
the game. By default, Escape closes the menu and resumes play.

The `--dev-loading-screen-min-seconds` switch sets a minimum display time for successful native
loads. A positive value bypasses the normal 150 ms threshold. If loading finishes sooner, Redlink
keeps rendering the loading screen until the requested time elapses. Its default is `0`, which adds
no delay. For example, use `--dev-loading-screen-min-seconds 2` to keep each short load visible for
at least two seconds.
