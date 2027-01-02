<h1 align="center">IFS Animator</h1>

<p align="center">
  <a href="https://github.com/SRathinaGiri/3DIFSAnimator/releases/latest"><img src="docs/hero.webp" width="100%" alt="IFS Animator: words, flowers, castles, planets and fractals in motion"></a>
</p>

<p align="center">
  Take a shape. Repeat it with a turn, a step and a change of size, and it becomes a shell,
  a flower, a castle or a galaxy.<br>Make it move, and save it as a video, a picture or a 3D print.
</p>

<p align="center">
  An open-source studio for procedural animation: turn any of 16 generated worlds into an animated
  object, repeat it across a 3D pattern, and control how each object moves, appears and disappears.
</p>

<p align="center">
  <a href="https://github.com/SRathinaGiri/3DIFSAnimator/releases/latest"><img src="docs/cards/download.png" width="32%" alt="Download for Windows"></a>
  <a href="#features"><img src="docs/cards/features.png" width="32%" alt="Features"></a>
  <a href="#first-steps"><img src="docs/cards/first-steps.png" width="32%" alt="First steps"></a>
  <a href="#words-in-3d"><img src="docs/cards/words.png" width="32%" alt="Words in 3D"></a>
  <a href="#gallery"><img src="docs/cards/gallery.png" width="32%" alt="Gallery"></a>
  <a href="#say-it-in-english"><img src="docs/cards/plain-english.png" width="32%" alt="Say it in English"></a>
  <a href="https://github.com/SRathinaGiri/3DIFSAnimator/releases"><img src="docs/cards/whats-new.png" width="32%" alt="What's new"></a>
  <a href="https://github.com/SRathinaGiri/3DIFSAnimator/issues"><img src="docs/cards/ideas.png" width="32%" alt="Share an idea"></a>
  <a href="#for-developers"><img src="docs/cards/build.png" width="32%" alt="For developers"></a>
</p>

## Get it

1. Download the **windows-x64.zip** from [Releases](https://github.com/SRathinaGiri/3DIFSAnimator/releases/latest) and unzip it.
2. Start `ifs-animator.exe`. There is nothing to install.
3. If Windows asks, choose *More info*, then *Run anyway*. The program is free and not code-signed.

You need Windows 10 or 11 and a graphics card with DirectX 12, Vulkan or OpenGL. The program
finds out by itself which of them works on your computer, and *Settings > Graphics* lets you choose.
To save **MP4 videos**, also get [ffmpeg](https://ffmpeg.org) and put `ffmpeg.exe` next to the
program. GIFs, pictures and 3D models work without it.

![The editor](docs/editor.png)

## First steps

1. **Pick a scene.** Open the *Scenes* tab and click a picture, or press *Surprise me*.
2. **Press Play**, or the space bar.
3. **Make it yours.** Go down the tabs on the left and click other shapes, patterns, materials
   and colours. Every little picture shows your own scene with that change.
4. **Make it move.** Press *+ Move*, then turn, shift or scale with the coloured handles. The
   program fills in everything between the two poses.
5. **Press Export** for a video, a GIF, a picture or a model to print.

Made a mistake? Ctrl+Z takes back every step. Tabs, effects and keys are all explained in
**[the full guide](docs/guide.md)**.

## Features

### ✨ Create

- **37 finished scenes** to play with, and *Surprise me* for a random one
- **39 solids**, from cubes and gems to a skull, a mushroom, a Mandelbulb and solid letters, or your own OBJ or STL file
- **16 patterns**, such as nautilus, helix, sunflower and staircase
- **Fractals and famous equations**: Sierpinski, Menger, trees, Julia sets, sphere packings, Hopf rings, the Lorenz butterfly
- **Objects on objects**: a shell on every pearl of a shell, level after level, in a family tree
- **Words, names and numbers** in any font of your computer
- **Random** flowers, kaleidoscopes (with your own words inside), planetariums, rangoli, 3D kolams, snow crystals, fireworks, trees, galaxies, clockworks, cities, castles, butterflies, coral reefs, jellyfish and crystal caves, new at every press
- **Symmetry** with up to 120 mirrored copies, and **warps** that twist, bend, swirl and ripple

### 🎬 Animate

- **Moves on a timeline**: set the poses, the program does the rest
- **Every move on its own**: which objects are there, how they come and go, and their effects, pattern, fractal, symmetry and warp
- **Melt** one shape into another, or one word into the next
- **Scatter** into dust and **gather** again as something else
- **Paths** to fly, grow or parade along, ready-made or drawn by you
- **Dance to music**: bass, beat and voices of your own song move the scene
- **Magnets** that pull, push, swirl or swell what comes near
- **Waves** that run through the copies, and **trails**: tails, strings, echoes and whole paths

### 💡 Light and look

- **12 materials**, from wire and copper to crystal and hologram, and **21 palettes**
- **Mirrors and glass** with real reflections and rainbows
- **Real shadows**, a stage, and trails that light up what is near them
- **Motion blur and lens blur** like a real camera

### 💾 Share

- **Videos** (MP4, WebM, MOV), **GIFs** and **pictures**, also with a transparent background
- **Stereo 3D** for 3D glasses and TVs: side by side, over/under, red-cyan
- **3D printing**: STL, OBJ and PLY
- **Dark and light theme**, undo, autosave and earlier versions of your work

![Melting, dust, paths, magnets, mirrors, shadows, light from trails and music](docs/effects.jpg)

## Words in 3D

Open the *Text* tab, type a name, a number or a greeting, and press *Turn this object into text*.
Every letter is a solid form of its own, so all effects work on it.

- Any font on your computer, in any script it knows
- Letters, one block, a ring of words, or words *written with* small stars, balls or other words
- *Words become*: select a move, type the next word, and one melts into the other

![2026 becomes 2027, with fireworks and a ring of words](docs/new-year.jpg)

For a greeting of your own, open the scene *New Year 2027* and change the words.

![The Text tab](docs/text.png)

## Gallery

![Twenty of the built-in scenes](docs/worlds.png)

**Random flowers.** Each has a code that makes it again.

![Thirty random flowers](docs/flowers.jpg)

| Random kaleidoscopes | Random planetariums |
| --- | --- |
| ![Random kaleidoscopes](docs/kaleidoscopes.jpg) | ![Random planetariums](docs/planets.jpg) |

![More random worlds](docs/more-worlds.jpg)

## Say it in English

No clicking at all: tell [Claude Code](https://claude.com/claude-code) what you want to see. Add
the plugin once,

```
/plugin marketplace add SRathinaGiri/3DIFSAnimator
/plugin install ifs-animator@ifs-animator
```

then ask, for example:

> *Make a glowing coral reef that sways, as a video.*
>
> *Write "Happy Birthday Maya" in gold letters that burst into dust.*

You get the video and a project to open and change in the program. The same skill is one file,
`3d-ifs.skill`, under [Releases](https://github.com/SRathinaGiri/3DIFSAnimator/releases/latest). It needs Windows and a graphics card.

## Good to know

- **Slow export?** Mirrors, glass, shadows and camera blur take the longest. Try a smaller picture first.
- **Sharing a project with words?** The other computer needs the same font, or it uses a plain one.
- **Projects** are `.ifs` files. Older `.json` projects, also from the earlier
  [Qt version](https://github.com/SRathinaGiri/IFSAnimator), still open. The Qt version cannot
  fully read files saved here, so keep a copy if you still use it.
- **Found a problem or have an idea?** [Tell us here](https://github.com/SRathinaGiri/3DIFSAnimator/issues).

## For developers

<details>
<summary><b>Build it, command line, recipes and code</b> (click to open)</summary>

### Build it

You need [Rust](https://rustup.rs) 1.95 or newer and a graphics card with Vulkan, DirectX 12 or
Metal.

```
cargo run --release
```

The finished program is `target/release/ifs-animator.exe`, a single file. MP4, WebM and MOV export
uses ffmpeg, found on the PATH or next to the program. `cargo test` checks the maths, the file
format and, on a machine with a GPU, the rendered pixels.

### Command line

`ifs-render` saves the same files as the *Export* button, without a window:

```
ifs-render --list
ifs-render --scene "Menger Sponge" -o sponge.stl
ifs-render my-project.ifs --size 1920x1080 -o film.mp4
ifs-render --flower new --colours two --loop -o flower.mp4 -o flower.ifs
ifs-render --kaleidoscope new --mirrors ball --words "Happy, 2027" -o kaleidoscope.mp4
ifs-render --castle new -o castle.mp4
ifs-render --planets new --trails spirograph -o planets.mp4
```

For Linux, take the **linux-x64.tar.gz** from Releases, or build it with
`cargo build --release --no-default-features`. It is only `ifs-render`, which needs neither
a window nor sound. [Rendering on a rented graphics card](docs/rented.md) tells how to use it.

### Recipes

A recipe is a short project file with shortcuts, checked strictly so that a typo is an error with
suggestions. The files in [`recipes/`](recipes/) are built-in scenes and make good starting
points. The format is described in [`recipe.md`](plugin/skills/3d-ifs/references/recipe.md).

```
ifs-render --recipe recipes/ice-castle.json --sheet -o sheet.png
ifs-render --recipe recipes/ice-castle.json -o castle.mp4 -o castle.ifs
```

### The plugin

`plugin/` holds the Claude Code plugin with a copy of `ifs-render`. After changing the renderer, run
`tools/pack-plugin.ps1`. On other systems than Windows, build `ifs-render` and put it on the PATH.

### Code

| Path | Holds |
| --- | --- |
| `src/project.rs` | The document and its file format |
| `src/ifs.rs` | Copies, fractal branches and symmetry |
| `src/equations.rs` | Julia sets, attractors, packings, fields and warps |
| `src/mesh.rs`, `src/figures.rs` | Shapes and mesh import |
| `src/letters.rs` | Fonts, and words as solid letters |
| `src/timeline.rs` | Easing and poses over time |
| `src/render/` | GPU renderer and shaders |
| `src/export.rs`, `src/mesh_export.rs` | Video, image and model files |
| `src/recipe.rs`, `recipes/` | Recipes and their checks |
| `src/flower.rs`, `src/worlds.rs`, `src/scenery.rs` | Random flowers; kaleidoscopes and planetariums; the other worlds |
| `src/path.rs`, `src/music.rs` | Drawn paths, and hearing songs |
| `src/bvh.rs`, `src/render/rays.wgsl` | Rays of light for mirrors, glass and shadows |
| `src/glow.rs` | The light that glowing trails give |
| `src/magnet.rs` | Objects that pull, push or turn the copies of others |
| `src/motion.rs` | Falling pieces and orbits |
| `src/presets.rs` | Scenes, patterns, materials and palettes |
| `src/ui/` | The editor |

</details>

## Licence

Free under the [MIT licence](LICENSE). The skull, ten palettes and the ideas for several worlds come
from [Delirium](https://github.com/snicker02/Delirium) by Brad Stefanov (MIT), see
[THIRD-PARTY.md](THIRD-PARTY.md).
