//! The Random tab, and the controls of petals, falling pieces and orbits.

use super::{App, look, style::*, thumbs::miniature};
use crate::flower::{self, Colours};
use crate::project::*;
use crate::timeline;
use crate::worlds::{Mirrors, Order, Trails, World};
use eframe::egui::*;

const OFFERED: usize = 8;

#[derive(Default)]
pub struct Garden {
    order: Order,
    /// Seeds shown to choose from.
    offered: Vec<u64>,
    /// What was made last.
    current: Option<(World, u64)>,
    typed: String,
}

/// One of them for a small picture.
fn portrait(order: Order, seed: u64) -> Project {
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

impl App {
    fn grow_random(&mut self, seed: u64) {
        let order = self.garden.order;
        self.garden.current = Some((order.world, seed));
        let v = &self.settings.view;
        let picture = (v.render_width as u32, v.render_height as u32);
        self.begin(order.make(seed, Some(picture)));
        // Never seen before, so it is worth asking about.
        self.saved = None;
        self.play();
    }

    pub(super) fn random_tab(&mut self, ui: &mut Ui) {
        let order = &mut self.garden.order;
        let mut changed = choice(ui, &mut order.world, &World::ALL);
        ui.add_space(2.0);
        let world = order.world;
        let (action, noun) = match world {
            World::Flower => ("Bloom a new flower", "flower"),
            World::Kaleidoscope => ("Shake up a new kaleidoscope", "kaleidoscope"),
            World::Planets => ("Make new planets", "planetarium"),
        };
        let button = Button::new(RichText::new(action).size(15.0).strong().color(look().on_accent)).fill(look().accent);
        if ui.add_sized([ui.available_width(), 38.0], button).on_hover_text("Every press makes one that has never existed. Undo brings yours back.").clicked() {
            self.grow_random(flower::new_seed());
        }

        let order = &mut self.garden.order;
        heading(ui, "Colours");
        changed |= choice(ui, &mut order.colours, &Colours::ALL);
        match world {
            World::Flower => {
                ui.checkbox(&mut order.closes, "Close again at the end").on_hover_text("The animation then repeats without a jump");
            }
            World::Kaleidoscope => {
                heading(ui, "Mirrors");
                changed |= choice(ui, &mut order.mirrors, &Mirrors::ALL);
                note(ui, "Beads, strings, bands and Mobius strips fall between mirrors. With every turn they land in a new pattern.");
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
        }
        if changed {
            // Also while the animation plays, when pictures otherwise wait.
            self.thumbs.outdate("random");
        }

        heading(ui, "Or pick one of these");
        if self.garden.offered.is_empty() {
            self.garden.offered = (0..OFFERED).map(|_| flower::new_seed()).collect();
        }
        let order = Order { closes: false, ..self.garden.order };
        let sig = order.world as u64 | (order.colours as u64) << 4 | (order.mirrors as u64) << 8 | (order.trails as u64) << 12;
        grid(ui, 2, 0.72, OFFERED, |ui, size, i| {
            let seed = self.garden.offered[i];
            let chosen = self.garden.current == Some((world, seed));
            if self.scene_tile(ui, size, &format!("random{i}"), &flower::code(seed)[..4], chosen, seed ^ sig, "", || portrait(order, seed)) {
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
        } else {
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
