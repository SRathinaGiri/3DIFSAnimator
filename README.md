# IFS Animator

Design and animate 3D iterated function systems: take a shape, repeat it with a
turn, a shift and a change of size, branch it into a fractal, mirror it, light it
and turn the result into a video, a GIF, a stereo picture or a printable model.

<p align="center">
  <a href="https://github.com/SRathinaGiri/3DIFSAnimator/releases/latest"><img src="docs/cards/download.png" width="32%" alt="Download for Windows"></a>
  <a href="#describe-it-in-plain-english"><img src="docs/cards/plain-english.png" width="32%" alt="Describe a scene in plain English"></a>
  <a href="#find-your-way-around"><img src="docs/cards/features.png" width="32%" alt="What it can do"></a>
  <a href="#recipes"><img src="docs/cards/recipes.png" width="32%" alt="Recipes: a scene in a few lines of text"></a>
  <a href="#build-it"><img src="docs/cards/build.png" width="32%" alt="Build it from source"></a>
  <a href="https://github.com/SRathinaGiri/3DIFSAnimator/issues"><img src="docs/cards/ideas.png" width="32%" alt="Share an idea or report a problem"></a>
</p>

![Twenty of the built-in scenes](docs/worlds.png)

![The editor](docs/editor.png)

## Get it

Download the Windows version from
[Releases](https://github.com/SRathinaGiri/3DIFSAnimator/releases/latest), unzip it
and start `ifs-animator.exe`. There is nothing to install. You need Windows 10 or 11
and a graphics card with DirectX 12 or Vulkan. The program is not code-signed, so
Windows may ask you to confirm the first start.

It is a Rust rewrite of the Python/Qt
[IFSAnimator](https://github.com/SRathinaGiri/IFSAnimator) and opens its projects.

## Build it

You need [Rust](https://rustup.rs) 1.95 or newer and a graphics card with Vulkan,
DirectX 12 or Metal.

```
cargo run --release
```

The finished program is `target/release/ifs-animator.exe`. It is a single file
that needs no Python and no installer. MP4, WebM and MOV export uses
[ffmpeg](https://ffmpeg.org), found on the PATH or next to the program. Everything
else works without it.

## Find your way around

| Tab | What you pick, by picture |
| --- | --- |
| Scenes | 35 finished animations, and *Surprise me* for a random one |
| Random | A new flower, kaleidoscope or planetarium at every press, already animated |
| Objects | Forms that grow on other forms, or stand beside them, each with its own iterations |
| Shape | 38 solids, from cubes and gems to a petal, a skull, a mushroom, a turret, a Mandelbulb and a gyroid, or your own OBJ or STL file |
| Pattern | 16 ways for each copy to follow the last, and 5 rules for how the step changes |
| Fractal | Sierpinski, Menger, Jerusalem cube, Cantor dust, trees, Julia sets, sphere packings, Hopf rings, the Lorenz and other attractors, scattered fields, falling pieces, orbits, or your own branches |
| Symmetry | Mirrors, rotations and the symmetries of the cube, the tetrahedron and the twelve-pointed star, up to 120 copies |
| Warp | Curved transformations: twist, bend, swirl, inversion through a sphere, power maps, ripple and flow, on the whole form or at every step |
| Material | 12 finishes, from wire and copper rods to crystal and hologram |
| Colour | Palettes, spread by step, branch, mirror copy, height or distance |
| Light | Four lights to drag on a plan or in the 3D view |
| View | Flat, side by side, over/under, anaglyph or interlaced, plus backdrop and fog |

Every thumbnail is drawn live from the scene you are working on. Point at one to
see it turn.

**In the 3D view.** Drag to orbit, right-drag to pan, scroll to zoom. The coloured
handles move, turn or scale the step from one copy to the next. With *Custom Maps*
chosen under Fractal, click a numbered branch and drag it.

![Objects growing on objects](docs/objects.png)

**Objects.** *Grow it on itself* puts the whole pattern on every copy: a Nautilus
on every pearl of a Nautilus, and again on those. *Grow another shape* does it with
something different. Choose the sides it sprouts from, its size, its distance and
how many copies carry one. Click an object in the 3D view or its number in a panel
to edit it. Each has its own shape, pattern, fractal, symmetry, colours and moves
on the timeline. The material and lights are shared.

An object can be there from the start or **grow in during a move**. Select the move on
the timeline first and add the object, or choose under *When*. Start with a sphere, let
Move 1 wind it into a spiral, and let the spiral grow on itself only in Move 2. It can
shrink away again in a later move.

**Random.** One press makes something that has never existed. Each one has a code that
makes it again, and is an ordinary project to edit, save and export.

![Thirty random flowers](docs/flowers.jpg)

**Flowers** roll everything afresh: how many layers and the
symmetry of each, the petals' outline, length, width, thickness, curl and ruffles, the
angle from one petal to the next, and the colours, as shades of one, a pair, or many.
Each flower opens from its bud, and can close again for a seamless loop. *Raise* opens
and closes a layer, and the Shape tab forms its petals.

![Random kaleidoscopes](docs/kaleidoscopes.jpg)

**Kaleidoscopes** hold beads, strings, bands and Mobius strips between mirrors: round
one axis like the toy, or meeting in a point so that the pattern covers a ball. Every
360° of *Morph* tips the chamber to a random side. The pieces fall, bump into each other,
settle and make a new pattern, always the same way for the same project.

![Random planetariums](docs/planets.jpg)

**Planets** have one to three suns, moons and rings, and travel on random ellipses at
random angles and speeds, fastest near the sun. They can leave tails, draw their whole
paths until the moons have made a spirograph, or stretch threads between two neighbours.
360° of *Morph* brings everything back to its start.

**On the timeline.** *Start* is the first pose and every *Move* leads to a new one.
Click a pose to edit it in the 3D view, drag its right edge to make it longer, and
use *Reverse* to come back to where you were.

| Key | Does |
| --- | --- |
| Space | Play or pause |
| W, E, R | Move, turn, scale handles |
| F | Fit the form in view |
| Left, Right, Home, End | Step through frames |
| Delete | Remove the selected move |
| Ctrl+Z, Ctrl+Y | Undo, redo |
| Ctrl+O, Ctrl+S, Ctrl+E | Open, save, export |

Work is saved automatically, and *File > Earlier versions* keeps older states.
These live in `%APPDATA%\IFS Animator`.

| Fractals and equations | Curved transformations |
| --- | --- |
| ![Fractal tab](docs/fractals.png) | ![Warp tab](docs/warp.png) |

**Famous equations.** *Morph* on the timeline carries a Julia set, an attractor, the
Hopf rings or a warp through its shapes. A Julia set can also be stacked in layers,
each with a slightly different constant.

## Describe it in plain English

`plugin/` is a plugin for [Claude Code](https://claude.com/claude-code) that turns a
sentence into a finished scene. In Claude Code:

```
/plugin marketplace add SRathinaGiri/3DIFSAnimator
/plugin install ifs-animator@ifs-animator
```

and ask, for example, *"make a glowing coral reef that sways, as a video"*. Claude
writes a recipe, looks at the result, improves it, and saves the video and a project
to open here. It needs Windows and a graphics card. On other systems, build
`ifs-render` and put it on the PATH. The same skill is a single file, `3d-ifs.skill`,
under Releases. After changing the renderer, run `tools/pack-plugin.ps1`.

## Recipes

A recipe is a short project file with shortcuts, checked strictly so that a typo is
an error with suggestions. The files in [`recipes/`](recipes/) are built-in scenes
and make good starting points. The format is described in
[`recipe.md`](plugin/skills/3d-ifs/references/recipe.md).

```
ifs-render --recipe recipes/ice-castle.json --sheet -o sheet.png
ifs-render --recipe recipes/ice-castle.json -o castle.mp4 -o castle.json
```

## Export

PNG, PNG sequence, GIF, MP4 (H.264 or H.265), WebM and MOV (ProRes 4444), with
optional music and, where the format allows, a transparent background. STL, OBJ and
PLY save the geometry of the current frame.

`ifs-render` does the same without a window:

```
ifs-render --list
ifs-render --scene "Menger Sponge" -o sponge.stl
ifs-render my-project.json --size 1920x1080 -o film.mp4
ifs-render --flower new --colours two --loop -o flower.mp4 -o flower.json
ifs-render --kaleidoscope new --mirrors ball -o kaleidoscope.mp4
ifs-render --planets new --trails spirograph -o planets.mp4
```

## Light or dark

![The light theme](docs/light.png)

The *Theme* menu has a dark look, a light look, and one that follows the system. The
choice is remembered, and your pictures and videos stay the same. The window opens
filling the screen; F11 switches full screen on and off.

## Your settings stay

New projects and scenes start with the 3D layout, depth, picture size, quality and
export format you chose last, also after closing the program. A saved project keeps its
own. *Back to standard settings* in the View tab starts over.

## Projects from the Qt version

Open them with *File > Open* or drop them on the window. Saving writes the new
format, which the Qt version cannot fully read, so keep a copy if you still use it.
One difference is deliberate: bright wire keeps the hue you picked, where the Qt
version washed it out towards white.

## Limits

A scene draws at most 400,000 copies or 12 million triangles. Past that, depth or
copies are reduced and the view says so. Large objects are trimmed first, losing
their smallest copies. A scene holds up to 12 objects. Curved shapes get fewer facets when there
are thousands of copies.

## Code

| Path | Holds |
| --- | --- |
| `src/project.rs` | The document and its file format |
| `src/ifs.rs` | Copies, fractal branches and symmetry |
| `src/equations.rs` | Julia sets, attractors, packings, fields and warps |
| `src/mesh.rs`, `src/figures.rs` | Shapes and mesh import |
| `src/timeline.rs` | Easing and poses over time |
| `src/render/` | GPU renderer and shaders |
| `src/export.rs`, `src/mesh_export.rs` | Video, image and model files |
| `src/recipe.rs`, `recipes/` | Recipes and their checks |
| `src/flower.rs`, `src/worlds.rs` | Random flowers, kaleidoscopes and planetariums |
| `src/motion.rs` | Falling pieces and orbits |
| `src/presets.rs` | Scenes, patterns, materials and palettes |
| `src/ui/` | The editor |

`cargo test` checks the maths, the file format and, on a machine with a GPU, the
rendered pixels.

MIT licensed, see [LICENSE](LICENSE). The skull, ten palettes and the ideas for
several worlds come from [Delirium](https://github.com/snicker02/Delirium) by Brad Stefanov (MIT), see
[THIRD-PARTY.md](THIRD-PARTY.md).
