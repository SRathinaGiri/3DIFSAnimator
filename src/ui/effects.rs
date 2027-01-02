//! Everything about the lasting effects of an object: trail, wave, magnet, path
//! and surface. The tabs on the left set how it begins, the panel of a move what
//! changes from there on.

use super::objects::{magnet_picture, trail_picture};
use super::panels::surface_picture;
use super::{App, style::*};
use crate::ifs::{has_order, path_space};
use crate::magnet::reaches;
use crate::presets;
use crate::project::*;
use crate::timeline::{self, Pose};
use eframe::egui::*;

/// What the copies of the chosen object leave behind.
pub(super) fn trail(ui: &mut Ui, tail: &mut Tail, material: &mut Material, guest: bool) {
    let mut chosen = None;
    let now = tail.style;
    let about = [
        "Leaves nothing behind",
        "A glowing tail behind every copy, thinning out like a comet's",
        "Draws the way of every copy from the start and keeps it",
        "Threads from copy to copy, drawn again and again as they move. A single copy is tied to what it grows on.",
        "Fainter and smaller pictures of itself, where it was before",
    ];
    // A guest has no echoes, which come last.
    grid(ui, 5, 0.6, TailStyle::ALL.len() - guest as usize, |ui, size, i| {
        let style = TailStyle::ALL[i];
        let r = tile(ui, size, style.label(), now == style, |p, r, hover| {
            let color = if hover || now == style { look().accent } else { look().dim };
            trail_picture(p, r, style, color);
        });
        if r.on_hover_text(about[i]).clicked() {
            chosen = Some(style);
        }
    });
    if let Some(style) = chosen {
        // Tails are made to glow.
        if now == TailStyle::None && style != TailStyle::None && material.glow == 0.0 {
            material.glow = 0.5;
        }
        tail.style = style;
    }
    if tail.style == TailStyle::None {
        return;
    }
    let d = Tail::default();
    if tail.style != TailStyle::Path {
        slider_with(ui, "Length", &mut tail.seconds, d.seconds, "How many seconds back it reaches", |v| {
            Slider::new(v, 0.05..=10.0).logarithmic(true).suffix(" s").max_decimals(2).clamping(SliderClamping::Never)
        });
    }
    let echoes = tail.style == TailStyle::Echoes;
    slider(ui, if echoes { "Size" } else { "Width" }, &mut tail.width, 0.1..=if echoes { 2.0 } else { 6.0 }, d.width, "x", "Compared with the usual");
    if !echoes {
        slider(ui, "Shine", &mut tail.shine, 0.0..=4.0, d.shine, "", "Light of its own");
    }
    slider(ui, "Lights up", &mut tail.light, 0.0..=4.0, d.light, "", "How much it lights the forms and the ground near it, in its own colour");
    let gives = tail.light > 0.0;
    ui.checkbox(&mut tail.rainbow, "Colours run along it").on_hover_text("Otherwise it has the colour of the copy that draws it");
    slider(ui, "Glow", &mut material.glow, 0.0..=2.0, 0.0, "", "Light bleeding out of bright areas, in the whole scene. The same as under Material.");
    if gives {
        let m = material;
        if ui.button("Make it night").on_hover_text("Turns the lamps down, so that the light of the trails shows").clicked() {
            presets::night(m);
        }
        if (m.hollow || m.additive || m.alpha < 99.5) && m.ground.seen != GroundLook::Stage {
            note(ui, "Only solid forms and a Stage catch this light. Choose Solid in Material, or a Stage under Light.");
        }
    }
    note(ui, "It shows behind whatever moves: press Play. Hide the object to see its trail alone.");
}

/// Whether the copies of the chosen object move one after another.
pub(super) fn wave(ui: &mut Ui, wave: &mut Wave) {
    let about = [
        "All copies move at the same time",
        "Each copy starts its move a little after the one before",
        "The last copy leads and the first one follows",
        "Starts in the middle and runs to both ends",
        "The copies start in no order, like leaves in the wind",
    ];
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        for (order, about) in WaveOrder::ALL.iter().zip(about) {
            ui.selectable_value(&mut wave.order, *order, order.label()).on_hover_text(about);
        }
    });
    if wave.order == WaveOrder::None {
        return;
    }
    let d = Wave::default();
    if wave.flows {
        slider(ui, "Behind", &mut wave.seconds, 0.0..=5.0, d.seconds, " s", "How far the last copy is behind the first");
    } else {
        slider(ui, "Spread", &mut wave.spread, 0.0..=0.95, d.spread, "", "How late the last copy starts in every move. All arrive together at its end.");
    }
    ui.checkbox(&mut wave.flows, "Flows on from move to move")
        .on_hover_text("Off: all copies arrive by the end of every move, so your poses stay as they are.\nOn: the wave never stops, and later copies are still on their way when the animation ends. Best in a seamless loop.");
}

/// What the chosen object does to the copies of others.
pub(super) fn magnet(ui: &mut Ui, m: &mut Magnet) {
    let now = m.does;
    let about = [
        "Leaves the others alone",
        "Copies of other objects come to it and gather on its surface",
        "Copies of other objects make room for it",
        "Copies of other objects are swept around it",
        "Copies of other objects turn towards it, like flowers to the sun",
        "Copies of other objects grow near it, as under a magnifying glass",
    ];
    let mut chosen = None;
    grid(ui, 3, 0.62, Force::ALL.len(), |ui, size, i| {
        let does = Force::ALL[i];
        let r = tile(ui, size, does.label(), now == does, |p, r, hover| {
            magnet_picture(p, r, does, if hover || now == does { look().accent } else { look().dim });
        });
        if r.on_hover_text(about[i]).clicked() {
            chosen = Some(does);
        }
    });
    if let Some(does) = chosen {
        m.does = does;
    }
    if m.does == Force::None {
        return;
    }
    let d = Magnet::default();
    let (least, less) = match m.does {
        Force::Swirl => (-1.0, "Below 0 it turns the other way round"),
        Force::Face => (-1.0, "Below 0 they turn away from it"),
        Force::Swell => (-1.0, "Below 0 they shrink near it"),
        _ => (0.0, "1 is all the way"),
    };
    slider(ui, "Strength", &mut m.strength, least..=1.0, d.strength, "", less);
    slider(ui, "Reach", &mut m.reach, 0.2..=30.0, d.reach, "", "How far from its surface it is felt. The ring in the 3D view shows it.");

}

/// Mirror or glass.
pub(super) fn surface(ui: &mut Ui, s: &mut Surface, material: &mut Material) {
    let now = *s;
    let about = ["As the finish of the scene says", "Shows everything around it, also what is behind you", "Clear, and bends the light of everything behind it"];
    let mut chosen = None;
    grid(ui, 3, 0.62, Look::ALL.len(), |ui, size, i| {
        let kind = Look::ALL[i];
        let r = tile(ui, size, kind.label(), now.look == kind, |p, r, hover| surface_picture(p, r, kind, if hover || now.look == kind { look().accent } else { look().dim }));
        if r.on_hover_text(about[i]).clicked() {
            chosen = Some(kind);
        }
    });
    if let Some(kind) = chosen {
        s.look = kind;
        if kind != Look::Plain && material.hollow {
            // Lines have no surface.
            let m = &mut *material;
            (m.hollow, m.alpha, m.preset) = (false, 100.0, "Custom".into());
        }
    }
    let hollow = material.hollow;
    if s.look == Look::Plain {
        return;
    }
    let d = Surface::default();
    if s.look == Look::Mirror {
        slider(ui, "Mirror", &mut s.clear, 0.0..=1.0, d.clear, "", "How much of the light comes back. Below 1 some of its own colour stays.");
    } else {
        slider(ui, "Clearness", &mut s.clear, 0.0..=1.0, d.clear, "", "Lower values are milky, like opal");
    }
    slider(ui, "Tint", &mut s.tint, 0.0..=1.0, d.tint, "", "How strongly its own colour dyes what you see in it");
    if s.look == Look::Glass {
        slider(ui, "Bending", &mut s.bend, 1.0..=2.5, d.bend, "", "1 is air, 1.33 water, 1.5 glass and 2.4 diamond");
        slider(ui, "Rainbow", &mut s.rainbow, 0.0..=1.0, d.rainbow, "", "Splits light into its colours, like a cut gem. Takes three times as long.");
    }
    slider(ui, "Studio", &mut material.surroundings, 0.0..=2.0, Material::default().surroundings, "", "Lamps around the scene that only mirrors and glass can see. For all objects.");
    if hollow {
        note(ui, "Only solid forms can be mirrors or glass. Choose Solid in the Material tab.");
    }
}

/// The ready-made curves. Gives the points of one that was picked.
fn curves(ui: &mut Ui, reach: f32) -> Option<(Vec<[f32; 3]>, bool)> {
    let mut chosen = None;
    grid(ui, 4, 0.8, PathCurve::ALL.len(), |ui, size, i| {
        let kind = PathCurve::ALL[i];
        let picture = |p: &Painter, r: Rect, hover: bool| {
            let (points, closed) = crate::path::curve(kind, r.height() * if matches!(kind, PathCurve::Loop | PathCurve::Wave) { 0.36 } else { 0.4 });
            let line: Vec<Pos2> = crate::path::line(&points, closed)
                .into_iter()
                .map(|q| {
                    // Seen from a little above, or from the side.
                    let q = if matches!(kind, PathCurve::Loop | PathCurve::Heart | PathCurve::Wave) { q } else { glam::vec3(q.x, q.y, q.y * 0.8 + q.z * 0.6) };
                    let low = if kind == PathCurve::Loop { r.height() * 0.18 } else { 0.0 };
                    r.center() + vec2(q.x, low - q.z)
                })
                .collect();
            p.add(eframe::egui::Shape::line(line, Stroke::new(1.8, if hover { look().accent } else { look().dim })));
        };
        if tile(ui, size, "", false, picture).on_hover_text(kind.label()).clicked() {
            chosen = Some(crate::path::curve(kind, reach));
        }
    });
    chosen
}

/// How an object goes along a path, and the shape of that.
fn route(ui: &mut Ui, path: &mut Route, mark: &mut usize) {
    let point = *mark;
    ui.horizontal(|ui| {
        let about = ["The whole object flies along", "Copies grow along it like leaves on a vine", "The copies follow each other, like a snake or a train"];
        for (way, about) in PathWay::ALL.iter().zip(about) {
            ui.selectable_value(&mut path.by, *way, way.label()).on_hover_text(about);
        }
    });
    ui.horizontal(|ui| {
        let about = ["Turn into every bend and stay upright", "Point along the path, like beads on a string", "Never turn"];
        for (face, about) in PathFace::ALL.iter().zip(about) {
            ui.selectable_value(&mut path.face, *face, face.label()).on_hover_text(about);
        }
    });
    if path.by == PathWay::Parade {
        slider(ui, "Spacing", &mut path.gap, 0.002..=0.2, Route::default().gap, "", "Part of the path between one copy and the next");
    }
    let far = path.points.iter().flatten().fold(0f32, |a, b| a.max(b.abs())).max(1e-3);
    let mut size = far;
    if slider(ui, "Reach", &mut size, 0.2..=60.0, far, "", "Size of the whole path") {
        path.points.iter_mut().flatten().for_each(|v| *v *= size.max(0.05) / far);
    }
    ui.checkbox(&mut path.closed, "Closed").on_hover_text("Leads back to its start, for as many rounds as you like");
    ui.horizontal(|ui| {
        if ui.add_enabled(path.points.len() < 200, Button::new("Add point")).on_hover_text("After the marked point").clicked() {
            let i = point.min(path.points.len() - 1);
            let a = glam::Vec3::from(path.points[i]);
            let new = match path.points.get(i + 1) {
                Some(b) => (a + glam::Vec3::from(*b)) * 0.5,
                None if path.closed => (a + glam::Vec3::from(path.points[0])) * 0.5,
                None => a + (a - glam::Vec3::from(path.points[i - 1])) * 0.6,
            };
            path.points.insert(i + 1, new.to_array());
            *mark = i + 1;
        }
        if ui.add_enabled(path.points.len() > 2, Button::new("Remove point")).clicked() {
            path.points.remove(point.min(path.points.len() - 1));
            *mark = point.saturating_sub(1);
        }
    });
}

fn as_before(ui: &mut Ui) -> bool {
    ui.button("As before").on_hover_text("Go on as in the moves before this one").clicked()
}

/// How the copies of an object are made.
struct Makeup {
    pattern: Pattern,
    fractal: Fractal,
    symmetry: Symmetry,
    bend: Bend,
}

impl App {
    /// A few words in the tabs if moves change what is set there.
    pub(super) fn changes_later(&self, ui: &mut Ui, says: impl Fn(&Transform) -> bool) {
        let all: Vec<String> = self.project.steps(self.object).enumerate().filter(|(_, s)| says(s)).map(|(i, _)| (i + 1).to_string()).collect();
        if let Some((last, rest)) = all.split_last() {
            let moves = if rest.is_empty() { format!("Move {last} changes") } else { format!("Moves {} and {last} change", rest.join(", ")) };
            note(ui, &format!("This is how it begins. {moves} it, see Effects on the right."));
        }
    }

    pub(super) fn trail(&mut self, ui: &mut Ui) {
        heading(ui, "Trail");
        let mut now = self.project.shape_of(self.object).tail;
        let guest = self.project.is_guest(self.object);
        trail(ui, &mut now, &mut self.project.material, guest);
        self.project.shape_mut(self.object).tail = now;
        self.changes_later(ui, |s| s.tail.is_some());
    }

    pub(super) fn wave(&mut self, ui: &mut Ui) {
        heading(ui, "Wave");
        let n = self.object;
        wave(ui, &mut self.project.shape_mut(n).wave);
        self.changes_later(ui, |s| s.wave.is_some());
        if self.project.shape_of(n).wave.order == WaveOrder::None {
            return;
        }
        if !has_order(&self.project, n) {
            note(ui, "There is only one copy, so nothing can run through it. Raise Copies under Start.");
        } else if !self.project.waves(n) {
            note(ui, "It runs through what the moves change about this object: select a move and change its Turn, Facing, Move or Scale.");
        }
    }

    pub(super) fn magnet(&mut self, ui: &mut Ui) {
        heading(ui, "Magnet");
        let n = self.object;
        magnet(ui, &mut self.project.shape_mut(n).magnet);
        self.changes_later(ui, |s| s.magnet.is_some());
        if self.project.shape_of(n).magnet.does == Force::None {
            return;
        }
        let p = &self.project;
        let felt = p.listed().any(|o| reaches(p, n, o));
        let mut free = false;
        if !felt {
            note(ui, "Nothing can feel it. It leaves alone what it grows on, what grows on it, and other magnets.");
        }
        if n > 0 && p.parent_of(n).is_some() {
            if felt {
                note(ui, "What it grows on does not feel it.");
            }
            free = ui.button("Let it stand on its own").on_hover_text("Then what it grows on now feels it too").clicked();
        } else if p.shape_of(n).path.points.len() < 2 && self.drawing.is_none() && felt {
            // A magnet is at its best when it passes by.
            if ui.button("Send it around").on_hover_text("Lets it circle through the scene. Any other path is below, under Path.").clicked() {
                let at = if n == 0 { glam::Vec3::ZERO } else { glam::Vec3::from(p.objects[n - 1].position) };
                let (points, closed) = crate::path::curve(PathCurve::Circle, (p.camera.distance * 0.3).clamp(0.5, 100.0));
                let path = &mut self.project.shape_mut(n).path;
                path.points = points.into_iter().map(|q| (glam::Vec3::from(q) - at).to_array()).collect();
                path.closed = closed;
                self.set_off(n, 0);
            }
        }
        if free && let Some(numbers) = self.project.regrow(n, None) {
            self.renumber(&numbers);
            self.refit = true;
            return;
        }
        note(ui, "Hide the object with its eye and an unseen hand does the work. A move can change or end its force, see Effects on the right.");
    }

    /// Draw a path by hand, for the start or for a move.
    fn drawing_choice(&mut self, ui: &mut Ui, index: Option<usize>) {
        ui.horizontal(|ui| {
            let on = self.drawing.is_some() && self.drawing_for == index;
            if ui.selectable_label(on, if on { "Drawing: drag in the 3D view" } else { "Draw your own" }).on_hover_text("Then hold the mouse button and draw in the 3D view. End near the start for a closed path.").clicked() {
                (self.drawing, self.drawing_for) = (if on { None } else { Some(vec![]) }, index);
                if !on {
                    self.show_selection();
                }
            }
        });
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.draw_flat, true, "On the ground").on_hover_text("Draw flat, seen from above");
            ui.selectable_value(&mut self.draw_flat, false, "Facing me").on_hover_text("Draw upright, as on a sheet of glass in front of you");
        });
    }

    pub(super) fn path_controls(&mut self, ui: &mut Ui) {
        heading(ui, "Path");
        let n = self.object;
        let had = self.project.shape_of(n).path.points.len();
        if let Some((points, closed)) = curves(ui, (self.project.camera.distance * 0.32).clamp(0.5, 100.0)) {
            let path = &mut self.project.shape_mut(n).path;
            (path.points, path.closed) = (points, closed);
            self.drawing = None;
        }
        self.drawing_choice(ui, None);
        self.set_off(n, had);
        self.changes_later(ui, |s| s.path.is_some());
        if self.project.shape_of(n).path.points.len() < 2 {
            return;
        }
        route(ui, &mut self.project.shape_mut(n).path, &mut self.bend.0);
        if ui.button("No path").clicked() {
            self.project.shape_mut(n).path = Route::default();
            if self.project.shape_of(n).paths.is_empty() {
                // Nor any travelling.
                self.project.travels_mut(n).for_each(|t| *t = 0.0);
            }
            return;
        }
        note(ui, "Drag the dots in the 3D view to bend it. How far each move travels is on the right, under Along the path.");
    }

    /// One effect in the panel of a move. `now` is what is in force in it, and
    /// `own` whether this move has changed that.
    fn effect(&mut self, ui: &mut Ui, name: &str, now: &str, from: Option<usize>, index: usize, add: impl FnOnce(&mut Self, &mut Ui)) {
        let (own, off) = (from == Some(index), now == "None");
        let since = match from {
            Some(i) if i == index => if off { ", ends here" } else { ", new here" }.to_owned(),
            _ if off => String::new(),
            Some(i) => format!(", from Move {}", i + 1),
            None => ", from the start".to_owned(),
        };
        let color = if own { look().accent } else if off { look().dim } else { look().text };
        let title = RichText::new(format!("{name}: {}{since}", if off { "none" } else { now })).color(color);
        CollapsingHeader::new(title).id_salt(name).show(ui, |ui| add(self, ui));
    }

    /// What the object does from this move on. It stands in for the main form here.
    pub(super) fn effects(&mut self, ui: &mut Ui, index: usize) {
        heading(ui, "Effects");
        note(ui, "Each goes on until a move changes it. Open one to change it from this move on.");
        /// Set what a move says, or nothing if that is what goes on anyway.
        fn settle<T: PartialEq>(ui: &mut Ui, now: T, earlier: T, slot: &mut Option<T>) {
            *slot = (now != earlier).then_some(now);
            if slot.is_some() && as_before(ui) {
                *slot = None;
            }
        }

        let earlier = self.project.said_before(0, index, |t| t.tail, |s| s.tail);
        let from = self.project.last_said(0, index, |t| t.tail).map(|s| s.0);
        let mut now = self.project.step_of(0, index).tail.unwrap_or(earlier);
        self.effect(ui, "Trail", now.style.label(), from, index, |app, ui| {
            let guest = app.project.is_guest(0);
            trail(ui, &mut now, &mut app.project.material, guest);
            settle(ui, now, earlier, &mut app.project.step_mut(0, index).tail);
        });

        let earlier = self.project.said_before(0, index, |t| t.wave, |s| s.wave);
        let from = self.project.last_said(0, index, |t| t.wave).map(|s| s.0);
        let mut now = self.project.step_of(0, index).wave.unwrap_or(earlier);
        let name = if now.order == WaveOrder::None { "None" } else { now.order.label() };
        self.effect(ui, "Wave", name, from, index, |app, ui| {
            wave(ui, &mut now);
            settle(ui, now, earlier, &mut app.project.step_mut(0, index).wave);
        });

        let earlier = self.project.said_before(0, index, |t| t.magnet, |s| s.magnet);
        let from = self.project.last_said(0, index, |t| t.magnet).map(|s| s.0);
        let mut now = self.project.step_of(0, index).magnet.unwrap_or(earlier);
        self.effect(ui, "Magnet", if now.does == Force::None { "None" } else { now.does.label() }, from, index, |app, ui| {
            magnet(ui, &mut now);
            settle(ui, now, earlier, &mut app.project.step_mut(0, index).magnet);
        });
        self.magnet_works(ui, Some(index));

        let earlier = self.project.said_before(0, index, |t| t.surface, |s| s.surface);
        let from = self.project.last_said(0, index, |t| t.surface).map(|s| s.0);
        let mut now = self.project.step_of(0, index).surface.unwrap_or(earlier);
        self.effect(ui, "Surface", if now.look == Look::Plain { "None" } else { now.look.label() }, from, index, |app, ui| {
            surface(ui, &mut now, &mut app.project.material);
            settle(ui, now, earlier, &mut app.project.step_mut(0, index).surface);
        });

        self.makeup(ui, index);

        let from = self.project.last_said(0, index, |t| t.path).map(|s| s.0);
        let on = self.project.path_in(0, Some(index)).map(|(_, r)| r.by.label());
        self.effect(ui, "Path", on.unwrap_or("None"), from, index, |app, ui| app.path_of_move(ui, index));
    }

    /// The pattern, fractal, symmetry and warp from this move on.
    fn makeup(&mut self, ui: &mut Ui, index: usize) {
        let p = &self.project;
        let (before, after) = (p.shape_after(0, index).into_owned(), p.shape_after(0, index + 1).into_owned());
        let state = timeline::state_before(p, index).transform;
        let step = *p.step_of(0, index);
        let said = |what: fn(&Transform) -> bool| p.last_said(0, index, |t| what(t).then_some(())).map(|s| s.0);
        let from = [said(|t| t.pattern.is_some()), said(|t| t.fractal.is_some()), said(|t| t.symmetry.is_some()), said(|t| t.bend.is_some())];
        let was = Makeup { pattern: Pattern::of(&state, before.rule), fractal: Fractal::of(&before), symmetry: Symmetry::of(&before), bend: state.works(&p.shape).bend };
        let now = Makeup { pattern: step.pattern.unwrap_or(was.pattern), fractal: Fractal::of(&after), symmetry: Symmetry::of(&after), bend: step.bend.unwrap_or(was.bend) };

        let pattern = presets::PATTERNS.iter().find(|q| {
            let mut made = Project { transform: now.pattern.onto(&Transform::default()), ..Project::default() };
            (q.apply)(&mut made);
            Pattern::of(&made.transform, made.shape.rule) == now.pattern
        });
        let none = |on: bool, name: &'static str| if on { name } else { "None" };
        self.effect(ui, "Pattern", pattern.map_or("its own", |q| q.name), from[0], index, |app, ui| {
            app.in_move(ui, index, &was, &now, Self::pattern_tab);
            if step.pattern.is_some() && as_before(ui) {
                app.project.step_mut(0, index).pattern = None;
            }
        });
        self.effect(ui, "Fractal", none(now.fractal.structure != StructureKind::None, now.fractal.structure.label()), from[1], index, |app, ui| {
            app.in_move(ui, index, &was, &now, Self::fractal_tab);
            if step.fractal.is_some() && as_before(ui) {
                app.project.step_mut(0, index).fractal = None;
                app.project.tidy_fractals(0);
            }
        });
        self.effect(ui, "Symmetry", none(now.symmetry.fold_mode != FoldMode::None, now.symmetry.fold_mode.label()), from[2], index, |app, ui| {
            app.in_move(ui, index, &was, &now, Self::symmetry_tab);
            if step.symmetry.is_some() && as_before(ui) {
                app.project.step_mut(0, index).symmetry = None;
            }
        });
        self.effect(ui, "Warp", none(now.bend.warp != Warp::None, now.bend.warp.label()), from[3], index, |app, ui| {
            app.in_move(ui, index, &was, &now, Self::warp_tab);
            if step.bend.is_some() && as_before(ui) {
                app.project.step_mut(0, index).bend = None;
            }
        });
        if step.rebuilds() || step.bend.is_some() {
            ui.horizontal(|ui| {
                ui.label("These change");
                let step = self.project.step_mut(0, index);
                let about = ["The old copies shrink away while the new ones grow. A warp straightens out and bends again.", "All of it is there from the beginning of this move"];
                for (way, about) in Change::ALL.iter().zip(about) {
                    ui.selectable_value(&mut step.change, *way, way.label()).on_hover_text(about);
                }
            });
        }
    }

    /// Show the controls of a tab for what is in force in a move, and let the
    /// move keep what differs from before.
    fn in_move(&mut self, ui: &mut Ui, index: usize, was: &Makeup, now: &Makeup, tab: impl FnOnce(&mut Self, &mut Ui)) {
        let kept = (self.project.shape.clone(), self.project.transform);
        let shape = &mut self.project.shape;
        shape.rule = now.pattern.rule;
        now.fractal.onto(shape);
        (shape.fold_mode, shape.fold_count) = (now.symmetry.fold_mode, now.symmetry.fold_count);
        now.bend.onto(shape);
        self.project.transform = Transform { warp: now.bend.strength, ..now.pattern.onto(&kept.1) };
        self.in_move = true;
        tab(self, ui);
        self.in_move = false;
        let (shape, t) = (self.project.shape.clone(), self.project.transform);
        (self.project.shape, self.project.transform) = kept;

        let new = Makeup { pattern: Pattern::of(&t, shape.rule), fractal: Fractal::of(&shape), symmetry: Symmetry::of(&shape), bend: Bend::of(&shape, t.warp) };
        let step = self.project.step_mut(0, index);
        if new.pattern != now.pattern {
            step.pattern = (new.pattern != was.pattern).then_some(new.pattern);
        }
        if new.symmetry != now.symmetry {
            step.symmetry = (new.symmetry != was.symmetry).then_some(new.symmetry);
        }
        if new.bend != now.bend {
            step.bend = (new.bend != was.bend).then_some(new.bend);
        }
        if new.fractal != now.fractal {
            if new.fractal == was.fractal {
                step.fractal = None;
                self.project.tidy_fractals(0);
            } else {
                self.project.set_fractal(0, index, new.fractal);
            }
        }
    }

    fn path_of_move(&mut self, ui: &mut Ui, index: usize) {
        self.bending = true;
        if let Some((points, closed)) = curves(ui, (self.project.camera.distance * 0.32).clamp(0.5, 100.0)) {
            self.drawing = None;
            self.lead(0, index, points, closed);
        }
        self.drawing_choice(ui, Some(index));
        let own = self.project.step_of(0, index).path;
        if let Some(path) = self.project.set_out_on(0, index) {
            route(ui, path, &mut self.bend.0);
            note(ui, "It begins where the object is when this move starts. Drag the dots in the 3D view to bend it.");
        }
        let on = self.project.path_in(0, Some(index)).is_some();
        if on {
            slider(ui, "Travel", &mut self.project.step_mut(0, index).travel, -2.0..=2.0, 0.0, "", "How far it goes during this move. 1 is the whole path, -1 all the way back.");
        }
        ui.horizontal(|ui| {
            if on && ui.button("Leave the path").on_hover_text("It stays where the path has brought it").clicked() {
                let step = self.project.step_mut(0, index);
                (step.path, step.travel) = (Some(0), 0.0);
                self.project.tidy_paths(0);
            }
            if own.is_some() && ui.button("As before").on_hover_text("Go on as in the moves before this one").clicked() {
                let step = self.project.step_mut(0, index);
                (step.path, step.travel) = (None, 0.0);
                self.project.tidy_paths(0);
            }
        });
    }

    /// Give a move a path of its own, or another shape to the one it has.
    pub(super) fn lead(&mut self, n: usize, index: usize, points: Vec<[f32; 3]>, closed: bool) {
        if let Some(path) = self.project.set_out_on(n, index) {
            (path.points, path.closed) = (points, closed);
        } else {
            self.project.set_out(n, index, Route { points, closed, ..Route::default() });
            let travel = &mut self.project.step_mut(n, index).travel;
            if *travel == 0.0 {
                *travel = 1.0;
            }
        }
        self.bend = (0, None);
    }

    /// The path shown in the 3D view, and the move it belongs to.
    pub(super) fn shown_path(&self) -> Option<(Option<usize>, &Route)> {
        self.project.path_in(self.object, self.selected)
    }

    /// The space that path is drawn in.
    pub(super) fn shown_space(&self, pose: &Pose, index: Option<usize>) -> glam::Affine3A {
        path_space(&self.project, pose, self.object, index.is_some())
    }
}
