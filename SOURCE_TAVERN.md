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
- `sculpt` v5: `("spiral", p0, p1, R, r, turns[, phase])` helix tubes (staff wraps, vines, rope, twisted
  horns); per-shape `"runes",1` embroiders a trim band (glyph rows, degrading to a stitch rhythm, a double
  border, then solid trim as the cell grows). Figure keys `"bracers"`, `"runes"` and `"head",0` (leave the
  head to a separate finer-cell `("head", ...)` part placed at the new `chin` landmark); boots get straps and
  buckles, the cloak drapes over the upper arms and the hood falls in folds, and the mantle gets a pointed
  back panel.
- `sculpt` v6 (fantasy asset sheet): `("beast", ...)` quadruped builder (deer/horse/dog with jointed legs,
  antlers with tines, ruff, mane, belly paint; `crates/sculta-core/src/beast.rs`); `("plant", ...)` builder
  (lavender, broadleaf, fern, hydrangea, grass; `plant.rs`); `leaf`, `gem` and recursive `branch` kinds with
  `"foliage"` canopy clumps; `leaves`, `stones` and `planks` patterns; `"motif"` hem ornaments; figure
  `"straps"`, `"motif"`, sized `"hood"`; nested shape lists flatten (comprehensions). Painted trim/motif
  edges are antialiased; the preview interpolates vertex colors per corner under warm/cool/rim studio
  lights. Per-part face budget 600k and narrow-band block cap 150k.
- `sculpt` v7 improves procedural miniatures and scenery.
  - `arch(x,y,z,width,depth,height[,frame,yaw_deg])` in a sculpt tuple creates a round-headed panel,
    opening (`-arch`), or open-bottom frame. Use `"shingles",size,depth` (alias `"tiles"`) with
    uphill `"dir"` for staggered rows on panels and complete courses around conical roofs.
  - With `"dir"`, balls and ellipsoids interpolate `c` to `c2` across their projected extent in world
    space. Gems grade from base to tip. Optional final winding and tube radii after the phase of a
    spiral allow tapered roots and wraps.
  - Branch tips grow layered foliage pads. Plant builders shape upright fans, alternating fronds,
    lavender whorls and raised flower heads. Deer have compact proportions, contrasting socks and
    muzzles, layered ruffs, and antlers that spread in both front and side views.
  - Figures gain `"beard_w"`, draped hood folds, boot soles and trim that repeats evenly around
    the hem. Sculpting caches blade frames and culls nonintersecting shapes per grid scanline.
  - List comprehensions accept explicit values, e.g. `[win(a) for a in [-0.95,0.9]]`, under the
    existing iteration limits. The language card and constrained decoding grammar reflect this.
- `sculpt` v8 adds detail at three scales.
  - Pass `"detail",1` to a figure, head, beast or plant for features such as scalloped cloaks,
    tapered beard locks, stitched straps, inner ears, antler burrs, leaf ribs and flower clusters.
    On a hollow cap or cone, `"scallop",count,depth` shapes the far rim and carries trim with it.
  - The relief patterns `"bark"`, `"fur"`, `"ribs"` (leaf blades) and `"florets"` take size and depth.
    Use `"dir"` for the direction of wood grain or fur.
  - `style="painted"|"ink"|"antique"` mixes warm edge highlights, dark recesses or worn color into
    the vertex paint according to local curvature and orientation. The default is `"classic"`.
    `strength=` sets the blend from 0 to 1. Independent `grain=(size,amount)` adds fine, repeatable
    color variation in model space. The GLB carries these finishes in `COLOR_0`.
  - Opaque preview materials respond to metallic and roughness with view-dependent highlights.
    Named and quad previews up to 1024 px average four samples per pixel before drawing labels.
    The mesher skips coloring discarded face-budget retries and keeps surface crossings slightly
    clear of grid corners to avoid sliver triangles.
