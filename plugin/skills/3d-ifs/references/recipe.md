# Recipe reference

Every key is optional. Names ignore case and spaces. Colours are `"#rrggbb"`.
`ifs-render --names` prints all names. Any key of a full project file also works;
save a recipe as `.ifs` to see them all.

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
| `type` | Cube, Sphere, Gem, Skull, Mushroom, Mandelbulb, Petal, Text and 31 more |
| `size` | A number or `[x, y, z]`. A hero shape is 2 to 5 |
| `faces` | Smoothness, about 80 for many small copies up to 1500 for one big one. Mandelbulb, Julia Solid and Gyroid like 4000 to 14000 |
| `smooth` | `false` gives flat, cut facets |
| `structure`, `structure_depth` | Fractal branches (see below), depth 1 to 12 |
| `structure_keep` | Keep the trunk and branches, not only the tips |
| `maps` | Your own branches with `"structure": "Custom Maps"`: `[{ "scale": 0.6, "rotation": [0,0,25], "offset": [0.8,0,0] }, ...]` |
| `fold_mode`, `fold_count` | Symmetry: PolyFold repeats round Z `fold_count` times, Octahedral 24-fold, and so on |
| `rule` | How the step changes: Repeat, Alternate, Accelerate, Wave, Reflect |
| `warp`, `warp_radius`, `warp_each` | Bend space. Strength is `transform.warp`. `warp_each` bends at every step |
| `petal` | Outline and colouring of the Petal shape, see below |
| `julia_c` | `[real, imaginary, third]` for Julia Set and Julia Solid |
| `text` | Words as solid letters, see below |

**Text.** `"shape": { "text": "2027", "size": 6 }` is a line of solid letters; `size` is how
long it is. `\n` starts another line. Every script works for which the computer has a font.
With settings, `"text": { "says": "Happy\nNew Year", ... }`:

| Key | Meaning |
| --- | --- |
| `font` | Name of a font, `ifs-render --fonts` lists them. Without it a plain bold one, which is safest for projects that travel to other computers |
| `bold`, `italic` | `true` or `false`; bold unless told |
| `cut` | `Letters` (each letter is a copy in its place, so waves, scatter, magnets, dance, colours and things that grow run through the word), `Whole` (one solid block), `Turns` (every copy shows the next letter, for rings, spirals and paths) |
| `thick`, `round` | Depth from 0.01 to 5, usually 0.3, and rounding of edges, 0 to 1 |
| `gap`, `lines`, `align` | More room between letters, distance of lines, and Centre, Left or Right |

Text runs along X and is read from -Y. If the main form is text the camera starts in front
of it (`azimuth` -72; -90 is straight on). Text that grows Around something
needs `"turn": [0, 0, 90]` to be read from outside; on Top give it `"stand": true` instead. Keep camera orbits within 40 degrees or so of
the front, or swing there and back, as from behind it reads backwards.

- *Echoes in depth:* `"transform": { "copies": 9, "scale": 0.84, "move": [0, 1.5, 0.6] }`.
- *A ring of words:* `"text": { "says": "HAPPY NEW YEAR  ", "cut": "Turns" }, "size": 1, "path":
  { "curve": "Circle", "size": 5, "by": "Grow" }` with `"copies": 32, "travel": 0.97` and
  `turn` in the moves. Copies are a multiple of the letters, blanks included.
- *Written with small things:* `"structure": "Writing"` with any `type`, for example
  `{ "type": "Star", "structure": "Writing", "text": "2027", "structure_depth": 6, "size": 6 }`.
  `structure_depth` 1 to 12 is how many pieces, 6 gives about 500. With `"type": "Text"` and
  `"cut": "Whole"` the word is written with small copies of itself; use depth 3 to 5 and `"round": 0` there.
- *Other words:* `"says": "2027"` in the transform of a move changes the text during it.
  Letters melt one into the other, equal ones stay, and the pieces of a Writing fly to their
  new places. It works with `becomes` too: `"becomes": "Star"` turns every letter into a star,
  and `"becomes": "Text", "says": "2027"` brings letters back.

**Flowers, kaleidoscopes, castles and other random worlds as one object.** `"shape": { "guest": "Flower", "size": 5 }`
puts a whole random flower, animation included, in place of the shape, on the main form or
any object. So do `Kaleidoscope`, `Planets`, `Rangoli`, `3D kolam`, `Snow crystal`,
`Fireworks`, `Tree`, `Galaxy`, `Clockwork`, `City`, `Castle`, `Butterflies`, `Coral reef`,
`Jellyfish` and `Crystal cave`. Copies, `fold_mode`, paths, `turn`,
`enters` and `leaves` move all of it; it counts as one object. With settings,
`"guest": { "world": "Flower", ... }`:

| Key | Meaning |
| --- | --- |
| `code` | `"new"` (the usual) or the code of an earlier one, which the saved project shows |
| `colours` | Any, One, Two or Many |
| `closes` | Flower: close again at the end |
| `mirrors` | Kaleidoscope: Any, Round or Ball |
| `pieces` | Kaleidoscope: only these inside, such as `["Hearts", "Rings"]`. Up to seven are all used; `--names` lists the 18, `[]` takes none if there are words or things |
| `words` | Kaleidoscope: words that fall too, such as `"Giri, 2027"` |
| `things` | Kaleidoscope: shapes that fall too, such as `["Gear", { "shape": { "type": "Skull" }, "colors": ["#ffffff", "#ffcc00", "#ff0000"] }]` |
| `trails` | Planets: None, Tails, Spirograph or Strings |
| `start`, `speed` | Second at which its own animation begins, and how fast it runs |
| `again` | Start anew when it is over. Usual for worlds that go on for ever. A flower opens once in about 9 seconds; Rangoli, 3D kolam, Snow crystal, Tree, City, Castle and Crystal cave grow once in about 20, so give the scene that long or raise `speed` |

It looks up along Z. Growing on something, give it `"turn": [0, 90, 0]` to look outwards, or
`"stand": true`. A garden: a few objects with `"parent": null`, different `position`, and
`start` 0, 0.7, 1.5 and so on. Scene light and material apply; `becomes` and Echoes do not.

**Petals.** `"type": "Petal"` is a thin curved leaf along X with its foot at one end;
`size` is `[length, width, length]`. `"petal": { ... }` takes `tip` (-1 heart, 0 round,
1 pointed), `widest` (0.15 to 0.9), `foot` (0 to 1), `cup` (-1.5 to 1.5), `curl`
(degrees, positive inwards), `ruffle` (0 to 1), `waves`, `thickness` (0.01 to 0.06 of
the length), `markings` (Plain, Throat, Tips, Edges, Stripe, Veins), `marking_color` and
`marking_size` (0 to 1). To put the foot at the centre of a flower use
`"structure": "Custom Maps", "structure_depth": 1, "maps": [{ "scale": 1, "offset": [1, 0, 0] }]`
with a PolyFold, then `raise` it.

**Falling Pieces and Orbits.** Structures that move by themselves; `morph` is their clock,
best with `"easing": "Linear"`. Give every object of one world `"parent": null`, the same
largest `size`, `structure_depth`, `morph` moves and `chance.seed`. `"chance": { ... }` takes:

| Key | Meaning |
| --- | --- |
| `seed` | Any whole number up to 4294967295: another number, another world |
| `size` | Size of pieces or planets, or width of trails (0.05 to 10) |
| `shares`, `share` | Falling: this object is number `share` (from 0) of `shares` kinds of pieces |
| `part` | Orbits: Planets, Moons, Rings, Suns, Planet trails, Moon trails, Strings or Star field |
| `trail`, `fades` | Length of trails in degrees; `true` thins them out behind, `false` draws them from the start |

Falling needs mirrors: `fold_mode` Symmetry with a `fold_count`, Octant Mirror, Cube
Mirrors (48 copies) or Star Mirrors (120). There are 8 pieces to each `structure_depth`.
360° of morph is one turn, natural in 4 seconds. For Orbits `structure_depth` is the
number of planets and 360° is a perfect loop. Use Cube for trails and strings, Ring with
a small height for Rings, and `gradient_source` Branch to give each planet its colour.
`shine` (0 to 4, on any shape) is light of its own, for suns.

**Melting.** `"becomes": "Star"` in the transform of a move, or in its `objects` entry,
melts every copy into that shape during the move; later moves go on from there. Any two
shapes work, those with holes too, and size and the other shape settings stay the same.
Spheres, stars, gems and hearts melt most cleanly. With a wave the change runs through the
copies. To loop, let the last move become the first shape again.

**Scatter and gather.** `"scatter": 1` in the transform of a move turns every copy into
dust, and `"scatter": -1` in a later move brings it together; moves in between let it drift.
Smaller numbers do it in part, and `"scatter": 1` in the starting transform begins with dust.
How it flies stands beside it: `"scatter": 1, "flies": "Swirl"` (Burst, Swirl, Wind, Fall), or
`"flies": { "way": "Wind", "reach": 0.6, "grain": 0.9 }` with `reach` compared with the
size of the form and `grain` the size of the pieces. It holds until a later move chooses
another, so one object can burst in one move and blow away in another. Changed while it is
dust, the pieces glide from one way into the other. Change `rotate`, `move`, `scale` or
`becomes` while it is dust and it gathers as a different form. Objects that grow on it go
along. Leave the camera some room (`"fit": 1.3`), and use some `glow` on a dark background.

**Follow a path.** `"path"` on a shape is a curve to travel on, and `"travel"` in the
transform of a move is how far: 1 is the whole way, -1 all the way back, and more than 1 goes
round a closed path again. Travel of several moves adds up; in the starting transform it is
where to begin. Ready-made: `"path": "Heart"` or `{ "curve": "Heart", "size": 5 }` (Circle,
Figure Eight, Spiral, Wave, Loop, Heart, Knot, Rose; `size` is about how far it reaches). Your
own: `"path": { "points": [[0,0,0], [3,1,2], [6,0,0]], "closed": false }`, a smooth line
through all points. Further settings:

| Key | Meaning |
|---|---|
| `by` | `Fly`: the whole object moves along. `Grow`: copies appear one by one along it, like leaves on a vine; use 40 to 150 copies. `Parade`: copies follow each other like a snake |
| `face` | `Forward`: X points ahead and Z stays up. `Thread`: Z points ahead, like beads on a string, right for gears, rings and cones. `Still`: never turns |
| `gap` | Parade only: part of the way between two copies, 0.03 by default |

With Grow and Parade the path sets where copies are, so `move` and `raise` of the step do
nothing useful there, while `scale` and `rotate` still work from copy to copy. An object that
grows on another starts its path at its own spot, so a small Circle makes moons. Add a `tail`
to a flying object and it draws its curve. The camera does not follow: leave room for the
whole path.

**Dance.** With a song at the top level (see `music`), `"dance"` on any shape says what
follows it. Each entry is a number (how much), the name of a part (Volume, Bass, Middle,
Treble, Beat), or `{ "to": "Bass", "amount": 0.5, "fade": 0.25 }`, where `fade` is the
seconds in which it dies away: 0.15 is snappy, 1 is dreamy.

| Key | What it does | At 1 | Follows, unless told |
|---|---|---|---|
| `size` | the whole object swells | twice as large | Bass |
| `pulse` | every copy swells in its place | twice as large | Beat |
| `grow` | copies come out as it gets louder, like equaliser bars | none left in silence | Volume |
| `open` | copies move apart | twice as far | Bass |
| `curl` | every copy turns further from the last | 20 degrees each | Middle |
| `spin` | keeps turning, faster when louder | one turn a second | Volume |
| `jump` | up, or away from what it grows on | its own height | Beat |
| `hue` | colours change | half the colour wheel | Treble |
| `scatter` | bursts into dust | all dust | Beat |

`"ripple": 1` lets the music take a second from the first copy to the last. Two or three
entries are plenty. `curl` adds up over the copies: with 40 of them keep it below 0.3. Dance
comes on top of the moves, so a slow camera turn beside it works well. Give objects different
parts, such as towers of flat cubes with `"grow": { "to": "Bass", "amount": 0.9 }`, `Middle`
and `Treble`, for a real equaliser.

**Effects that change.** A shape says what an object does from the start. The transform of a
move (the main form's, or an object's in `objects`) may hold `tail`, `wave`, `magnet`,
`surface` and `path` too, written just as in a shape. It holds from that move on until a later
one changes it, and `"None"` ends it. Settings left out stay as they were.

```json
"moves": [
  { "transform": { "turn": [0, 0, 90] } },
  { "transform": { "turn": [0, 0, 90], "tail": "Echoes", "surface": "Mirror" },
    "objects": [ { "path": { "curve": "Circle", "size": 4 }, "travel": 1, "magnet": "Pull" } ] },
  { "transform": { "tail": { "seconds": 2 }, "surface": "Glass" },
    "objects": [ { "path": "None", "magnet": "Push" } ] }
]
```

A tail begins with its move. Another force, surface or tail takes over during the move. A
`path` of a move begins where the object is then, wherever its points lie, and its `travel`
counts from there; `"None"` leaves it where it has come to.

**Patterns, fractals, symmetry and warps that change.** The same transform of a move may hold
`pattern`, `fractal`, `symmetry` and `bend`. Each holds until a later move changes it, and
what is left out stays as it was.

```json
"moves": [
  { "transform": { "pattern": "Ring" } },
  { "transform": { "pattern": { "copies": 20, "rotate": [0, 0, 18] }, "symmetry": { "fold_mode": "PolyFold", "fold_count": 5 } } },
  { "transform": { "fractal": { "structure": "Menger Sponge", "structure_depth": 2 }, "pattern": "Single", "symmetry": "None" } },
  { "transform": { "fractal": "None", "bend": { "warp": "Twist", "strength": 1.5 }, "change": "At once" } }
]
```

- `pattern`: a name, or the numbers of a transform (`copies`, `scale`, `rotate`, `move`) and
  `rule`, or both with `"name"`. These are the numbers themselves, not a change. `copies`,
  `rotate` and `move` beside it in the same move come on top.
- `fractal`: a structure's name, or `structure`, `structure_depth`, `structure_keep`, `maps`,
  `julia_c`, `chance`, as in a shape.
- `symmetry`: a `fold_mode`, or `fold_mode` and `fold_count`.
- `bend`: a warp's name, or `warp`, `strength`, `warp_each`, `warp_radius`.
- `change`: `"Grow over"` lets the old copies shrink while the new ones grow (the default),
  `"At once"` changes when the move begins. While two forms are there, both count towards the
  limit of copies.

**Mirror and glass.** `"surface": "Mirror"` or `"Glass"` on a shape is for that object
alone, or with settings `{ "look": "Glass", "clear": 0.9, "tint": 0.4, "bend": 1.45,
"rainbow": 0 }`. Real rays are followed, so mirrors show each other and what is behind the
camera.

| Key | Mirror | Glass |
|---|---|---|
| `clear` | how much light comes back, 0 to 1 | how clear, lower is milky |
| `tint` | how strongly its colour dyes the reflection: 0 chrome, 0.8 gold or copper | how strongly it dyes what is behind |
| `bend` | | 1 nothing, 1.33 water, 1.5 glass, 2.4 diamond |
| `rainbow` | | 0 to 1, colours split like in a cut gem; three times slower |

They are only as interesting as what is around them: put a few of them among many coloured
copies. Flat facets (Dodecahedron, Icosahedron) make gems, Spheres crystal balls. The finish
must be solid, such as Porcelain. `"surroundings"` 0 to 3 in the material, usually 0.6, is
the light of a studio that only they can see. Dust and lines are not seen in them. Fractals of
thousands of glass bodies are slow and look like noise; mirrors suit fractals better.

**Shadows and ground.** These two stand at the top level of a recipe:

```json
"shadows": true,
"ground": "Stage",
"material": { "preset": "Porcelain", "ambient": 0.35, "diffuse": 3.6,
  "lights": [ { "color": "#fff0d6", "position": [6, -5, 9] },
              { "enabled": false }, { "enabled": false }, { "enabled": false } ] }
```

`shadows` may be `{ "strength": 1, "softness": 0.3, "corners": 0.6 }`, each 0 to 1:
softness 0 gives sharp edges, and `corners` darkens narrow places whichever way the lights
shine. `ground` is `"Stage"` (a lit round floor) or `"Shadows"` (only the shadow is seen, for
pale backgrounds or see-through exports), or `{ "seen": "Stage", "color": "#968f86" }`. It is
put under the lowest point of the animation by itself; `height` and `size` overrule that.

With the usual four lights shadows are faint, so give one strong light as above. They need a
solid finish that does not add light. See-through forms cast pale shadows and show none;
glass casts coloured ones. On a dark background use a Stage, as a shadow cannot be seen on
black. Dust casts only the fading shadow of its copy.

**Magnet.** `"magnet": "Pull"` on a shape gives the object a force on the copies of all
others near it, or with settings `{ "does": "Push", "strength": 0.8, "reach": 4 }`.
`reach` counts from its surface, in scene units.

| `does` | The copies of the others |
|---|---|
| Pull | gather on its surface |
| Push | give way and leave a room around it |
| Swirl | are swept around its Z axis; below 0 the other way |
| Face | turn their longest side towards it (Z if all sides are equal); below 0 away |
| Swell | grow up to three times; below 0 they shrink away |

It leaves alone what it grows on, what grows on it, and other magnets, so give it
`"parent": null` and a `position`. It is most striking when it passes by: give it a `path`
and the moves `"travel"`. The others need many copies, such as a Field, a spiral or a
fractal. `"visible": false` makes it an unseen hand. `"rest": 1` in its transform switches
it off, a later move with `"rest": -1` wakes it; or give a move another `magnet`, see below. An object with one copy on every copy of
its parent, like a cap on a stem, stays with its parent.

**Waves.** `"wave": "First to last"` on any shape lets its copies make each move one after
another instead of together, so a turn travels along a spiral like through a whip. The
orders are First to last, Last to first, From the middle and Scattered. With settings:
`"wave": { "order": "First to last", "spread": 0.6 }`; `spread` (0 to 0.95) is the part of
each move that passes before the last copy starts, and all arrive at its end. For an
endless flow in a `loop` use `"flows": true` with `seconds`, the time the last copy is
behind. It delays what the moves change about that form itself (`turn`, `rotate`, `scale`,
`move`, `copies`, arriving, `lets_go`), so move that form, not only the camera or its
parent. On an object it runs on through the copies of its parent. Lovely with tails.

**Tails.** Any shape, the main form's or an object's, can leave a glowing trail wherever
its copies move: `"tail": "Tail"`, or with settings
`"tail": { "style": "Tail", "seconds": 1.5, "width": 1, "shine": 0.8, "light": 0, "rainbow": false }`.

| `style` | What it leaves behind |
| --- | --- |
| Tail | A line behind every copy, thinning out after `seconds`, like a comet |
| Path | The whole way of every copy, drawn from the start and kept |
| Strings | Threads between neighbouring copies, or from a single copy to its parent, drawn again and again for `seconds` |
| Echoes | Smaller, fainter pictures of the copy itself |

`rainbow` runs the palette along the tail. Tails need `material.glow` of 0.4 to 0.8 and a
dark background to shine, and a move that moves copies: the camera alone draws none. Use
`"easing": "Linear"` for even curves and small shapes so that the lines show. In a `loop`
that ends where it began, tails are there from the first frame.

`light` (0 to 10, usually 1 to 2) makes a tail a real lamp: it lights the forms, the Stage
and what mirrors show, in its own colour, and with `"shadows": true` forms stand in its way.
Only solid finishes (Porcelain and the like) and `"ground": "Stage"` catch it. Make the
scene dark so that it shows: `"material": {"preset": "Porcelain", "ambient": 0.1,
"diffuse": 0.35, "glow": 0.45}`, `"palette": "Mono"` for what is lit, and a colourful
object that flies around it with `"path"`, `travel` and `"width": 2`. With hundreds of
tails take 0.05 to 0.2, or everything turns white. The light itself costs little; shadows on hundreds of round copies make a video slow.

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
| `turn` | Degrees `[x, y, z]` for the whole object, all copies together. In a move it spins the object, for example `"turn": [0, 0, 360]` |
| `twist`, `spread` | Turn and pull apart fractal branches. In a Julia Set, `twist` changes the constant from layer to layer |
| `warp` | Strength of the shape's warp, usually -2 to 2. Set to 1 when you name a warp and leave this out |
| `morph` | Degrees that carry a warp or equation along |
| `hue` | Shift all colours, degrees |
| `raise` | Degrees each copy is lifted from lying flat (0) to upright (90) about the centre. With a PolyFold, a move of `"raise": -60` opens a flower that starts at 80 |
| `raise_step` | Extra lift from one copy to the next, so inner petals stay more closed. No copy goes past upright |

The main form turns about the scene's centre with `turn`, but cannot be placed elsewhere.
If it has to be, set `hide_main` and use an object with `"parent": null` instead.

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
| `takes_turn` | `false`: does not turn with its parent, stays upright like the cabins of a Ferris wheel |
| `takes_size` | `false`: equally big on large and small parent copies |
| `takes_moves` | `false`: stays where the parent was when it grew in, while the parent moves on |
| `lets_go` | Number of the move during which it slowly lets go of its parent; before that it follows in everything. Lets go of turn, size and moves, unless one or two of the `takes_` keys are `false`: then of those only |
| `holds` | Number of a later move during which it takes hold of its parent again |
| `arrives` | Number of the move, from 1, during which it grows in. Without it, it is there from the start |
| `leaves` | Number of a later move during which it shrinks away |
| `position` | `[x, y, z]`, only with `"parent": null` |

**Coming and going move by move.** Beside `arrives` and `leaves`, which do it once, every
move can say it for each form, in its `transform` for the main form or in its `objects`
entries. `"enters"`: Just show, Grow, Fade, Turn, Fly, Gather, One by one. `"leaves"`: Just
hide, Shrink, Fade, Turn, Fly, Scatter, One by one. Several go together:
`"enters": ["Fly", "Fade"]`. In full:
`"enters": { "does": ["Gather", "Turn"], "dust": "Swirl", "turn": 360, "seconds": 1.5, "easing": "Bounce" }`
or `"leaves": { "fly": "Above", "far": 1 }`.

- `seconds` is how long it takes, at the beginning of the move for an entry and at its end
  for an exit; the whole move without it. `easing` is that of the move without it.
- `fly` is Left, Right, Above, Below, Front or Behind, as the camera sees it. With `far` 1
  it starts or ends just out of the picture.
- `turn` is in degrees, `dust` is written like `flies`.
- One by one needs copies, or the letters of a text.
- `"hidden": true` is the closed eye of the editor: the form is gone from the first picture of
  this move on, until a later entry. `"leaves": "Just hide"` in the move before does the same.

Without `leaves` a form stays for the next move. It can come back in any later move, in the
state it left in, and both may stand in one move. A form that is away takes what grows on it
along. An entry of what is there already, or an exit of what is not there, does nothing and
gives a warning. `arrives` and `leaves` may stand beside them: then the move says how, and
`Grow` and `Shrink` are only used where it says nothing.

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

## blur

`"blur": { "motion": 0.5, "lens": 0.3, "focus": 1, "samples": 48 }` at the top level gives
the softness of a real camera. `motion` (0 to 1) smears what moves; 0.5 is natural for
films. `lens` (0 to 1) softens what is nearer or farther than `focus`, where 1 is the point
the camera looks at and 0.7 is nearer; 0.2 to 0.4 is usual, and it needs depth in the scene
to show. `samples` is the number of pictures blended into each frame: 24 for trials, 48 to
128 for the final film, more for strong blur. The time grows with it.

## music

`"music": "song.mp3"` adds a song to videos; the file is looked for next to the recipe.
With settings: `{ "file": "song.mp3", "start": 30, "glow": 0.6, "zoom": 0.2 }`. `start` is
the second of the song at which the animation begins. `glow` lets the whole scene shine and
`zoom` moves the camera in; both are written like the entries of a `dance`. Run
`ifs-render --song song.mp3` first: it tells the length, the tempo and which parts are loud,
so that the moves can last as long as wanted and change where the song does. A move of
4 beats takes 240 / tempo seconds. Without a file from the user there is no music: do not
invent a file name.

## view

`fog` 0 to 1 (needed for depth in tunnels), `render_width`, `render_height` (the
automatic framing follows them, and follows `--size` if you give it),
`mode` for 3D glasses and headsets: Cross View, Parallel View, Half SBS,
Over / Under, Anaglyph, Interlaced.
