# From words to a scene

## Words to settings

| They say | Try |
| --- | --- |
| spiral, shell, galaxy | pattern Nautilus, Coil Up, Helix; `fold_mode` PolyFold 2 to 5 for arms |
| tower, spire, pagoda | copies moving in z with `scale` 0.85 to 0.95, objects Around |
| a city, castle, galaxy, fireworks, clockwork, rangoli, kolam, coral reef, jellyfish, butterflies, crystal cave, tree with seasons | `ifs-render --castle new` and so on (see SKILL.md), or `"guest"` in your own scene |
| forest, garden, crowd, field, plain city | structure Field, a flat Sphere or Cylinder with `"parent": null` as ground |
| planet, world, globe | Sphere, objects Everywhere with `stand`, moons Around at distance 2 |
| snow, stars, sparkles, bubbles, fireflies | a tiny Gem or Sphere, Everywhere 32 at `distance` 2 to 3, with 3 `copies`, `rotate` [20, 40, 60], `move` [1, 1, 1] in its own scale |
| floating island | Cone on its tip (`"parent": null`, `turn` [180, 0, 0]) with a flat Cylinder on top as ground |
| flower, rose, blossom, bouquet flower | `ifs-render --flower new` (see SKILL.md): real petals that open from a bud. Draw a few, take the closest, then edit its JSON |
| several flowers, a flower garden, flowers on a tree, two kaleidoscopes beside a name | `"guest"` in a shape: a whole flower, kaleidoscope or other random world as one object |
| kaleidoscope, falling glass, tumbling pieces | `ifs-render --kaleidoscope new`, or structure Falling Pieces with a mirror `fold_mode` |
| planets, solar system, orrery, spirograph, string art | `ifs-render --planets new --trails ...`, or structure Orbits |
| mandala, snowflake | `ifs-render --rangoli new` or `--snow-crystal new`, or PolyFold 5 to 12, or Snow Crystal style levels: Gem on All six sides, 3 or 4 deep |
| tree, coral, lightning | structure Fractal Tree or Spiral Branch, `structure_keep` true, animate `twist` |
| crystal, ice, jewel | Gem or Octahedron, `"smooth": false`, palette Ice, finish Crystal or Porcelain |
| tunnel, hyperspace, corridor | Ring or Cube Frame copies along X, camera inside, `travel`, fog 0.6 |
| machine, clock, steampunk | Gear, objects Around at distance 1.4, layers turning opposite ways |
| cathedral, temple, ruins | Column and Arch, Around or in a Field, palettes Parchment and Bone |
| skull, day of the dead, dark ornament | Skull with Sunburst behind it, palettes Bone, Carnival, Lapis |
| X of X, fractal of itself | the same shape and pattern as an object on the main form |
| melting, liquid, dreamy, warped | a warp with `warp` moving up and down: Flow, Swirl, Ripple |
| twisted, wrung | warp Twist |
| inside out, bubble mirror | warp Inversion; Apollonian Spheres |
| mathematical, equation | Mandelbulb, Julia, Hopf Rings, Lorenz, Gyroid, Supershape, Harmonic |
| chaos, butterfly | Lorenz Attractor |
| a name, a year, a greeting, a title, a logo in words | `"text"` on a shape: solid letters, echoes in depth, a ring of words. Give the words the front and centre of the picture |
| words made of stars, balls, flowers, tiny words | structure Writing with that `type` and a `text` |
| 2026 turns into 2027, one word becomes another | `"says"` in a move, with a wave |
| fireworks | tiny shining Spheres with `fold_mode` Octahedral, 3 `copies` with `move` [1.1, 0.35, 0.5], a Tail, `arrives` with Ease Out; see new-year-2027 |
| growing, blooming, being built | few `copies` at the start, a move adding many |
| first this, then that sprouts or appears | `"arrives": 2` on the object: it grows in during move 2 |
| breathing, pulsing | move `scale` 1.02 and then 0.98, both Smooth |

Julia constants with character: Spirals [-0.4, 0.6, 0], Dragon [-0.8, 0.156, 0],
Rabbit [-0.123, 0.745, 0], Dendrite [0, 1, 0], Siegel [-0.391, -0.587, 0], and off
the plane Quaternion [-0.45, 0.45, 0.35], Coral [-0.2, 0.55, 0.5].

## What makes it look good

- **One hero.** A clear main form with one or two supporting ideas beats six
  objects of equal weight.
- **Three sizes.** Big, middle, small, each about a third of the last.
- **Contrast with the backdrop.** Dark, slightly coloured gradient for bright forms;
  pale for dark ones. If parts vanish into the backdrop, change it first.
- **Two or three palettes at most.** Give an object a palette whose first colour
  differs from what it stands on. Warm on cool works nearly always.
- **One plain colour** is a palette with the same colour three times. Use it for
  single things: a gradient gives a lone object only one end of itself, which may be
  the wrong one, especially with Height.
- **Calm movement.** One orbit in 8 to 12 seconds, or a sway there and back. Let
  either the camera or the form do the talking.
- **Leave gaps.** If it reads as a lump, lower `size`, `side_count` or `copies`, or
  increase `move`.

## For 3D printing

Use a solid finish (Matte Solid), not a wire one, and make sure parts overlap instead of
only touching: `distance` just under 1 and `move` a little less than the size of a
copy. Give it a flat base. Copies are exported as they are, overlapping, which
slicers normally merge; say so, and that the size is set in the slicer. Export with
`-o model.stl` and keep it below about 2 million triangles.

## When the sheet looks wrong

| You see | Do |
| --- | --- |
| A solid blob | Fewer or smaller copies, a larger step, `Matte Solid`, a palette with more contrast |
| Tiny in the picture | Something far away stretches the frame: bring it in, or `fit` below 1 |
| Reaches the edge | Fine for tunnels and close-ups; otherwise `fit` 1.1 or a smaller negative `zoom` |
| Black or empty | Camera beyond the form: check `travel` against `copies` × `move` |
| Things float or sink | `stand`, or change `distance` by a few hundredths |
| Neighbours of a tower hover | `Around` sits at the parent's middle height. Put them on the ground instead: Field, Top, `stand` |
| Things lie on their side | `stand` is missing |
| Copies cut | Lower depth, `side_count` or `faces` |
| A warp tears it apart | Strength nearer 0, larger `warp_radius` (about the form's size) |
| It flies apart while moving | The step repeats for every copy: use a tenth of the number |
| All one colour | Another `gradient_source`: Height for towers, Branch for fields, Level for nested objects |
