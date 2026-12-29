# Recipe reference

Every key is optional. Names ignore case and spaces. Colours are `"#rrggbb"`.
`ifs-render --names` prints all names. Any key of a full project file also works;
save a recipe as `.json` to see them all.

Contents: top level, shape, transform, objects, camera, moves, material, view.

## Top level

| Key | Meaning |
| --- | --- |
| `about` | A note to yourself, ignored |
| `scene` | Built-in scene to start from |
| `shape` | The main form: a name, or `{...}` below |
| `pattern` | Ready-made step from copy to copy; `transform` overrides parts of it |
| `transform` | The step from each copy to the next, and the number of copies |
| `material` | A finish by name, or `{ "preset": name, ... }` |
| `palette` | A name, or three colours: start, middle, end |
| `background` | One colour, or `[bottom, top]` |
| `objects` | Up to 11 more forms |
| `hide_main` | `true` leaves out the main form, so only objects show |
| `camera`, `moves`, `loop` | How it is filmed. `"loop": true` for a seamless repeat |
| `animation` | `{ "fps": 24 }` |

## shape

| Key | Meaning |
| --- | --- |
| `type` | Cube, Sphere, Gem, Skull, Mushroom, Mandelbulb and 31 more |
| `size` | A number or `[x, y, z]`. A hero shape is 2 to 5 |
| `faces` | Smoothness, about 80 for many small copies up to 1500 for one big one. Mandelbulb, Julia Solid and Gyroid like 4000 to 14000 |
| `smooth` | `false` gives flat, cut facets |
| `structure`, `structure_depth` | Fractal branches (see below), depth 1 to 12 |
| `structure_keep` | Keep the trunk and branches, not only the tips |
| `maps` | Your own branches with `"structure": "Custom Maps"`: `[{ "scale": 0.6, "rotation": [0,0,25], "offset": [0.8,0,0] }, ...]` |
| `fold_mode`, `fold_count` | Symmetry: PolyFold repeats round Z `fold_count` times, Octahedral 24-fold, and so on |
| `rule` | How the step changes: Repeat, Alternate, Accelerate, Wave, Reflect |
| `warp`, `warp_radius`, `warp_each` | Bend space. Strength is `transform.warp`. `warp_each` bends at every step |
| `julia_c` | `[real, imaginary, third]` for Julia Set and Julia Solid |

**Structures.** With branching ones (Menger Sponge, Sierpinski Tetrahedron, Fractal
Tree, ...) the copies touch when the shape is a cube or the matching solid. Each
level multiplies copies: Menger ×20, so depth 3; Sierpinski ×4, depth 5 or 6;
trees depth 6 to 8.

With equation structures `size` is the size of **the whole figure**, and each bead
keeps the shape's proportions:

| Structure | Depth | `morph` animates |
| --- | --- | --- |
| Julia Set | 7 to 9 | the constant going round zero |
| Apollonian Spheres (use Sphere) | 4 to 6 | nothing |
| Hopf Rings | 6 to 8 | the rings rolling, 360 loops |
| Lorenz, Aizawa, Thomas, Halvorsen Attractor | 8 to 10 | beads flowing along, 360 loops |
| Field | 3 gives 49 things, 5 gives 125, 7 gives 322 | nothing |

**Field** scatters upright copies of slightly different size over a disc: forests,
cities, crowds, gardens. `"size": [16, 16, 40]` is a disc 16 wide whose things are
2.5 times as tall as wide. To put it on the ground, make the ground the main form (a
flat Cylinder, `"size": [18, 18, 1]`) and the field an object with `"sides": "Top"`,
`"size": 1` and `"stand": true`.

## transform

Applied again for each copy: scale, then turn, then move.

| Key | Meaning |
| --- | --- |
| `copies` | How many, 1 to 400. Fractions grow the last copy |
| `scale` | Size of each copy compared with the last, number or `[x,y,z]`. 0.9 to 0.98 tapers |
| `rotate` | Degrees `[x, y, z]` per copy |
| `move` | Step `[x, y, z]` per copy |
| `twist`, `spread` | Turn and pull apart fractal branches. In a Julia Set, `twist` changes the constant from layer to layer |
| `warp` | Strength of the shape's warp, usually -2 to 2. Set to 1 when you name a warp and leave this out |
| `morph` | Degrees that carry a warp or equation along |
| `hue` | Shift all colours, degrees |

The main form itself stands still and cannot be turned or placed. If it has to be, set
`hide_main` and use an object with `"parent": null` instead, for example with
`"turn": [180, 0, 0]` for a cone on its tip.

A step of only `rotate` and `move` runs round a circle. Add `move` in z for a helix
and `scale` below 1 for a shell.

## objects

`shape`, `pattern`, `transform` and `palette` as above, plus:

| Key | Meaning |
| --- | --- |
| `parent` | 0 the main form (default), 1 the first object, ... or `null` to stand alone |
| `sides` | Everywhere, All six sides, Around, Top, Top and bottom, Corners, or In its place |
| `side_count` | How many, 2 to 32, for Everywhere and Around |
| `every` | Grow on every n-th copy of the parent |
| `size` | Compared with the parent copy (0.2 to 0.5 is usual). For `null`, 1 is the size as given |
| `distance` | From the parent's centre; 1 is its surface |
| `stand` | `true` puts the feet on the surface and the head outward: Mushroom, Turret, Column, Cone, trees |
| `turn` | Extra `[x, y, z]` turn. Without `stand`, the object's X axis points outward |
| `arrives` | Number of the move, from 1, during which it grows in. Without it, it is there from the start |
| `leaves` | Number of a later move during which it shrinks away |
| `position` | `[x, y, z]`, only with `"parent": null` |

Copies multiply: 40 parent copies × 12 sides × 20 own copies = 9600. Children of
children multiply again, and a scene draws at most 400,000 copies or 12 million
triangles. Keep `faces` near 80 once there are thousands.

## camera

`azimuth` (0 looks from +X, 90 from +Y), `elevation` (degrees above), `fov` (40 calm,
85 for tunnels), `fit` (1 fits everything, 0.7 moves closer). Giving `distance` or
`look_at: [x,y,z]` replaces that part of the automatic framing. A Skull faces +X.

## moves

Each move changes things from where the last one ended:

```json
{ "seconds": 4, "easing": "Smooth",
  "camera": { "orbit": 90, "tilt": 10, "zoom": -3, "travel": [10, 0, 0], "lens": 0 },
  "transform": { "rotate": [0, 0, 5], "warp": 1, "copies": 20 },
  "objects": [{ "rotate": [0, 0, 30] }, {}] }
```

- `rotate`, `move`, `twist`, `warp`, `morph`, `hue` and `copies` are added to the
  current value. `scale` and `spread` multiply it, so 1 means no change.
- `orbit` and `tilt` are degrees. A negative `zoom` moves closer, in scene units.
- `objects` has one entry per object, in order; `{}` for one that stays.
- Easings: Linear, Smooth, Ease In, Ease Out, Ease In Out, Overshoot, Elastic,
  Bounce, Hold.
- The step repeats for every copy, so `"rotate": [0,0,2]` on 50 copies swings the
  last one by 100 degrees. Small numbers go far. A single copy has no step: to spin
  one thing, orbit the camera or use 2 copies.
- To loop, set `"loop": true` and end where you began: one Linear orbit of 360, or a
  move and its exact opposite.

## material

Finishes: Porcelain (default) and Matte Solid suit most scenes; Gold, Dark Metal,
Copper Rods, Glass Tube, Crystal, Hologram, Neon Cyan, Ember, Ink Outline, Default
Wire. Extra keys: `glow` 0 to 2, `gloss`, `specular`, `rim`, `alpha` (percent),
`edges`, `gradient_cycles` (whole colour cycles during the animation),
`gradient_source`: Iteration (along copies), Branch, Fold copy, Height, Distance
from centre, Level (main form, then objects).

A finish is shared by the whole scene. `palette` on an object gives it its own
colours.

## view

`fog` 0 to 1 (needed for depth in tunnels), `render_width`, `render_height` (the
automatic framing follows them, and follows `--size` if you give it),
`mode` for 3D glasses and headsets: Cross View, Parallel View, Half SBS,
Over / Under, Anaglyph, Interlaced.
