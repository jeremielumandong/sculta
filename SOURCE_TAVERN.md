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
- `sculpt` v4 (people): `("figure", x,y,z, height, ...)` expands into a proportioned human with a modeled
  face, five-finger hands, hair styles, beard, posed limbs (angles, or hand/foot targets solved by two-bone
  IK with grip) and layered garments (top, skirt, robe, cloak with hood, mantle, belt, boots, trim), and
  prints landmark points for attaching props (`crates/sculta-core/src/figure.rs`); `("head", ...)` builds
  the head alone. New per-shape options `"shell",t` (hollow; caps/cones become open tubes), `"open",deg`
  (front wedge cut), `"trim",w,(r,g,b)` (hem and open-edge band) and the `"folds"` drapery pattern.
