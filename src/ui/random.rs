//! The Random tab, and the controls of petals, falling pieces and orbits.

use super::{App, look, style::*, thumbs::{miniature, signature}};
use crate::flower::{self, Colours};
use crate::guest::Guest;
use crate::project::{Shape, *};
use crate::timeline;
use crate::worlds::{Mirrors, Order, Pieces, Thing, Trails, World};
use eframe::egui::*;

const OFFERED: usize = 8;

#[derive(Default)]
pub struct Garden {
    /// Put what is made into the scene, as one object.
    inside: bool,
    order: Order,
    /// Seeds shown to choose from.
    offered: Vec<u64>,
    /// What was made last.
    current: Option<(World, u64)>,
    typed: String,
}

/// One of them for a small picture.
fn portrait(order: &Order, seed: u64) -> Project {
    let (mut p, frame) = order.portrait(seed);
    let mut pose = timeline::pose_at(&p, frame);
    // Framed for a wide picture; these are narrower.
    pose.camera.distance *= 1.12;
    p.hold(&pose);
    let (camera, view, lights) = (pose.camera, p.view.clone(), p.material.lights.clone());
    let mut p = miniature(p);
    p.shapes_mut().filter(|s| s.kind == ShapeKind::Petal).for_each(|s| s.faces = 220.0);
    p.camera = camera;
    p.material.lights = lights;
    p.view = View { background_color: view.background_color, background_top: view.background_top, background_gradient: true, ..p.view };
    p
}

/// A row of choices. Returns true when another one was picked.
fn choice<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, all: &[(T, &str)]) -> bool {
    let before = *value;
    ui.horizontal_wrapped(|ui| all.iter().for_each(|(v, name)| drop(ui.selectable_value(value, *v, *name))));
    *value != before
}

/// What falls in a kaleidoscope, each to tick. Returns true when that changed.
/// All may go if there is something else inside.
fn pieces(ui: &mut Ui, now: &mut Pieces, others: bool) -> bool {
    let before = *now;
    let inside = now.names().len();
    let title = if *now == Pieces::default() { "Pieces inside: all".into() } else { format!("Pieces inside: {inside} of {}", Pieces::ALL.len()) };
    ui.add_space(4.0);
    CollapsingHeader::new(RichText::new(title).strong()).id_salt("pieces").show(ui, |ui| {
        ui.columns_const(|columns: &mut [Ui; 2]| {
            for (i, name) in Pieces::ALL.iter().enumerate() {
                let ui = &mut columns[i % 2];
                let mut on = now.has(i);
                let last = on && inside == 1 && !others;
                let r = ui.add_enabled(!last, Checkbox::new(&mut on, *name)).on_hover_text("Right-click for this one only").on_disabled_hover_text("Something has to be inside");
                if r.changed() {
                    now.set(i, on);
                }
                if r.secondary_clicked() {
                    *now = Pieces::only(i);
                }
            }
        });
        ui.horizontal(|ui| {
            if *now != Pieces::default() && ui.button("All of them").clicked() {
                *now = Pieces::default();
            }
            if others && inside > 0 && ui.button("None of them").on_hover_text("Only your own words and objects").clicked() {
                (0..Pieces::ALL.len()).for_each(|i| now.set(i, false));
            }
        });
        note(ui, "Up to seven ticked are all inside. Of more, chance takes a few each time.");
    });
    *now != before
}

impl App {
    /// Everything inside a kaleidoscope: pieces, words and objects of the scene.
    /// Returns true when pictures of it have to be drawn again.
    fn inside(&mut self, ui: &mut Ui, order: &mut Order, host: Option<usize>) -> bool {
        let own = order.own() > 0;
        let mut changed = pieces(ui, &mut order.pieces, own);
        heading(ui, "Your words inside");
        let field = ui.add(TextEdit::singleline(&mut order.words).hint_text("Hope, 2027").desired_width(f32::INFINITY)).on_hover_text("They tumble with the other pieces. Put commas between them.");
        changed |= field.lost_focus();
        heading(ui, "Your objects inside");
        let mut gone = None;
        ui.horizontal_wrapped(|ui| {
            for (i, t) in order.things.iter().enumerate() {
                if ui.button(format!("{}  x", t.name)).on_hover_text("Take it out again").clicked() {
                    gone = Some(i);
                }
            }
            let room = order.own() < Order::OWN;
            ui.add_enabled_ui(room, |ui| {
                ui.menu_button("+ From this scene", |ui| {
                    // While a tab is open, the edited object is in the place of the first.
                    self.project.swap_with_main(host.unwrap_or(0));
                    let usual: Vec<usize> = self.project.listed().filter(|n| !self.project.is_guest(*n)).collect();
                    if usual.is_empty() {
                        ui.label("There is no other object in this scene.");
                    }
                    for n in usual {
                        if ui.button(self.object_name(n)).clicked() {
                            order.things.push(self.thing(n));
                            changed = true;
                        }
                    }
                    self.project.swap_with_main(host.unwrap_or(0));
                })
                .response
                .on_hover_text("A copy of an object tumbles inside: its form and colours, without its pattern and moves")
                .on_disabled_hover_text(format!("There is room for {} words and objects", Order::OWN));
            });
        });
        if let Some(i) = gone {
            order.things.remove(i);
            changed = true;
        }
        if order.own() == 0 && order.pieces.names().is_empty() {
            order.pieces = Pieces::default();
            changed = true;
        }
        changed
    }

    /// A copy of an object as it looks at the start.
    fn thing(&self, n: usize) -> Thing {
        let m = &self.project.material;
        let own = n.checked_sub(1).map(|i| &self.project.objects[i]).filter(|o| o.own_colors).map(|o| o.colors);
        let shared = if m.gradient_enabled { [m.gradient_left, m.gradient_mid, m.gradient_right] } else { [m.color; 3] };
        Thing { name: self.object_name(n), shape: self.project.shape_of(n).clone(), colors: own.unwrap_or(shared) }
    }

    fn grow_random(&mut self, seed: u64) {
        let order = self.garden.order.clone();
        if self.garden.inside {
            if self.project.objects.len() < MAX_OBJECTS {
                self.add_guest(None, Guest::new(order, seed));
            } else {
                self.say(format!("A scene holds up to {} objects.", MAX_OBJECTS + 1), true);
            }
            return;
        }
        self.garden.current = Some((order.world, seed));
        let v = &self.settings.view;
        let picture = (v.render_width as u32, v.render_height as u32);
        self.begin(order.make(seed, Some(picture)));
        // Never seen before, so it is worth asking about.
        self.saved = None;
        self.play();
    }

    /// Let a guest stand in the scene, or grow on an object.
    pub(super) fn add_guest(&mut self, on: Option<usize>, guest: Guest) {
        const SIZE: f32 = 5.0;
        let alone = self.project.listed().filter(|n| self.project.parent_of(*n).is_none()).count();
        let shape = Shape { guest: Some(guest), size_x: SIZE, size_y: SIZE, size_z: SIZE, ..Shape::default() };
        let n = self.project.add_object(match on {
            // It looks up by itself, and outwards on another.
            Some(_) => Object { parent: on, shape, turn: [0.0, 90.0, 0.0], ..Object::default() },
            None => Object { parent: None, shape, size: 1.0, position: [6.0 * alone as f32, 0.0, 0.0], ..Object::default() },
        });
        self.choose_new(n);
        // It begins when it comes in.
        let comes = self.project.stay_of(self.object).0.map_or(0.0, |i| timeline::segment_start(&self.project, i) as f32 / self.project.animation.fps);
        if let Some(g) = &mut self.project.shape_mut(self.object).guest {
            g.start = comes;
        }
        if let Some(hint) = self.project.shape_of(self.object).guest.as_ref().and_then(|g| self.too_short(g)) {
            self.say(hint, false);
        }
    }

    /// What to say when the scene is over before a guest has grown.
    fn too_short(&self, g: &Guest) -> Option<String> {
        let (done, lasts) = (g.done()?, timeline::total_frames(&self.project) as f32 / self.project.animation.fps);
        (done > lasts + 0.5).then(|| format!("It needs {done:.0} seconds to grow, but this scene lasts {lasts:.0}. Make a move longer, or raise its speed in the Shape tab."))
    }

    /// The Shape tab of an object that is a guest.
    pub(super) fn guest_controls(&mut self, ui: &mut Ui, mut g: Guest) {
        let wide = ui.available_width();
        let world = g.order.world;
        if choice(ui, &mut g.order.world, &World::ALL) {
            g.again = Guest::new(g.order.clone(), g.code).again;
        }
        ui.add_space(2.0);
        let another = Button::new(RichText::new("Another one").strong().color(look().on_accent)).fill(look().accent);
        if ui.add_sized([wide, 30.0], another).on_hover_text("One that has never existed, in the same place and with the same moves").clicked() {
            g.code = flower::new_seed();
        }
        heading(ui, "Colours");
        choice(ui, &mut g.order.colours, &Colours::ALL);
        match world {
            World::Flower => {
                if ui.checkbox(&mut g.order.closes, "Close again at the end").changed() {
                    g.again = g.order.closes;
                }
            }
            World::Kaleidoscope => {
                heading(ui, "Mirrors");
                choice(ui, &mut g.order.mirrors, &Mirrors::ALL);
                self.inside(ui, &mut g.order, Some(self.object));
            }
            World::Planets => {
                heading(ui, "Trails");
                choice(ui, &mut g.order.trails, &Trails::ALL);
            }
            _ => {}
        }
        heading(ui, "Its own animation");
        slider(ui, "Begins at", &mut g.start, 0.0..=30.0, 0.0, " s", "Second of the scene at which it begins to open, fall or travel. Until then it waits.");
        slider(ui, "Speed", &mut g.speed, 0.0..=4.0, 1.0, "x", "1 is as fast as in a scene of its own, 0 holds it still");
        ui.checkbox(&mut g.again, "Again and again").on_hover_text("Begins anew when it is over. Otherwise it stays as it is at the end.");
        if let Some(hint) = self.too_short(&g) {
            note(ui, &hint);
        }
        heading(ui, "Code");
        ui.horizontal(|ui| {
            let code = flower::code(g.code);
            ui.label(RichText::new(&code).monospace());
            if ui.button("Copy").clicked() {
                ui.ctx().copy_text(code);
                self.say("Code copied", false);
            }
        });
        heading(ui, "Proportions");
        let s = &mut self.project.shape;
        s.guest = Some(g);
        let mut size = s.size_x.max(s.size_y).max(s.size_z);
        let before = size;
        if slider(ui, "Size", &mut size, 0.5..=20.0, 5.0, "", "Width of the whole") {
            let k = (size / before).clamp(0.01, 100.0);
            [&mut s.size_x, &mut s.size_y, &mut s.size_z].into_iter().for_each(|v| *v *= k);
        }
        ui.add_space(6.0);
        if ui.add_sized([wide, 26.0], Button::new("Use an ordinary shape instead")).on_hover_text("Its place, pattern and moves stay").clicked() {
            (s.guest, s.size_x, s.size_y, s.size_z) = (None, 2.0, 2.0, 2.0);
        }
        note(ui, "It counts as one object: patterns, symmetry, paths, entries and exits take all of it along. The light and the backdrop are those of the scene.");
    }

    pub(super) fn random_tab(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.garden.inside, false, "As a new scene").on_hover_text("It replaces the scene and brings its own light, backdrop and camera");
            ui.selectable_value(&mut self.garden.inside, true, "Into this scene").on_hover_text("It joins the scene as one object, next to what is already there");
        });
        let order = &mut self.garden.order;
        let mut changed = choice(ui, &mut order.world, &World::ALL);
        ui.add_space(2.0);
        let world = order.world;
        let (action, noun, about) = world.words();
        let button = Button::new(RichText::new(action).size(15.0).strong().color(look().on_accent)).fill(look().accent);
        if ui.add_sized([ui.available_width(), 38.0], button).on_hover_text(if self.garden.inside { "Every press adds one that has never existed" } else { "Every press makes one that has never existed. Undo brings yours back." }).clicked() {
            self.grow_random(flower::new_seed());
        }

        // Put back below, as the scene is asked for what could go inside.
        let mut order = std::mem::take(&mut self.garden.order);
        heading(ui, "Colours");
        changed |= choice(ui, &mut order.colours, &Colours::ALL);
        match world {
            World::Flower => {
                ui.checkbox(&mut order.closes, "Close again at the end").on_hover_text("The animation then repeats without a jump");
            }
            World::Kaleidoscope => {
                heading(ui, "Mirrors");
                changed |= choice(ui, &mut order.mirrors, &Mirrors::ALL);
                changed |= self.inside(ui, &mut order, None);
                note(ui, about);
            }
            World::Planets => {
                heading(ui, "Trails");
                changed |= choice(ui, &mut order.trails, &Trails::ALL);
                note(ui, match order.trails {
                    Trails::None => "Only the suns, planets and moons.",
                    Trails::Tails => "A short tail behind everything that moves. Repeats without a jump.",
                    Trails::Spirograph => "Every path stays, until the moons have drawn a spirograph.",
                    Trails::Strings => "Threads stretched between two neighbours, again and again.",
                });
            }
            _ => note(ui, about),
        }
        self.garden.order = order;
        if changed {
            // Also while the animation plays, when pictures otherwise wait.
            self.thumbs.outdate("random");
        }

        heading(ui, "Or pick one of these");
        if self.garden.offered.is_empty() {
            self.garden.offered = (0..OFFERED).map(|_| flower::new_seed()).collect();
        }
        let order = Order { closes: false, ..self.garden.order.clone() };
        let sig = signature(&order);
        grid(ui, 2, 0.72, OFFERED, |ui, size, i| {
            let seed = self.garden.offered[i];
            let chosen = self.garden.current == Some((world, seed));
            if self.scene_tile(ui, size, &format!("random{i}"), &flower::code(seed)[..4], chosen, seed ^ sig, "", || portrait(&order, seed)) {
                self.grow_random(seed);
            }
        });
        if ui.add_sized([ui.available_width(), 28.0], Button::new("Show others")).clicked() {
            self.garden.offered.clear();
            self.thumbs.outdate("random");
        }

        heading(ui, "Code");
        note(ui, &format!("Every {noun} has a code. The same code and choices make the same one again."));
        if let Some((_, seed)) = self.garden.current.filter(|c| c.0 == world) {
            ui.horizontal(|ui| {
                let code = flower::code(seed);
                ui.label(RichText::new(&code).monospace());
                if ui.button("Copy").clicked() {
                    ui.ctx().copy_text(code);
                    self.say("Code copied", false);
                }
            });
        }
        ui.horizontal(|ui| {
            let field = ui.add(TextEdit::singleline(&mut self.garden.typed).hint_text("1A2B-3C4D-5E6F7").desired_width(170.0));
            let entered = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            let seed = flower::seed(&self.garden.typed);
            let clicked = ui.add_enabled(seed.is_some(), Button::new("Make it")).clicked();
            match seed {
                Some(seed) if clicked || entered => self.grow_random(seed),
                None if entered => self.say("That is not a code. It has 13 letters and digits.", true),
                _ => {}
            }
        });
    }

    /// For the structures that move by themselves.
    pub(super) fn chance_controls(&mut self, ui: &mut Ui) {
        let orbits = self.project.shape.structure == StructureKind::Orbits;
        let c = &mut self.project.shape.chance;
        if ui.add_sized([ui.available_width(), 28.0], Button::new(if orbits { "Other orbits" } else { "Other pieces" })).on_hover_text("Roll the dice again, for all objects that belong together").clicked() {
            c.seed = (flower::new_seed() >> 32) as u32;
        }
        slider(ui, "Size", &mut c.size, 0.2..=4.0, 1.0, "x", "Size of the pieces or planets, or width of the trails");
        if orbits {
            heading(ui, "This object shows");
            ui.horizontal_wrapped(|ui| {
                for part in OrbitPart::ALL {
                    ui.selectable_value(&mut c.part, *part, part.label());
                }
            });
            if matches!(c.part, OrbitPart::Paths | OrbitPart::MoonPaths | OrbitPart::Strings) {
                slider(ui, "Trail", &mut c.trail, 1.0..=360.0, 60.0, "°", "How much of the way stays visible. 360° is all of it.");
                ui.checkbox(&mut c.fades, "Thin out behind").on_hover_text("Otherwise the trail is drawn from the start of the animation");
            }
        } else if self.project.shape.structure == StructureKind::Falling {
            let mut shares = c.shares as f32;
            if slider_with(ui, "Kinds", &mut shares, 1.0, "How many objects share the pieces. This object is one of them.", |v| Slider::new(v, 1.0..=12.0).integer()) {
                c.shares = shares as i32;
                c.share = c.share.min(c.shares - 1);
            }
            if c.shares > 1 {
                let mut share = (c.share + 1) as f32;
                let most = c.shares as f32;
                if slider_with(ui, "This is kind", &mut share, 1.0, "Give every object another number", |v| Slider::new(v, 1.0..=most).integer()) {
                    c.share = share as i32 - 1;
                }
            }
        }
        slider(ui, "Shine", &mut self.project.shape.shine, 0.0..=4.0, 0.0, "", "Light of its own, for suns and lamps");
    }

    pub(super) fn petal_controls(&mut self, ui: &mut Ui) {
        let p = &mut self.project.shape.petal;
        let d = Petal::default();
        heading(ui, "Petal");
        slider(ui, "Tip", &mut p.tip, -1.0..=1.0, d.tip, "", "From notched like a heart, through round, to pointed");
        slider(ui, "Widest at", &mut p.widest, 0.15..=0.9, d.widest, "", "Near the foot or near the tip");
        slider(ui, "Foot", &mut p.foot, 0.0..=1.0, d.foot, "", "Width where it is attached");
        slider(ui, "Cup", &mut p.cup, -1.5..=1.5, d.cup, "", "Raise the sides into a spoon, or droop them");
        slider(ui, "Curl", &mut p.curl, -270.0..=270.0, d.curl, "°", "Bend from foot to tip, inwards or outwards");
        slider(ui, "Ruffle", &mut p.ruffle, 0.0..=1.0, d.ruffle, "", "Waves along the rim");
        if p.ruffle > 0.0 {
            slider(ui, "Waves", &mut p.waves, 1.0..=16.0, d.waves, "", "How many waves");
        }
        slider(ui, "Thickness", &mut p.thickness, 0.002..=0.3, d.thickness, "", "Compared with the length");
        heading(ui, "Markings");
        ui.horizontal_wrapped(|ui| {
            for m in Markings::ALL {
                ui.selectable_value(&mut p.markings, *m, m.label());
            }
        });
        if p.markings != Markings::Plain {
            color(ui, "Second colour", &mut p.marking_color);
            slider(ui, "Amount", &mut p.marking_size, 0.0..=1.0, d.marking_size, "", "How much of the petal it takes");
        }
    }
}
