# Presentation UI architecture

This document defines the ownership boundary for Doom's screen UI and the staged extraction from `redlink` into
`redlink-ui`.

## Responsibilities

`redlink-ui` owns reusable screen presentation: bitmap-font layout, positioned text and pictures, timed animations, the
layout helpers for a screen's items, both HUDs, every menu page and the developer menu. It consumes resolved WAD
resources and presentation snapshots, then produces `ScreenSprite` batches for `redlink-render`. It also tells which
item, row or scrollbar position a point is on.

The app keeps the state, keys, sounds and settings behind them, and passes plain values each frame:

| Screen | What the app passes |
| --- | --- |
| HUDs and status bar face | `HudValues` and `FaceInput`, read from the player |
| Status bars that a WAD defines | `StatusBarScene`: the bar's elements from `redlink-resources` and `StatusBarValues`, read from the player, the map and the settings. Its widgets get their text as `StatusBarPart`s, and `OverlayText` and `GameMessages` leave that text out |
| Main menu, its messages and the help pages | The `MenuPage` to show, with the selected item |
| Options | `OptionsContents`: the title, the rows in view, the selection, the scroll position and a description |
| The original Options page, which no menu leads to | `ClassicOptionsContents` |

The loading screen, the intermission and finale pages and the message lines are composed with these pieces in the app
for now. They are meant to move here; see [Scope and
migration](#scope-and-migration).

The app owns the window and event loop, converts platform input to UI actions, maps UI actions to session or engine
operations, and adapts engine state into UI snapshots. UI code does not consume `winit` events or mutate gameplay state.

The engine owns gameplay rules and semantic events. It may report that a key was collected or a door is locked, but it
does not own screen coordinates, fonts, sprites, or menu behavior.

`redlink-render` owns screen-image upload and GPU drawing. It receives sprite data and does not choose menu contents or
HUD policy.

`redlink-resources` owns WAD mounting, lookup precedence, and decoding. The UI crate may request and arrange resources,
but it does not own mount or override policy. Redlink aims to build its menus entirely from mounted Doom WAD lumps
where feasible, including their pictures and glyphs. Independently authored Redlink assets may fill gaps where the
available lumps cannot reasonably provide a menu element. Follow the [source and asset provenance
rules](../engineering-standards.md#source-and-asset-provenance). Source-port labels and messages may remain text data
rendered through the mounted IWAD font.

## Dependency direction

```text
redlink application ───► redlink-ui ───► redlink-render ───► redlink-resources
         │                   └────────────────────────────► redlink-resources
         ├───────────────────────────────────────────────► redlink-engine
         └───────────────────────────────────────────────► redlink-input
```

`redlink-ui` must not depend on `redlink-engine` or `redlink-input`. Define small presentation snapshots and UI action
types at the UI boundary instead. The app translates between those values and the engine/input APIs. This keeps UI
presentation reusable and allows both sides to be checked without a window.

## Scope and migration

`redlink-ui` holds `ScreenFont`, which lays out and wraps text, uploaded screen-picture handles, which place themselves
by their draw offsets or as a full-screen page, `ScreenUi`, its builder and the layout helpers. The HUDs and the menu
pages draw from the values above. The developer menu's presentation, keyboard-neutral selection, and hit testing also
live there; the app translates platform keys and UI actions at the boundary. The app retains resource resolution and
session glue behind thin adapters. Moving the loading screen, the intermission and finale pages and the message lines
remains planned for focused follow-up changes. Window lifecycle and session transitions remain in the app.

Screens lay their items out with `ScreenAnchor`, a position from the left edge, the centre or the right edge, and
`ScreenColumn`, which stacks rows down a screen a gap apart above a space held at the bottom. A screen measures its
items from their lumps and asks the column whether they fit, so no item covers another, and an item that does not fit is
left out rather than pushing the others off the screen. The loading screen is the first to use them.

Keep the current IWAD-driven layout behavior during extraction: use actual picture dimensions and draw offsets, retain
optional-asset fallbacks, and preserve the existing logical screen coordinates. A move must not silently replace missing
WAD artwork with bundled artwork or change menu behavior.
