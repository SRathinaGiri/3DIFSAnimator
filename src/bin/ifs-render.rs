//! Render projects without opening the editor.

use ifs_animator::graphics;
use ifs_animator::export::{self, Format, Job, Progress};
use ifs_animator::kept::Keep;
use ifs_animator::render::{Gpu, Image, Options, Renderer};
use ifs_animator::flower::{self, Colours};
use ifs_animator::worlds::{Mirrors, Order, Pieces, Trails, World};
use ifs_animator::{kept, mesh_export, presets, project::{MusicPart, Project}, recipe, timeline};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;

const USAGE: &str = "\
Render IFS Animator projects from the command line.

usage: ifs-render <project.ifs | --scene NAME | --recipe FILE | --flower new |
                   --kaleidoscope new | --planets new> -o OUTPUT [options]

The output name decides what is written:
  .png             one frame
  .mp4 .webm .mov  video (needs ffmpeg)
  .gif             animated GIF
  .stl .obj .ply   geometry of one frame
  .ifs             the finished project, to open in IFS Animator (or .json)
  a folder         PNG sequence

-o can be given several times.

An animation that is stopped keeps its finished frames in a folder beside the
project or recipe, or else beside the output. The same command then goes on from
there, with the same random scene where the code was left to chance.

options:
  --scene NAME     use a built-in scene (see --list)
  --song FILE      tell the length, tempo and loud parts of a song, and stop
  --recipe FILE    use a recipe: a short project with shortcuts, checked strictly
  --flower CODE    grow a flower: \"new\" for one never seen before, or the
                   code of an earlier one
  --kaleidoscope CODE  pieces that fall between mirrors, the same way
  --planets CODE   suns, planets and moons on random orbits, the same way
  --rangoli, --snow-crystal, --fireworks, --tree, --galaxy, --clockwork,
  --city, --castle, --butterflies, --coral-reef, --jellyfish,
  --crystal-cave, --3d-kolam CODE  and these, the same way
  --colours WHICH  for all of these: any, one, two or many
  --loop           for --flower: close again, so the animation repeats
  --mirrors WHICH  for --kaleidoscope: any, round or ball
  --pieces LIST    for --kaleidoscope: only these inside, such as
                   \"hearts,flat stars\" (--names lists them), or none
  --words LIST     for --kaleidoscope: words of yours inside, such as
                   \"Hope,2027\"
  --trails WHICH   for --planets: none, tails, spirograph or strings
  --sheet          with a .png, draw frames from the whole animation side by side
                   and report how well each one fills the picture
  --frame N        frame for a still or geometry (default 0)
  --frames A-B     range for animations (default: all)
  --size WxH       size per eye
  --graphics WHICH vulkan, dx12 or opengl (default: whatever works here)
  --graphics-report  try them all and say what goes wrong
  --h265           use H.265 for .mp4
  --transparent    leave out the background where the format allows
  --list           list built-in scenes
  --names          list every shape, pattern, warp, palette and other name
  --fonts          list the fonts of this computer, for text";

fn main() {
    let result = run();
    if let Err(e) = &result {
        eprintln!("error: {e}");
    }
    // Every file is written by now.
    graphics::end(result.is_err() as u32);
}

/// Opened when first needed, and then used for all files.
struct Card {
    wanted: Option<graphics::System>,
    gpu: Option<Arc<Gpu>>,
}

impl Card {
    fn get(&mut self) -> Result<Arc<Gpu>, String> {
        if self.gpu.is_none() {
            let program = std::env::current_exe().map_err(|e| e.to_string())?;
            let (system, news) = graphics::settle(&program, self.wanted);
            if let Some(news) = news {
                eprintln!("note: {news}");
            }
            let _starting = graphics::Starting::new();
            self.gpu = Some(Gpu::headless(system)?);
            if graphics::current() == Some(graphics::System::Software) {
                eprintln!("note: no graphics card is used. The processor draws, which takes far longer.");
            }
        }
        Ok(self.gpu.clone().expect("it was just opened"))
    }
}

fn run() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let mut card = Card { wanted: None, gpu: None };
    let mut recipe = None;
    // Beside which file finished frames are kept, and what to note there.
    let mut source = None;
    let mut note = String::new();
    let (mut project, mut outputs, mut frame, mut range, mut size) = (None, vec![], 0u32, None, None);
    let (mut h265, mut transparent, mut sheet) = (false, false, false);
    let (mut grown, mut by_chance, mut order) = (None, false, Order::default());
    let pair = |s: &str, sep: char| -> Option<(u32, u32)> {
        let (a, b) = s.split_once(sep)?;
        Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
    };
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(format!("{arg} needs a value"));
        match arg.as_str() {
            "--graphics-report" => {
                eprintln!("Trying every graphics system. This may take a few minutes.");
                println!("{}", graphics::report(&std::env::current_exe().map_err(|e| e.to_string())?));
                return Ok(());
            }
            graphics::CHECK => return graphics::run_check(&value()?),
            "--graphics" => {
                let which = value()?;
                card.wanted = match which.as_str() {
                    "auto" => None,
                    _ => Some(graphics::System::parse(&which).ok_or("--graphics is auto, vulkan, dx12 or opengl")?),
                };
            }
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            "--list" => {
                presets::STARTERS.iter().for_each(|s| println!("{:<18} {}", s.name, s.about));
                return Ok(());
            }
            "--scene" => {
                let name = value()?;
                project = Some(presets::starter(&name).ok_or(format!("no built-in scene called {name}; try --list"))?);
            }
            world if World::ALL.iter().any(|w| w.0.flag() == world) => {
                order.world = World::ALL.iter().find(|w| w.0.flag() == world).expect("just found").0;
                let code = value()?;
                by_chance = code.eq_ignore_ascii_case("new");
                let seed = if by_chance { Some(flower::new_seed()) } else { flower::seed(&code) };
                grown = Some(seed.ok_or(format!("{code} is not a code; use \"new\" or a code like 1A2B-3C4D-5E6F7"))?);
            }
            "--colours" | "--colors" => {
                let which = value()?;
                order.colours = Colours::ALL.into_iter().find(|c| c.1.eq_ignore_ascii_case(&which)).ok_or("--colours is any, one, two or many")?.0;
            }
            "--mirrors" => {
                let which = value()?;
                order.mirrors = Mirrors::ALL.into_iter().find(|c| c.1.eq_ignore_ascii_case(&which)).ok_or("--mirrors is any, round or ball")?.0;
            }
            "--pieces" => order.pieces = Pieces::named(value()?.split(',').filter(|n| !n.eq_ignore_ascii_case("none"))).map_err(|e| format!("--pieces: {e}"))?,
            "--words" => order.words = value()?,
            "--trails" => {
                let which = value()?;
                order.trails = Trails::ALL.into_iter().find(|c| c.1.eq_ignore_ascii_case(&which)).ok_or("--trails is none, tails, spirograph or strings")?.0;
            }
            "--loop" => order.closes = true,
            "--fonts" => {
                ifs_animator::letters::families().iter().for_each(|f| println!("{f}"));
                return Ok(());
            }
            "--names" => {
                recipe::names().iter().for_each(|(key, names)| println!("{key}: {}\n", names.join(", ")));
                return Ok(());
            }
            "--song" => {
                let song = ifs_animator::music::listen(Path::new(&value()?))?;
                let tempo = if song.tempo > 0.0 { format!("about {:.1} beats a minute", song.tempo) } else { "no steady beat".into() };
                println!("{:.2} s, {tempo}, {} beats, the first at {:.2} s", song.seconds, song.beats.len(), song.beats.first().unwrap_or(&0.0));
                println!("  from   volume bass middle treble beats");
                const PARTS: usize = 16;
                let long = song.seconds / PARTS as f32;
                for i in 0..PARTS {
                    let (a, b) = (i as f32 * long, (i + 1) as f32 * long);
                    let mean = |part| (song.sum(part, b) - song.sum(part, a)) / long;
                    let [v, l, m, h] = [MusicPart::Volume, MusicPart::Bass, MusicPart::Middle, MusicPart::Treble].map(mean);
                    println!("{a:>6.1} s {v:>6.2} {l:>5.2} {m:>5.2} {h:>6.2} {:>5}", song.beats.iter().filter(|t| (a..b).contains(*t)).count());
                }
                return Ok(());
            }
            "--recipe" => {
                recipe = Some(value()?);
            }
            "--sheet" => sheet = true,
            "-o" | "--output" => outputs.push(PathBuf::from(value()?)),
            "--frame" => frame = value()?.parse().map_err(|_| "--frame needs a number")?,
            "--frames" => range = Some(pair(&value()?, '-').ok_or("--frames looks like 0-47")?),
            "--size" => size = Some(pair(&value()?, 'x').ok_or("--size looks like 1920x1080")?),
            "--h265" => h265 = true,
            "--transparent" => transparent = true,
            other if other.starts_with('-') => return Err(format!("unknown option {other}\n\n{USAGE}")),
            path => {
                project = Some(Project::load(Path::new(path))?);
                source = Some(PathBuf::from(path));
            }
        }
    }
    // Only films are kept, so a picture never goes on from one.
    let film = !sheet && outputs.iter().any(|o| matches!(format_of(o, h265), Ok(Some(_))));
    if let Some(path) = recipe {
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
        let mut cooked = recipe::cook_for(&text, size).map_err(|e| format!("{path} has mistakes\n{e}"))?;
        if film && !cooked.codes.is_empty() {
            let start = format!("recipe {} ", kept::mark(&format!("{size:?} {text}")));
            if let Some(codes) = go_on(&kept::folder(Path::new(&path)), &start) {
                let codes: Vec<String> = codes.split(' ').map(str::to_owned).collect();
                cooked = recipe::cook_again(&text, size, &codes).map_err(|e| format!("{path} has mistakes\n{e}"))?;
            }
            note = start + &cooked.codes.join(" ");
        }
        cooked.warnings.iter().for_each(|w| println!("warning: {w}"));
        let mut cooked = cooked.project;
        cooked.find_song(Path::new(&path).parent().unwrap_or(Path::new("")));
        project = Some(cooked);
        source = Some(PathBuf::from(path));
    }
    if let Some(mut seed) = grown {
        let world = order.world;
        if film && by_chance {
            let start = format!("world {} ", kept::mark(&format!("{size:?} {order:?}")));
            let before = outputs.iter().find_map(|o| go_on(&kept::folder(o), &start));
            seed = before.and_then(|code| flower::seed(&code)).unwrap_or(seed);
            note = start + &flower::code(seed);
        }
        println!("{} {}", world.label().to_lowercase(), flower::code(seed));
        for (given, name, owner) in [(order.closes, "--loop", World::Flower), (order.mirrors != Mirrors::Any, "--mirrors", World::Kaleidoscope), (order.pieces != Pieces::default(), "--pieces", World::Kaleidoscope), (!order.words.is_empty(), "--words", World::Kaleidoscope), (order.trails != Trails::default(), "--trails", World::Planets)] {
            if given && world != owner {
                return Err(format!("{name} belongs to {}", owner.flag()));
            }
        }
        project = Some(order.make(seed, size));
    } else if order != Order::default() {
        return Err("--colours, --loop, --mirrors, --pieces, --words and --trails belong to random worlds such as --flower".into());
    }
    let mut project = project.ok_or(USAGE)?;
    if outputs.is_empty() {
        return Err("no output given (-o)".into());
    }
    if let Some((w, h)) = size {
        (project.view.render_width, project.view.render_height) = (w as f32, h as f32);
    }
    project.view.transparent_export |= transparent;
    project.sanitize();

    outputs.into_iter().try_for_each(|output| write(&mut card, project.clone(), output, frame, range, h265, sheet, source.as_deref(), &note))
}

/// What an export that was stopped has noted, to go on with the same scene.
fn go_on(folder: &Path, start: &str) -> Option<String> {
    let (codes, frames) = kept::noted(folder, start)?;
    eprintln!("note: this goes on with {codes}, of which {frames} frames are ready. For a new one, delete the folder {}.", folder.display());
    Some(codes)
}

/// The kind of film that a name stands for, or none if it is something else.
fn format_of(output: &Path, h265: bool) -> Result<Option<Format>, String> {
    let ext = output.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    Ok(Some(match ext.as_str() {
        "png" | "stl" | "obj" | "ply" | "ifs" | "json" => return Ok(None),
        "mp4" if h265 => Format::H265,
        "mp4" => Format::H264,
        "webm" => Format::Webm,
        "mov" => Format::ProRes,
        "gif" => Format::Gif,
        "" => Format::Sequence,
        other => return Err(format!("cannot write .{other} files")),
    }))
}

/// Six frames from start to end in one picture, with what can be measured.
fn contact_sheet(gpu: Arc<Gpu>, project: &Project, output: &Path) -> Result<(), String> {
    const COLUMNS: usize = 3;
    const SHOWN: u32 = 6;
    let mut r = Renderer::new(gpu);
    let last = timeline::total_frames(project) - 1;
    println!("{:.1} s, {} frames, {} objects", (last + 1) as f32 / project.animation.fps, last + 1, project.objects.len() + 1);
    let mut o = export::options(project);
    let scale = 560.0 / o.width.max(o.height) as f32;
    (o.width, o.height) = (((o.width as f32 * scale) as u32).max(2), ((o.height as f32 * scale) as u32).max(2));
    let mut sheet: Option<Image> = None;
    for n in 0..SHOWN {
        let frame = (last as u64 * n as u64 / (SHOWN - 1) as u64) as u32;
        let pose = timeline::pose_at(project, frame);
        // Without a background, opacity shows what the scene covers.
        let stats = r.render(project, &pose, &Options { transparent: true, ..o })?;
        let solid = r.read()?;
        let (w, h) = (solid.width as usize, solid.height as usize);
        let covered = |x: usize, y: usize| solid.rgba[(y * w + x) * 4 + 3] > 20;
        let area = (0..w * h).filter(|i| covered(i % w, i / w)).count() as f32 / (w * h) as f32;
        let edge = (0..w).filter(|x| covered(*x, 0) || covered(*x, h - 1)).count() + (0..h).filter(|y| covered(0, *y) || covered(w - 1, *y)).count();
        let mut remark = String::new();
        if area < 0.02 {
            remark += ", almost empty";
        } else if edge > 0 {
            remark += ", reaches the edge of the picture";
        }
        if stats.limited {
            remark += ", copies cut to stay within the limits";
        }
        if let Some(e) = &stats.mesh_error {
            return Err(format!("imported mesh: {e}"));
        }
        println!("frame {frame:>4}: {:>6} copies, {:>8} triangles, fills {:>2.0}%{remark}", stats.instances, stats.triangles, area * 100.0);
        r.render_blurred(project, &pose, &o, usize::MAX)?;
        let picture = r.read()?;
        let all = sheet.get_or_insert_with(|| Image { width: (w * COLUMNS) as u32, height: (h * (SHOWN as usize).div_ceil(COLUMNS)) as u32, rgba: vec![0; w * h * 4 * SHOWN as usize] });
        let (left, top) = (n as usize % COLUMNS * w, n as usize / COLUMNS * h);
        for y in 0..h {
            let to = ((top + y) * w * COLUMNS + left) * 4;
            all.rgba[to..to + w * 4].copy_from_slice(&picture.rgba[y * w * 4..(y + 1) * w * 4]);
        }
    }
    export::write_png(output, &sheet.expect("frames were drawn"))?;
    println!("{}", output.display());
    Ok(())
}

fn write(card: &mut Card, project: Project, output: PathBuf, frame: u32, range: Option<(u32, u32)>, h265: bool, sheet: bool, source: Option<&Path>, note: &str) -> Result<(), String> {
    let last = timeline::total_frames(&project) - 1;
    if output.extension().is_some_and(|e| e.eq_ignore_ascii_case("ifs") || e.eq_ignore_ascii_case("json")) {
        project.save(&output)?;
        println!("{}", output.display());
        return Ok(());
    }
    ifs_animator::music::ready(&project)?;
    for font in ifs_animator::letters::missing(&project) {
        eprintln!("note: the font {font} is not on this computer, so its words will look different.");
    }
    if sheet && output.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")) {
        return contact_sheet(card.get()?, &project, &output);
    }
    let gpu = card.get()?;
    let ext = output.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let format = match format_of(&output, h265)? {
        Some(format) => format,
        None => {
            let mut r = Renderer::new(gpu);
            let (pose, mut o) = (timeline::pose_at(&project, frame.min(last)), export::options(&project));
            if ext != "png" {
                // Only the forms count, not the picture.
                (o.width, o.height, o.supersample) = (16, 16, false);
            }
            if ext == "png" {
                let coarser;
                (o, coarser) = export::within_memory(&mut r, &project, &pose, o)?;
                if coarser {
                    eprintln!("note: {}.", export::COARSER);
                }
            }
            let stats = if ext == "png" { r.render_blurred(&project, &pose, &o, usize::MAX)? } else { r.render(&project, &pose, &o)? };
            if let Some(e) = stats.mesh_error {
                return Err(format!("imported mesh: {e}"));
            }
            if ext == "png" {
                export::write_png(&output, &r.read()?)?;
            } else {
                mesh_export::save(&output, &r.parts())?;
            }
            println!("{}: {} copies, {} triangles", output.display(), stats.instances, stats.triangles);
            return Ok(());
        }
    };
    let (start, end) = range.unwrap_or((0, last));
    if start > end || start > last {
        return Err(format!("the animation has frames 0-{last}"));
    }
    let progress = Arc::new(Progress::default());
    let shown = progress.clone();
    let (over, waits) = std::sync::mpsc::channel::<()>();
    let teller = std::thread::spawn(move || {
        let mut warned = false;
        while waits.recv_timeout(std::time::Duration::from_millis(500)) == Err(std::sync::mpsc::RecvTimeoutError::Timeout) {
            if let Some(w) = shown.warning().filter(|_| !warned) {
                eprintln!("\nnote: {w}");
                warned = true;
            }
            eprint!("\rframe {} / {}", shown.done.load(Relaxed), shown.total.load(Relaxed));
        }
    });
    let began = std::time::Instant::now();
    let keep = Keep { folder: kept::folder(source.unwrap_or(&output)), note: note.into() };
    let message = export::run(gpu, &Job { project, format, path: output, start, end: end.min(last), replace: export::Replace::Any, keep: Some(keep) }, &progress);
    drop(over);
    let _ = teller.join();
    eprintln!();
    println!("{} in {:.1} s", message?, began.elapsed().as_secs_f32());
    Ok(())
}
