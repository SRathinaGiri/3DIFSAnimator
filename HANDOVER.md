# Handover: DirectX 12 loses the GT 710

For whoever (person or Claude Code) goes on with this on the computer that has the fault.
This file belongs to the branch `gt710-directx` only. Delete it before merging.

## Goal

The editor window should run with DirectX 12 on a GeForce GT 710 without losing the card.
It is not urgent: the published 1.5.2 falls back to OpenGL there by itself.

## What is known

Seen on the computer with the fault (Windows 11, GT 710, NVIDIA driver 456.71 / 27.21.14.5671):

- **DirectX 12 without a window works.** `ifs-render --graphics-report` of 1.5.2 passed small
  pictures, 1280x720 with supersampling, glowing lines and many pictures in a row.
- **DirectX 12 in the editor window fails.** `graphics.log` of 1.5.2:
  `Placed buffer creation failed ... 0x887A0005`, then `LOST the graphics card`. The reason Windows
  gives is again 0x887A0005 (device removed), not hung (0006), reset (0007) or driver internal
  error (0020). The buffer is only where it was noticed; the cause came earlier.
- In 1.5.1 the same fault looked like a hang while starting. The task was ended by hand. The panic
  was `Queue::write_buffer: Buffer with '' label is invalid`, because wgpu keeps quiet about a lost
  device. Probably an error box was stuck behind the window; that is a guess.
- 1.5.2 noticed the loss and wrote "starting again". The log after it shows OpenGL in use.
- **Vulkan crashes** (0xc0000005) right after the device opens, while pipelines are made. Every
  system is tried in a child process first, so this no longer hurts. Probably the driver's fault.
- **OpenGL works**, without and with the window.
- On the development computer (Intel Iris Xe) nothing fails, with any system.

## What was found on 31-12-2026, on the GT 710

**The loss of DirectX 12 comes from too much card memory in use**, and is fixed. The window drew its
picture at double size for smooth edges, which takes about 1 GB on a 4K screen.

- The card has 2 GB. Up to 965 MB in use worked, from 1000 MB it was lost. The coarse picture was
  lost too once other memory was held, so it is the memory and not the double size itself.
- Windows first allows the program 1706 MB, then only 600 to 900 MB once the window shows. That is
  why `graphics::spare` goes by the size of the card, and stays below 40 % of it.
- Small pictures, shadows and the way pictures are shown are not needed for the loss.

Changed: `App::fine_fits` decides about double size, `Renderer::let_go` frees old pictures before
new ones are made and before an export, and resizing the window during an export no longer ends
the program (`export::hold_back`). *Settings > Preview size* sets how large the preview is. Trials
(`IFS_TRIAL`) still fill all the space, as that is the hardest case.

**The hang with shadows had another cause**, and is fixed too. It was first seen while resizing, but
any new picture could bring it on, also with the preview at 640. Shadows, mirrors and glass are
drawn in tiles, and one tile of 512 took this card over two seconds, after which Windows resets it
(0x887A0006). A tile of 128 took up to 0.3 s.

- `next_tile` in `src/render/mod.rs` now picks the size of the tiles from the time they take.
- Where the light takes long, the editor leaves it out while something moves, and draws it coarser
  once all is still (`App::draw_view`, `App::quick_enough`). Exports and stills are not affected.
- The time goes with the width of the picture rather than with its pixels, if triangles are tiny.

## Still open

- A very heavy scene with shadows (435 000 triangles) still holds up the editor on this card: 2 to 4
  seconds after each change at 640, about 6 at first with a preview that fills the window.

- An export with the large preview open used up to 934 MB, which is close to the limit.
- **OpenGL**: `glass_that_does_not_bend_is_not_seen` can fail the first time with "Could not lock
  adapter context". The version before this work does so too. A second run passes.
- Vulkan still crashes, as before.

To repeat the report, leave mouse and keyboard alone and run:

```
cargo build --release
target\release\ifs-render.exe --graphics-report
```

A fix can be tried on the spot by choosing DirectX 12 in *Settings > Graphics*. If it fails, the
editor switches again by itself. To make it forget what failed, delete `graphics.json` in
`%APPDATA%\IFS Animator`.

If Microsoft's checker is wanted: Windows feature *Graphics Tools* (needs an administrator), then
set `WGPU_VALIDATION=1` **and** pass the flags in `ui::run`, as the setup there may not read it.

Do not update the NVIDIA driver before the first report. A newer one may well cure both faults, so
it is worth trying afterwards, but then it is no longer possible to tell what was wrong.
Users with the old driver keep the fault, so OpenGL as the way out has to stay.

## Where things are

| File | What |
| --- | --- |
| `src/graphics.rs` | choice of system, child checks, crash and loss handling, report, trials (`IFS_TRIAL`) |
| `src/ui/mod.rs` | `run`, `App::new`, `draw_view`, recovery of the work |
| `src/render/mod.rs` | `Gpu`, `Renderer`, ray pipelines made in the background (`prepare`) |
| `src/render/rays.wgsl` | shadows, mirrors and glass |
| `src/store.rs` | writing files safely |

Good to know:

- Order on Windows: DirectX 12, Vulkan, OpenGL, software. Vulkan must never be opened in the editor
  before a child process has passed the check.
- DirectX's shader compiler is slow with nested loops, and copies a whole loop when a colour channel
  is written by a variable index. `rays.wgsl` avoids both on purpose. Keep it that way.
- `IFS_ANIMATOR_DATA` points the program to another data folder for experiments.
- Debug builds only: `IFS_GRAPHICS_FAIL=dx12,vulkan` lets checks crash, and `IFS_UI_SCRIPT` replays
  input; its commands `lose`, `hang` and `crash` imitate faults (see `src/ui/script.rs`).

## Tests

```
cargo test --lib
$env:IFS_NEED_GPU=1; $env:IFS_GRAPHICS="dx12"; cargo test --test render
$env:IFS_GRAPHICS="gl"; cargo test --test render -- --test-threads=1
```

At handover: 98 general tests pass. The 17 picture tests pass with DirectX 12 and OpenGL on the
GT 710. Before this fix they passed with Vulkan too, on the development computer. OpenGL has crashed there with several test threads at once. Vulkan tests
are expected to crash on the GT 710.

## Left over from the audit

All its defects were fixed in 1.5.1, apart from one suggestion: automatic tests on GitHub (Windows).
Exporting while editing has not been tested with OpenGL.

## Rules of the project

- Commit, push and publish only when the owner says so.
- Plain English, short sentences, in the program and in all texts. No jargon towards users.
- A new version must draw old projects the same as before.

## Publishing, when asked to

1. New version in `Cargo.toml` and `plugin/.claude-plugin/plugin.json`.
2. `cargo build --release`, copy both programs to the main folder, run `tools/pack-plugin.ps1`.
3. Pack the skill folder `plugin/skills/3d-ifs` as `plugin/3d-ifs.skill`.
4. `release/IFSAnimator-<version>-windows-x64.zip`: both programs, `LICENSE`, `THIRD-PARTY.md`, and
   `README.md` with its `docs/` links made absolute.
5. Merge to `main` without this file, tag `v<version>`, `gh release create` with the zip and the
   skill, then download and compare.
