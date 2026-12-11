# Source Tavern fork of Sculta

This is a modified version of [Sculta](https://github.com/wrong-nebula/sculta) (GPL-3.0-or-later),
maintained on the `source-tavern` branch for the Source Tavern tabletop game, where it runs as a
separate program. All changes are released under the same license.

## Changes from upstream

- `sculpt([...], k=, cell=, smooth=)`: smooth signed-distance sculpting (balls, tapered capsules,
  ellipsoids, rounded boxes, tori, chains) with per-shape blend radius, `-` cut and `~` paint-only
  shapes, and per-shape colors baked into vertex colors (`crates/sculta-core/src/sdf.rs`).
