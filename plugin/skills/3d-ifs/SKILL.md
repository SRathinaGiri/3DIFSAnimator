---
name: 3d-ifs
description: Turn a plain-English idea into a finished 3D fractal scene with IFS Animator - an animation (MP4, GIF), picture, 3D-printable model (STL, OBJ) or an editable project. Use this skill whenever the user wants to make, animate, render or change a 3D fractal, iterated function system, spiral, shell, crystal, fractal tree, Menger sponge, Sierpinski, Julia set, Mandelbulb, strange attractor (Lorenz), sphere packing, random or blooming flower, kaleidoscope, solar system or planetarium, rangoli, kolam, snowflake, fireworks, tree through the seasons, galaxy, clockwork gears, city, castle, butterflies, coral reef, jellyfish, crystal cave, spirograph, 3D text, letters, numbers, names or greetings such as Happy New Year, tunnel fly-through, or a dreamy, psychedelic or ornamental 3D world such as a mushroom forest, tower, skull with a halo, or tiny planet, even if they never say "IFS" or name a file format. Also use it to edit IFS Animator .ifs or .json projects. Not for CAD parts with exact dimensions, data charts or 2D illustrations.
---

# 3D fractal scenes from plain English

You write a short *recipe* (JSON). `ifs-render` checks it, draws it and saves it.
You look at the picture, improve the recipe, and hand over the result. The person
only describes what they want to see; never ask them for numbers or JSON.

## The tool

`bin/ifs-render.exe` in this skill's folder (Windows, needs a graphics card;
if pictures come out wrong, try `--graphics vulkan`, `dx12` or `opengl`).
Quote the path. If it is missing or will not run on this system, look for
`ifs-render` on the PATH or in the user's IFS Animator folder. Failing that, say
that it has to be built from the IFS Animator source with
`cargo build --release`, and stop: recipes cannot be drawn without it.

```
ifs-render --recipe scene.json --sheet -o sheet.png          six frames in one picture
ifs-render --recipe scene.json -o scene-project.ifs          project for the IFS Animator app
ifs-render --recipe scene.json --size 1280x720 -o scene.mp4  video (needs ffmpeg)
ifs-render --recipe scene.json --size 640x360 -o scene.gif   GIF, no ffmpeg needed
ifs-render --recipe scene.json --frame 48 -o scene.png       one frame
ifs-render --recipe scene.json -o scene.stl                  geometry of one frame
ifs-render --flower new --sheet -o f.png -o f.ifs            a new random flower
ifs-render --kaleidoscope new --sheet -o k.png -o k.ifs      pieces falling between mirrors
ifs-render --planets new --sheet -o p.png -o p.ifs           suns, planets, moons, trails
ifs-render --castle new --sheet -o c.png -o c.ifs            and twelve other worlds, see below
ifs-render --song song.mp3                                   length, tempo and loud parts of a song
ifs-render --names                                           every name you can use
ifs-render --fonts                                           fonts of this computer, for text
```

**Flowers.** `--flower new` grows a random flower with real petals that opens from its
bud, and prints its code. `--colours one`, `two` or `many` and `--loop` (closes again)
steer it; `--flower CODE` with the same options grows it again. Draw several sheets,
pick what suits the request, and change its JSON like any recipe: every layer is an
object with its own `fold_count`, `petal` and `raise`. A still or a 3D model needs a late
`--frame`, because the flower starts as a bud.

**Kaleidoscopes and planets** work the same way, with codes and `--colours`.
`--kaleidoscope` takes `--mirrors round` or `ball` and `--pieces "hearts,rings"`, and `--words "Giri, 2027"` lets words fall with them
(`--pieces none`: only the words); `--planets` takes `--trails none`,
`tails`, `spirograph` or `strings`. Tails repeat without a jump. In the JSON, all objects
of one world share `chance.seed`, `structure_depth` and `morph`: change those together.

**Thirteen more worlds**, also with codes and `--colours`: `--rangoli`, `--3d-kolam` (thick lines
woven alike from all sides), `--snow-crystal`, `--tree` (all
seasons), `--city`, `--castle` and `--crystal-cave` grow once in about 20 seconds, so a still needs
a late `--frame`; `--fireworks`, `--galaxy`, `--clockwork`, `--butterflies`, `--coral-reef` and
`--jellyfish` repeat without a jump.

For a phone use `--size 1080x1920`, for a square `--size 1080x1080`, and give the same
`--size` with `--sheet`, because the framing follows it.

## Steps

1. **Picture it.** Decide the main form, what grows on it, the mood (colours,
   backdrop) and one clear movement. Fill gaps with your own taste and say what you
   chose. Ask only if the request could mean two very different things.
2. **Start from the nearest example** in `examples/` (table below). Reading one or
   two shows the format faster than any description.
3. **Write the recipe** in the user's working folder. Keys are in
   [references/recipe.md](references/recipe.md): read it before your first recipe.
   For how to get a given look, read [references/design.md](references/design.md).
4. **Draw the sheet and look at it.** Open the PNG and judge it as the user would:
   Is it what they asked for? Does it fill the picture? Can you tell the parts
   apart? Does it move? The printed lines tell what the eye can miss: almost empty,
   reaching the edge, copies cut.
5. **Improve and repeat**, usually two or three rounds. Change the biggest problem
   first. A recipe that passes the check can still be a grey blob, which is why
   looking matters more than the check.
6. **Deliver.** Save the project JSON always, plus what they asked for. With no
   format named, make an MP4, or a GIF when ffmpeg is missing. Video can take a
   minute or more, so render it only once the sheet looks right. Say in a sentence
   or two what you made, where the files are, and offer one or two concrete
   variations.

Mistakes in a recipe are listed all at once with the valid choices, so fix them
together. Warnings point at settings that do nothing or were out of range.

## The idea behind every scene

Form = one shape × a **structure** (fractal branches) × a **transform** repeated
copy after copy × a **fold** (symmetry), then bent by a **warp**. **Objects** are
more forms: they grow on every copy of an earlier form, or stand alone. A child turns,
shrinks and travels with its parent; `takes_turn`, `takes_size` and `takes_moves` set to
`false` stop that one by one, for upright flowers on a wild spiral or seeds left behind,
and `lets_go` makes it happen slowly during one move. Any form can draw a glowing `tail`
as it moves: comet tails, whole paths, string art or echoes. With `glow`, a dark
background and a turning parent this turns a plain scene into light painting.
`text` makes words of solid letters, each a copy of its own, and `says` in a move changes them.
`becomes` in a move melts copies into another shape. `scatter` bursts them
into dust that a later move gathers, also as another form. A `path` with `travel` in the
moves makes a form fly along a curve, grow along it like a vine, or crawl like a snake.
`"shadows": true` with `"ground": "Stage"` and one strong light makes solid forms look real.
A tail with `"light": 1.5` lights up solid forms and the Stage around it, best in a dark scene;
with hundreds of tails use 0.1.
Any object can have the `surface` of a mirror or of glass, which reflect and bend all around them.
A free object with a `magnet` pulls, pushes, swirls or turns the copies of others as it passes.
With a song from the user, `music` and `dance` make forms follow its bass, voices and beats.
A `wave` lets the copies move one after another, like a whip or a peacock opening its tail.
X and Y lie flat and Z points up. The camera frames itself unless you give a `distance`.

```json
{
  "shape": { "type": "Sphere", "size": 2 },
  "pattern": "Nautilus",
  "transform": { "copies": 40 },
  "palette": "Sunset",
  "background": ["#0a0a14", "#2a1c3c"],
  "objects": [
    { "sides": "Everywhere", "side_count": 12, "size": 0.25, "stand": true,
      "shape": { "type": "Cone", "size": [0.6, 0.6, 1.6] }, "palette": "Ice" }
  ],
  "loop": true,
  "moves": [{ "seconds": 8, "camera": { "orbit": 360 } }]
}
```

## Examples

| File in `examples/` | Shows |
| --- | --- |
| skull-king | One hero shape, a halo standing behind it, gentle sway |
| tower-of-babel | Stacked, tapering copies with things around every floor |
| mushroom-forest | A field of things on the ground, small ones standing on big ones |
| tiny-planet | Things standing on all sides of a globe, a ring of moons |
| whirlpool-city | A field bent by an animated warp |
| crystal-tunnel, neon-halls | Flying through: camera inside, `travel`, fog, wide lens |
| brass-clockwork | Three levels of objects, each turning its own way |
| endless-staircase | Spiral stairs, two-fold symmetry, columns |
| twisted-sponge | A fractal wrung by a warp, there and back |
| ice-castle | Buildings on a ground plate, floating island, drifting snow, plain colours |
| julia-flower | Folded, blooming petals from an equation |
| julia-tower | Julia sets stacked in layers, animated constant |
| bubble-world, hopf-fibration, lorenz-butterfly | Famous equations as structures |
| new-year-2027 | Text: echoes in depth, a year that changes, a ring of words, fireworks |
| words-of-words | A word written with small copies of itself, dust that gathers, new words |
| mandelbulb-garden | An equation solid that grows on itself |

The app's built-in scenes (`--list`) also work as a base: `"scene": "Fractal Tree"`
and then only what changes. To edit someone's saved project, pass it as the recipe;
every project is a valid one.
