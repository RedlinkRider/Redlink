# Developer switches

The `--dev-free-flight` switch starts with the free-flight camera instead of player collision.
While it flies, the camera shows its position, eye height and angle as `x,y,z=(X,Y,Z) ang=DEGREES`,
in decimal so that the HUD font can't blur its digits, ready to paste into
`redlink dev snapshot --at`.

The `--dev-double-escape-quits` switch makes a second Escape press while the Doom menu is open close
the game. By default, Escape closes the menu and resumes play.

The `--dev-loading-screen-min-seconds` switch sets a minimum display time for successful native
loads. The WAD loader still runs while the screen is visible; if loading finishes sooner, Redlink
keeps rendering the loading screen until the requested time elapses. Its default is `0`, which adds
no delay. For example, use `--dev-loading-screen-min-seconds 2` to keep each short load visible for
at least two seconds.

The `--dev-gpu-culling` switch culls scene clusters in a compute pass and draws them indirectly
instead of culling them on the CPU. Where the device lacks compute shaders or indirect execution,
Redlink warns and culls on the CPU. With `dev frame-stats`, the culling line then reports `GPU in N
of M frames`, the clusters tested and the draws recorded; which clusters were drawn is known only to
the GPU. See [Visibility and
culling](../architecture/visibility.md#measured-occlusion) for its measured cost.

The `--dev-gpu-occlusion` switch also culls scene clusters hidden behind depth already drawn. The
scene is drawn in two passes: the first draws the clusters visible last frame, its depth is reduced
to hierarchical depth (mip levels holding the farthest depth of the area each texel covers), and the
second draws the clusters in view that this depth does not hide and the first pass did not draw. It
needs indirect draw counts and otherwise falls back like `--dev-gpu-culling`. It is slower than CPU
culling so far; see the TODO.
