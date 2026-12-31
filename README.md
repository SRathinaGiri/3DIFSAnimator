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
| Light | Four lights to drag on a plan or in the 3D view, real shadows and a ground |
| View | Flat, side by side, over/under, anaglyph or interlaced, plus backdrop and fog |

Every thumbnail is drawn live from the scene you are working on. Point at one to
see it turn.

**In the 3D view.** Drag to turn the scene, right-drag to move it, pinch or scroll to
zoom. The ball in the corner turns it too, and a click on X, Y or Z looks from that
side. Choose *Object* under the ball and dragging turns the chosen object instead;
with a move selected, it turns during that move. The coloured
handles move, turn or scale the step from one copy to the next. With *Custom Maps*
chosen under Fractal, click a numbered branch and drag it.

![Objects growing on objects](docs/objects.png)

**Objects.** The list is a family tree: whatever grows on an object sits right under it,
joined by a line, and folds away with the arrow. The **+** on a row grows something on
that object only: itself again, one level deeper, or another shape. The chosen row also
has **−** and **+** for how many levels it grows on itself: a Nautilus on every pearl of a
Nautilus, and again on those. **Add object** stands a form on its own, untouched by what
grows elsewhere. Deleting an object takes what grows on it along, and asks first.

Choose the sides an object sprouts from, its size, its distance and how many copies carry
one. *Grows on* moves it, with all that grows on it, to another object. Click an object in
the 3D view, in the list or its number in a panel to edit it. Each has its own shape,
pattern, fractal, symmetry, colours and moves on the timeline. The material and lights are
shared.

What changes a parent changes everything on it, never the other way round. Untick
**Follows parent** and the changes of all objects above stop there: the object only keeps
its place on every copy, and what grows on it follows it alone. Or stop just one of them.
Without *Turn* it stays upright like the cabins of a Ferris wheel, without *Size* it is
equally big along a shrinking spiral, and without *Moves* it stays behind while its parent
travels on. Its line in the tree is dashed. It can also follow at first and **slowly let
go during a move**, then take hold again in a later one.

Every object can leave a glowing **trail** wherever it moves: a *Tail* that thins out like
a comet's, a *Path* that keeps the whole way, *Strings* between neighbouring copies, or
*Echoes*, fading pictures of itself. Set the length, width and shine for each object, and
let the colours run along it. Hide the object to see only what it draws.

Trails can **light up what is near them**: raise *Lights up* and every trail becomes a lamp
in its own colour, shining on the forms, on the stage and in mirrors. *Make it night* turns
the other lamps down so that it shows, and with shadows on, forms stand in its way.

![Melting, dust, paths, magnets, mirrors, shadows, light from trails and music](docs/effects.jpg)

Copies can **melt into another shape** during a move: choose the move on the timeline, then
*Shape* on the right. A cube can become a sphere in one move and a star in the next, each
object on its own, and with a wave the change runs through the copies.

They can also **scatter into dust and gather again**: choose *Scatter* for one move and
*Gather* for a later one. The dust bursts out, swirls, blows away in the wind or falls like
sand, and drifts until it is called back. Change the shape or the pattern in between, and it
comes together as something else. What grows on an object goes along with it.

A form can also **follow a path**. In the Objects tab pick a ready-made curve (circle, figure
eight, spiral, wave, loop, heart, knot, rose) or press *Draw your own* and draw it in the 3D
view, flat on the ground or facing you. Drag its dots to bend it. The form then *flies* along
it, *grows* along it copy by copy like a vine, or its copies follow each other in a *parade*,
like a snake. Every object can have a path of its own, and with a trail it draws the curve in
the air.

And everything can **dance to music**. Open the Music tab, choose a song (MP3, WAV, M4A,
FLAC, OGG) and pick a ready-made dance: Heartbeat, Ripple, Equaliser, Dancer, Breathe or
Fireworks. Or decide what follows what: the bass can make an object swell, the beat make it
jump, the voices curl it and the cymbals change its colours. With *Ripple* the music runs
through the copies one after another. You hear the song while playing, and exported videos
have it too. *Fill the song* makes the animation as long as the song, and *End moves on
beats* lines the moves up with it.

Any object can be a **magnet** for the others. In the Objects tab choose what it does to
the copies near it: *Pull* gathers them on its surface, *Push* makes them give way, *Swirl*
sweeps them around it, *Face* turns them towards it like flowers to the sun, and *Swell*
makes them grow. Send it along a path and it leaves its mark wherever it passes; hide it,
and an unseen hand does the work. A magnet leaves alone what it grows on, what grows on it
and other magnets. Every move can switch it on or off.

Any object can also be a **mirror** or made of **glass**. In the Material tab, under *What
it is made of*, pick Mirror or Glass for the chosen object. Real rays of light are followed:
mirrors show each other and what lies behind the camera, and glass turns the scene upside
down like a crystal ball. *Tint* dyes the light, *Bending* goes from water to diamond, and
*Rainbow* splits light into its colours like a cut gem. *Studio* sets lamps around the scene
that only mirrors and glass can see.

**Real shadows** are in the Light tab. Solid forms then keep the light from each other, soft
or sharp, and *Corners* darkens narrow places, which brings out the depth of a fractal.
Coloured glass casts coloured shadows. Under *Ground* you can lay a round stage below the
scene, or only its shadow on any background. *One strong light* makes shadows clearest.

A **wave** lets the copies move one after another instead of all at once: from the first
to the last, from the last to the first, from the middle, or scattered. A turn then runs
along a spiral like through a whip, children let go of their parent one by one, and a
flower opens petal by petal. All copies arrive by the end of each move, so the poses on
the timeline stay as they are; tick *Flows on* for a wave that never stops, in a loop.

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
| Ctrl+N, Ctrl+O, Ctrl+S, Ctrl+W | New, open, save, close |
| Ctrl+E, Ctrl+, | Export, settings |
| F11 | Full screen |

The program starts with a new project. *File > Continue last work* brings back what was
open before, even if it was never saved, and *File > Earlier versions* keeps older states.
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
ifs-render --recipe recipes/ice-castle.json -o castle.mp4 -o castle.ifs
```

## Export

PNG, PNG sequence, GIF, MP4 (H.264 or H.265), WebM and MOV (ProRes 4444), with
optional music and, where the format allows, a transparent background. STL, OBJ and
PLY save the geometry of the current frame.

`ifs-render` does the same without a window:

```
ifs-render --list
ifs-render --scene "Menger Sponge" -o sponge.stl
ifs-render my-project.ifs --size 1920x1080 -o film.mp4
ifs-render --flower new --colours two --loop -o flower.mp4 -o flower.ifs
ifs-render --kaleidoscope new --mirrors ball -o kaleidoscope.mp4
ifs-render --planets new --trails spirograph -o planets.mp4
```

### Motion blur and lens blur

Under *View*, **Camera blur** gives exports the softness of a real camera. *Motion blur*
smears whatever moves (0.5 is what films use). *Lens blur* softens what is nearer or
farther than the *Focus* and turns bright points into glowing discs; a button focuses on
the chosen object. Every frame is then blended from many pictures, 48 unless you change
it, so exports take longer. The 3D view shows a quick version while you edit, and playing
there stays sharp.

## Light or dark

![The light theme](docs/light.png)

*Settings* has a dark look, a light look, and one that follows the system. The
choice is remembered, and your pictures and videos stay the same. The window opens
filling the screen; F11 switches full screen on and off.

## Settings

*Settings* in the toolbar holds the folders for projects and exports, the export format,
3D layout, picture size, frames per second and quality that new projects start with, the
theme, and whether the program starts with a new project or the last one. Choices made
while working are remembered as the new defaults; turn off *Remember what I choose while
working* to keep them fixed. A saved project keeps its own.

## Project files

Projects are saved as `.ifs` files, which are plain JSON inside. Older `.json` projects
open as before. In *Settings*, *Open .ifs files with this program* makes them open with a
double-click in Windows, for your account only; the same button takes it back.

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
| `src/path.rs`, `src/music.rs` | Drawn paths, and hearing songs |
| `src/bvh.rs`, `src/render/rays.wgsl` | Rays of light for mirrors, glass and shadows |
| `src/glow.rs` | The light that glowing trails give |
| `src/magnet.rs` | Objects that pull, push or turn the copies of others |
| `src/motion.rs` | Falling pieces and orbits |
| `src/presets.rs` | Scenes, patterns, materials and palettes |
| `src/ui/` | The editor |

`cargo test` checks the maths, the file format and, on a machine with a GPU, the
rendered pixels.

MIT licensed, see [LICENSE](LICENSE). The skull, ten palettes and the ideas for
several worlds come from [Delirium](https://github.com/snicker02/Delirium) by Brad Stefanov (MIT), see
[THIRD-PARTY.md](THIRD-PARTY.md).
