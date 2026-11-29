# Working TODO

This is Redlink's mutable development queue. Add, remove, reorder, split and
expand items whenever implementation evidence changes the useful next steps.
It is not a release plan, compatibility promise or permanent record.

Keep near-term items concrete. Keep distant items coarse until their
prerequisites and architecture are understood. Completed items should normally
be removed; significant completed work belongs in Git history and, when the
project owner chooses, the changelog.

## Now: dependable map rendering

- [ ] Add deterministic regression fixtures for wall and plane geometry.
  - [ ] Closed subsector seg chain.
  - [ ] Open subsector reconstructed from BSP and seg half-planes.
  - [ ] Texture offsets and upper/lower pegging.
  - [ ] Rejection of genuinely unbounded leaves without void slabs.
- [ ] Investigate and fix remaining missing floor or ceiling triangles using
  the headless geometry diagnostic before changing the reconstruction again.
- [ ] Decide the initial visibility/culling approach.
  - [ ] Record requirements from classic and large modern maps.
  - [ ] Compare use of loaded WAD nodes with engine-owned spatial structures.
  - [ ] Document the selected ownership and dependency boundaries.
- [ ] Implement view-dependent visibility/culling.
- [ ] Measure scene construction and rendering on representative small and
  large maps before changing batching or upload strategy.
- [ ] Support two-sided masked middle textures.
- [ ] Implement classic sector light levels.
- [ ] Implement the sky pass and `F_SKY1` ceiling behavior.
- [ ] Implement classic wall-texture and flat animation.
- [ ] Report selected graphics backend, adapter and driver information in a
  reproducible diagnostic.

## Next: playable vertical slice

- [ ] Define fixed-rate simulation ticks and render interpolation boundaries.
- [ ] Convert validated map data into mutable engine-owned runtime map state.
- [ ] Implement map collision queries.
- [ ] Implement player spawning and Doom-like movement constraints.
- [ ] Keep noclip as an explicit developer mode.
- [ ] Load map things into an engine-owned representation.
- [ ] Define runtime object identity and thinker/update scheduling when the
  first dynamic actors require them.
- [ ] Render sprites and the player weapon.
- [ ] Implement one coherent combat slice:
  - [ ] one weapon;
  - [ ] one monster;
  - [ ] attacks, damage and death;
  - [ ] one pickup; and
  - [ ] positional sound effects.
- [ ] Implement use interaction and the first required line/sector action.
- [ ] Implement map exit, death and restart transitions.
- [ ] Cover the complete slice with a generated or freely licensed fixture map
  and headless simulation tests.

## Later: classic Doom completeness

Expand these into smaller tasks only as their prerequisites become active.

- [ ] Classic actor states, monsters, weapons, pickups and projectiles.
- [ ] Linedef and sector specials, movers, triggers, teleports and secrets.
- [ ] Sound propagation, positional audio, music and volume controls.
- [ ] Menus, pause, intermission, finale and campaign progression.
- [ ] Configuration persistence and input binding.
- [ ] Versioned, validated save and load support.
- [ ] Activate reserved CLI options as their owning systems are implemented.
- [ ] Maintain a licensed compatibility corpus with layer-specific results.
- [ ] Complete documented Doom and Doom II campaign smoke checks using
  contributor-supplied IWADs.

## Later: distribution

- [ ] Choose supported native targets and graphics backends.
- [ ] Choose an SDL3 distribution policy for each supported target.
- [ ] Add CI and reproducible release builds for the supported matrix.
- [ ] Define platform paths for configuration, saves, logs and resources.
- [ ] Audit distributed dependencies, assets, licenses and notices.
- [ ] Test installation and startup failure behavior on clean systems.

## Parking lot

These are directions, not scheduled work. Move an item upward only when a
concrete need and its prerequisites justify design work.

- [ ] PK3 and directory resources.
- [ ] DeHackEd support.
- [ ] UDMF and extended map formats.
- [ ] Data-driven actors, weapons, states and game definitions.
- [ ] Additional game families in release-order preference.
- [ ] Slopes, 3D floors, portals and polyobjects.
- [ ] Dynamic lighting and expanded material/texture formats.
- [ ] Scripting, console and configuration-variable systems.
- [ ] Modding and developer inspection tools.
- [ ] Controller and accessibility expansion.
- [ ] Multiplayer after simulation ownership and determinism are established.
- [ ] Redlink-defined demo recording/playback; historical demo compatibility
  remains out of scope.

## Questions to resolve when relevant

- [ ] What representation should own sector plane topology independently of
  renderer batches?
- [ ] Should the initial visibility system consume WAD BSP data directly or
  build an engine-owned spatial index?
- [ ] What minimum deterministic behavior is required before actor simulation
  grows?
- [ ] Which freely licensed maps should form the first committed visual and
  gameplay corpus?

## Checklist for each active item

- [ ] State the observable result and current exclusions.
- [ ] Establish a baseline diagnostic, fixture or measurement.
- [ ] Confirm subsystem ownership and dependency direction.
- [ ] Add focused behavior, boundary and malformed-input tests where relevant.
- [ ] Compare performance-sensitive changes with the baseline.
- [ ] Update architecture and compatibility documentation when facts change.
- [ ] Run the narrowest relevant check while iterating.
- [ ] Run `cargo xtask check` before completing implementation work.
