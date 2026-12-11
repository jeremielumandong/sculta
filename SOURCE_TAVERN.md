# Source Tavern fork of Sculta

This is a modified version of [Sculta](https://github.com/wrong-nebula/sculta) (GPL-3.0-or-later),
maintained on the `source-tavern` branch for the Source Tavern tabletop game, where it runs as a
separate program. All changes are released under the same license.

## Changes from upstream

- `sculpt([...], k=, cell=, smooth=)`: smooth signed-distance sculpting (balls, tapered capsules,
  ellipsoids, rounded boxes, tori, chains) with per-shape blend radius, `-` cut and `~` paint-only
  shapes, and per-shape colors baked into vertex colors (`crates/sculta-core/src/sdf.rs`).
- `sculpt` v2: sparse narrow-band grid (fine cells only near the surface) meshed by marching
  tetrahedra (always watertight and manifold); `cone` (sharp tips) and `tri` (billowing membrane)
  shapes; per-shape surface patterns `"scales"`, `"bricks"`, `"noise"` that relieve the surface and
  darken their grooves; gradient paint `"c2"`; whole-model `cavity=`, `ridge=`, `mottle=` shading;
  `faces=` budget (coarsens the cell to fit) and `smooth=` (default 0).
- `sculpt` v3: directional patterns `"plates"` (overlapping roof-tile scales; on capsules and cones
  the rows run along the axis and wrap around it) and `"veins"` (branching ridges stretched along
  the direction, for wing membranes and leaves); per-shape `"dir",(x,y,z)` sets the pattern
  direction (defaults to the shape's axis).
