# Verification methodology

How to find out whether a change to Redlink is right, and how to say so. It is for anyone who changes the code, people
and agents alike.

[Engineering standards](engineering-standards.md#testing) hold the rules: what must be tested and which checks must pass
before a commit. This document describes the method behind them: which check proves which claim, how to run it, and
what it can't show.

## The idea

A check is worth something only if it could have failed. Before you change anything, write down the claim the change
makes, then pick the check that would catch it being false.

1. **State the claim.** "Nothing a player notices changes", "this door now opens as in the original", "this is faster".
2. **Pick the checks** from the table below. Most changes need two or three, not all of them.
3. **Record the state before the change.** A baseline taken afterwards proves nothing.
4. **Make one change**, run the narrowest check, read its output, and only then make the next change.
5. **See the check fail once**, by breaking the code on purpose or by running it on the old code.
6. **Run `cargo xtask check`** on exactly what will be committed.
7. **Report** what passed, what failed and what was not run.

| The claim | What proves it |
|---|---|
| A refactoring changes nothing | [Recorded baseline](#recorded-baselines), plus the existing tests |
| A commit only moves code | [Diff of the moved lines](#commits-that-only-move-code) |
| A rule is right | [Unit test](#tests-in-the-repository) and the [original's routine](#comparing-with-the-original) |
| It behaves as the original does | Values read from the original's source, and a played map |
| Bad input can't crash it | Property tests and [damaged maps](#damaged-input) |
| It is faster | [Alternating measurements](#performance) on a heavy map |
| The picture is right | [Snapshots, view coverage](#the-picture) and a look at them |
| It works for a player | [A run of the game](#running-the-game) in 16:9 and 4:3 |
| The tests would notice a mistake | [Mutation testing](#do-the-tests-notice) |
| The commit is complete | [Check of the staged snapshot](#checking-the-commit-itself) |

## Tests in the repository

They run in `cargo xtask check`, stay forever, and come first.

* **Unit tests** sit beside the code in `tests.rs` or `tests/`. Assert what a player or caller could observe, not how
  the code gets there. A bug fix gets a test that fails without the fix.
* **Several rates.** Movers and movement are tested at more than one step rate or frame partition, so no result depends
  on the frame rate by accident.
* **Two ways to the same answer.** Where a fast path exists, test it against the slow, obvious one. The line grid, for
  example, is compared with a search of every line.
* **Property tests** generate input and check what must hold for all of it, as
  [`generated_input.rs`](../crates/resources/tests/generated_input.rs) does for the decoders. Commit the failing case it
  finds.
* **Ceilings.** [`allocations.rs`](../crates/engine/tests/allocations.rs) caps what a world tic allocates. A change may
  lower such a number, never raise it.

Unit tests use small rooms built in code. They can't show that 68 real maps still play the same.

## Recorded baselines

This is the main tool for refactoring, and for any change that should affect only some cases. The *probe*,
[`redlink-probe`](developer-tools/tools.md), plays real maps by script and writes a fingerprint of everything that
happened. [`cargo xtask compare-play BASE`](developer-tools/tools.md) runs it for the commit before the first change
and for what is staged, and compares the files. Do that after every step. It covers most of the points below. For what
it doesn't reach, write a temporary one the same way.

1. Add a temporary probe in a copy of the repository, as an example or a test module. It may use private code. It is
   never committed.
2. Play every map of Freedoom 1 and 2, and some harder WADs, with a fixed seed and a scripted player who walks, turns,
   shoots and uses things. Let the world run on afterwards.
3. Force what a walk won't reach: use, cross and shoot every line with a special, from both sides.
4. Every few tics, hash the complete state: the player, actors, planes, movers, lights and random numbers. Write one
   line per map, so a difference points to its map.
5. Run the probe twice on the old code first. If the two files differ, the probe isn't deterministic and can't be used.
6. After each commit, compare. **Every difference is a bug, or a named exception** that you can explain and report.

Small domains need no sampling. When the translation of special numbers was rewritten, old and new were compared for all
65,536 numbers under every compatibility level.

Vary the frame rate, 35 and 100 Hz for example. It changes how the work is divided, which is where ordering mistakes
hide.

A baseline shows that behaviour is *unchanged*, not that it is right. An old bug passes it.

### Damaged input

Use the same probe with broken maps: flip bytes, cut lumps short, point indexes outside their tables. Compare the old
and new results, errors included. A broken map must give the same error as before, and must never panic. Promote what
you find to a small test in the repository.

## Commits that only move code

Moving code should be its own commit, so that it can be checked by itself:

* Compare the removed and added lines. Only imports, visibility and file headers may be new.
* The number of tests is the same before and after.
* The baseline is the same.

## Comparing with the original

The [vanilla target](compatibility/status.md#vanilla-target) is Doom 1.9, and its released source decides what is right.

* Name the routine you compare with (`P_ChangeSector`), in the code or the test, so the next reader can look it up.
* Take expected values from that source, never from what Redlink does now. A test built from the current output only
  protects the current mistakes.
* For tables, compare by script. A comparison of all 139 line specials with the original took minutes and found one that
  had the wrong trigger, though unit tests covered the table.
* Never copy code or tables; see [Source and asset provenance](engineering-standards.md#source-and-asset-provenance).

## Do the tests notice?

* **Break it on purpose.** Change the number or turn the condition around, and watch the new test fail. Then undo it.
* **Mutation testing** does this by machine; see [Mutation testing](engineering-standards.md#mutation-testing). A
  surviving mutation means a missing assertion or a change that makes no difference. Find out which.

## Performance

Measure a claim about speed, and measure both versions the same way:

* Use release builds of both, in separate target folders, at the same window size, with vsync off.
* Alternate the runs: old, new, old, new. Two runs of the same build show how much the machine itself varies. A gain
  smaller than that is no gain.
* Throw away the first interval; shaders, caches and clock speeds are still settling.
* Measure monsters on maps with at least 200 of them. Use `redlink dev actor-sim` for the simulation alone and
  `redlink dev frame-stats` for whole frames ([reference](developer-tools/tools.md)). With `--fire`, add `--god`;
  otherwise the player dies and later intervals measure a view without a fight.
* Before optimizing, find where the time goes with a profiler or repeated stack samples. Don't guess.
* Compare the result too. Faster code must still match the [baseline](#recorded-baselines).

Record the map, the machine and the numbers with the claim. Drop a change that turns out slower, and say so.

## The picture

* `redlink dev view-coverage` counts pixels nothing was drawn to, from sample views of whole maps. Save the report
  before a change to walls, planes or nodes, and compare it after.
* `redlink dev snapshot` draws one view to a PNG without a window. Draw the same view before and after, on the same
  graphics backend.
* Then **look at the pictures**. A clean report means that nothing was left empty, not that the right thing was drawn.

## Running the game

Some mistakes show only in the real program: input, menus, switching screens, layout.

* Build a small map for the question, with the door, switch or crusher right in front of the player, so one short run
  shows it. Don't commit it, or any other WAD.
* Run it once in 16:9 and once in 4:3 (for example 1280x720 and 1024x768). Every [graphical
  feature](engineering-standards.md#screen-aspect) must work in both.
* Where no screen is at hand, run it on a virtual display, send the keys by script, and save screenshots. Look at each
  one. Use a display of its own, so the run doesn't take over somebody's desktop.
* A script presses keys at a fixed moment. It can't judge how something feels. Leave that to a person, and say so.

## Checking the commit itself

The working tree often holds more than the commit. Check what is staged:

```sh
cargo xtask check --staged
```

This catches a file that was never added and a commit that builds only together with the next one. It ends with the ID
of the tree it checked, which `git write-tree` prints for what is staged now. For an existing commit, use
`cargo xtask check --commit REV`.

## Native target evaluation

The [Native target evaluation](../.github/workflows/native-target-evaluation.yml)
workflow checks the [supported build targets](../README.md#build-targets) and
additional Linux and Windows targets on GitHub-hosted runners. It runs only
when manually dispatched. It does not publish releases or require a version tag.

Once the workflow is on the default branch, open **Actions → Native target
evaluation → Run workflow**, select the branch and start the run. With GitHub
CLI, the equivalent commands are

```sh
gh workflow run native-target-evaluation.yml
gh run list --workflow native-target-evaluation.yml
gh run watch RUN_ID
```

Replace `RUN_ID` with the ID from the list. The jobs check the workspace, run
tests and build the release executable for each target. Windows GNU is
cross-compiled on Linux, so its tests are linked without being run. The
32-bit Linux tests run on a 64-bit host. Each macOS architecture runs its
own tests natively.

The separate [tag workflow](../.github/workflows/tag-builds.yml) builds both
macOS archives on Intel runners. It checks each architecture and ad hoc
signature and runs `--version` on the Intel executable. Use the manual
workflow above to run the Apple silicon tests.

The results establish build and test status for the selected revision.
GPU tests can skip when no adapter is available. Verify a presented frame
on each platform and backend separately, as described in
[Graphics backend selection](architecture/platform-rendering.md#graphics-backend-selection).
The workflow does not change the supported target set or produce universal
macOS packages.

## Screen transition integration test

The default suite generates a small room, switch textures and intermission
art in memory. It checks at 4:3 and 16:9 that pressing Use changes the
rendered switch and that the melt starts with that frame. No external IWAD
is required. The pixel check skips if a headless graphics device is unavailable.


With Freedoom Phase 2 version 0.13.0 and a working GPU adapter, run this
from the workspace root. Adjust the IWAD path as needed.

```sh
REDLINK_TEST_FREEDOOM2="$PWD/freedoom2.wad" cargo test -p redlink --bin redlink exit_switch_is_drawn_before_the_intermission_melt -- --nocapture
```

The optional compatibility test also runs at 4:3 and 16:9. It opens and closes the menu over a level,
then places the player by MAP01’s exit switch and presses Use. It checks
that the level draws the flipped switch before intermission and that the
melt starts with those pixels. Without `REDLINK_TEST_FREEDOOM2`, the test
prints a skip message and returns.

## Checking documents

Documents make claims too, and they go stale in silence.

* Read each statement about the code next to the code it describes. Look hardest at "not implemented", "yet", "for now"
  and "currently", at lists of supported things, and at numbers.
* Search for names of functions, files and settings that no longer exist, and test every link and heading anchor.
* Try what the document says works. Run the command; build the target.

[Keeping documents true](engineering-standards.md#keeping-documents-true) says when this is due.

## Reporting

Say it so that the reader can decide whether to trust the change:

* **Passed, failed, not run.** Name all three. "Should work" is none of them.
* **The scope of the evidence:** which maps, rates, machine and backend.
* **Old or new.** Run the old code to find out whether a fault you found is yours. Report an old one apart from your
  change and put it in the [working TODO](TODO.md), unless it belongs to the task.
* **What stays unknown.** A skipped GPU test is not a passed one.

Afterwards, delete the temporary folders you made, and stop only the programs you started.

## What this can't show

* A baseline can't tell right from wrong, only old from new.
* Scripted players visit a small part of what people do. Playtesting finds what no script looks for.
* Results from one graphics card, driver or system say little about another.
* Freedoom and test maps don't stand in for the commercial IWADs. Those checks need a contributor's own copy.

See [Compatibility status](compatibility/status.md#evidence-standard) for the evidence a compatibility claim needs.
