//! The Text tab: words as objects.

use super::thumbs::{miniature, signature, studio};
use super::{App, style::*};
use crate::letters::{self, Words};
use crate::presets;
use crate::project::{Shape, *};
use eframe::egui::*;

/// How a text is put together.
#[derive(Clone, Copy, PartialEq)]
enum Made {
    Letters,
    Whole,
    Turns,
    Pieces,
    Words,
}

const MADE: [(Made, &str, &str); 5] = [
    (Made::Letters, "Letters", "Every letter is a copy of its own, so waves, magnets, music and coming apart run through the word"),
    (Made::Whole, "One block", "All letters are one solid form that moves and repeats as a whole"),
    (Made::Turns, "Ring", "Every copy shows the next letter: words that run round a ring, up a spiral or along a path"),
    (Made::Pieces, "Of pieces", "Many small shapes write the words. The Shape tab says which"),
    (Made::Words, "Of words", "The words are written with small copies of themselves"),
];

impl Made {
    fn of(s: &Shape) -> Option<Self> {
        match (s.structure, s.kind, s.text.cut) {
            (StructureKind::Writing, ShapeKind::Text, _) => Some(Self::Words),
            (StructureKind::Writing, ..) => Some(Self::Pieces),
            (_, ShapeKind::Text, LetterCut::Letters) => Some(Self::Letters),
            (_, ShapeKind::Text, LetterCut::Whole) => Some(Self::Whole),
            (_, ShapeKind::Text, LetterCut::Turns) => Some(Self::Turns),
            _ => None,
        }
    }

    /// Make the main form this way.
    fn apply(self, p: &mut Project) {
        let before = Self::of(&p.shape);
        let s = &mut p.shape;
        if before.is_none() {
            // A line of text is long, so it needs more room than a ball.
            let size = s.size_x.max(s.size_y).max(s.size_z);
            (s.size_x, s.size_y, s.size_z) = (size * 3.0, size * 3.0, size * 3.0);
            (s.fold_mode, s.warp) = (FoldMode::None, Warp::None);
            p.transform = Transform { iterations: 1.0, ..Transform::default() };
        } else if before == Some(Self::Turns) && self != Self::Turns {
            let size = s.size_x * 4.0;
            (s.size_x, s.size_y, s.size_z) = (size, size, size);
            p.transform = Transform { iterations: 1.0, ..Transform::default() };
        }
        s.guest = None;
        match self {
            Self::Letters | Self::Whole | Self::Turns => {
                (s.kind, s.structure) = (ShapeKind::Text, StructureKind::None);
                s.text.cut = match self {
                    Self::Whole => LetterCut::Whole,
                    Self::Turns => LetterCut::Turns,
                    _ => LetterCut::Letters,
                };
            }
            Self::Pieces => {
                if s.kind == ShapeKind::Text {
                    s.kind = ShapeKind::Sphere;
                }
                (s.structure, s.structure_depth) = (StructureKind::Writing, 6);
            }
            // Edges as small as these would not be seen.
            Self::Words => (s.kind, s.structure, s.structure_depth, s.text.cut, s.text.round) = (ShapeKind::Text, StructureKind::Writing, 4, LetterCut::Whole, 0.0),
        }
        if self == Self::Turns && before != Some(self) {
            // Round once, with a blank between the end and the beginning.
            if !s.text.says.ends_with(' ') {
                s.text.says.push(' ');
            }
            let count = letters::layout(&s.text, Words::new(&s.text.says)).letters.len().max(3) as f32;
            let repeat = (12.0 / count).ceil().max(1.0);
            let copies = count * repeat;
            let size = s.size_x * 0.25;
            (s.size_x, s.size_y, s.size_z) = (size, size, size);
            p.transform = Transform { iterations: copies, rotate_z: 360.0 / copies, add_x: size * 0.8, ..Transform::default() };
        }
    }
}

impl App {
    /// Look at words from where they can be read.
    pub(super) fn face_text(&mut self) {
        self.look = None;
        self.select(None);
        (self.project.camera.azimuth, self.project.camera.elevation) = (-72.0, 10.0);
        self.refit = true;
    }

    /// What a text needs apart from the shape itself, once it becomes one.
    pub(super) fn now_text(&mut self) {
        if self.object == 0 || self.project.objects[self.object - 1].parent.is_none() {
            self.face_text();
        } else {
            // Read from outside.
            self.project.objects[self.object - 1].turn = [0.0, 0.0, 90.0];
        }
    }

    pub(super) fn text_tab(&mut self, ui: &mut Ui) {
        let made = Made::of(&self.project.shape);
        let writes = made.is_some();
        let wide = ui.available_width();
        let says = if writes { &mut self.project.shape.text.says } else { &mut self.words };
        let rows = says.split('\n').count().clamp(1, 5);
        let edit = TextEdit::multiline(says).font(FontId::proportional(20.0)).hint_text("Type your words").desired_rows(rows).char_limit(letters::LONGEST).desired_width(wide);
        let edited = ui.add(edit).on_hover_text("Press Enter for another line").changed();
        if edited && writes {
            self.refit = true;
        }
        ui.add_space(2.0);
        if !writes {
            let full = vec2(wide, 30.0);
            let ready = !self.words.trim().is_empty();
            let room = self.project.objects.len() < MAX_OBJECTS;
            let turn = Button::new(RichText::new("Turn this object into text").strong().color(look().on_accent)).fill(look().accent);
            if ui.add_enabled(ready, turn.min_size(full)).on_hover_text("The object being edited becomes these words. Its colours and moves stay.").clicked() {
                self.project.shape.text.says = self.words.clone();
                Made::Letters.apply(&mut self.project);
                if self.project.material == Material::default() {
                    // Letters are hard to read as wires.
                    presets::apply_material(&mut self.project.material, presets::MATERIALS.iter().find(|m| m.name == "Porcelain").expect("listed"));
                    presets::use_palette(&mut self.project.material, "Sunset");
                }
                self.texted = true;
            }
            if ui.add_enabled(ready && room, Button::new("Add text as a new object").min_size(full)).on_hover_text("The words stand next to what is already there").clicked() {
                self.wants_text = true;
            }
            note(ui, "Words are objects like any other: repeat them, grow things on them, let them come apart, dance, melt or follow a path.");
            return;
        }

        heading(ui, "Made of");
        let mut subject = self.project.clone();
        subject.keyframes = Keyframes::default();
        subject.objects.clear();
        (subject.hide_main, subject.no_main, subject.transform.absent) = (false, false, 0.0);
        let sig = signature(&(&subject.shape.text, &subject.shape.kind));
        grid(ui, 3, 0.72, MADE.len(), |ui, size, i| {
            let (kind, name, about) = MADE[i];
            let make = || {
                let mut p = subject.clone();
                kind.apply(&mut p);
                p.shape.structure_depth = p.shape.structure_depth.min(5);
                studio(&mut p);
                miniature(p)
            };
            if self.scene_tile(ui, size, &format!("made{i}"), name, made == Some(kind), sig, about, make) && made != Some(kind) {
                kind.apply(&mut self.project);
                self.select(None);
                self.refit = true;
            }
        });
        if self.project.shape.structure == StructureKind::Writing {
            let mut depth = self.project.shape.structure_depth as f32;
            if slider_with(ui, "Pieces", &mut depth, 6.0, "How many pieces write the words", |v| Slider::new(v, 1.0..=12.0).integer()) {
                self.project.shape.structure_depth = depth as i32;
            }
            slider(ui, "Spread", &mut self.project.transform.spread, 0.0..=3.0, 1.0, "", "Pull the pieces apart. Can be animated.");
        }

        heading(ui, "Font");
        let sample: String = self.project.shape.text.says.chars().filter(|c| !c.is_whitespace()).take(3).collect();
        let fonts = letters::favourites();
        let now = self.project.shape.text.font.clone();
        let l = self.project.shape.text.clone();
        let sig = signature(&(&sample, l.bold, l.italic));
        grid(ui, 4, 0.6, fonts.len(), |ui, size, i| {
            let font = fonts[i];
            let make = || {
                let mut p = Project::default();
                p.shape = Shape { kind: ShapeKind::Text, text: Lettering { says: sample.clone(), font: font.into(), cut: LetterCut::Whole, ..l.clone() }, ..Shape::default() };
                p.transform = Transform { iterations: 1.0, ..Transform::default() };
                studio(&mut p);
                miniature(p)
            };
            let chosen = now == font || (now.is_empty() && i == 0);
            if self.scene_tile(ui, size, &format!("font{i}"), font.trim_end_matches([' ', 'M', 'S', 'T']).trim_end_matches(" Extra Bold"), chosen, sig, font, make) {
                self.project.shape.text.font = font.into();
            }
        });
        let button = ui.add_sized([wide, 26.0], Button::new(if now.is_empty() { "All fonts...".to_owned() } else { format!("All fonts... ({now})") })).on_hover_text("Every font of this computer");
        Popup::menu(&button).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_width(wide);
            ui.add(TextEdit::singleline(&mut self.font_search).hint_text("Search").desired_width(wide));
            let wanted = self.font_search.to_lowercase();
            let found: Vec<&String> = letters::families().iter().filter(|f| f.to_lowercase().contains(&wanted)).collect();
            ScrollArea::vertical().max_height(300.0).show_rows(ui, 22.0, found.len(), |ui, rows| {
                ui.set_width(wide - 14.0);
                for f in &found[rows] {
                    if ui.selectable_label(now == **f, f.as_str()).clicked() {
                        self.project.shape.text.font = (*f).clone();
                    }
                }
            });
        });
        let l = &mut self.project.shape.text;
        ui.horizontal(|ui| {
            ui.checkbox(&mut l.bold, "Bold");
            ui.checkbox(&mut l.italic, "Italic");
            if l.says.contains('\n') {
                ui.separator();
                for way in [LineUp::Left, LineUp::Centre, LineUp::Right] {
                    ui.selectable_value(&mut l.align, way, way.label());
                }
            }
        });

        heading(ui, "Form");
        let d = Lettering::default();
        slider(ui, "Thickness", &mut l.thick, 0.01..=2.0, d.thick, "", "From front to back, compared with the height of a capital letter");
        slider(ui, "Round edges", &mut l.round, 0.0..=1.0, d.round, "", "Sharp or soft edges. Thin letters cannot be rounded as much.");
        slider(ui, "Letter gap", &mut l.gap, -0.3..=1.5, d.gap, "", "More room between the letters");
        if l.says.contains('\n') {
            slider(ui, "Line gap", &mut l.lines, 0.5..=2.5, d.lines, "", "Distance from line to line");
        }
        let s = &mut self.project.shape;
        let mut size = s.size_x;
        if slider(ui, "Size", &mut size, 0.1..=20.0, 6.0, "", "How long the words are") {
            let k = size / s.size_x;
            (s.size_x, s.size_y, s.size_z) = (size, s.size_y * k, s.size_z * k);
        }
        if ui.button("See it from the front").clicked() {
            self.texted = true;
        }
        ui.add_space(2.0);
        note(ui, "To change the words during the animation, select a move on the timeline and type under \"Words become\".");
    }

    /// Text that was asked for while another object stood in for the main form.
    pub(super) fn settle_text(&mut self) {
        if std::mem::take(&mut self.texted) {
            self.now_text();
        }
        if std::mem::take(&mut self.wants_text) {
            let mut p = Project::default();
            p.shape.text.says = self.words.clone();
            Made::Letters.apply(&mut p);
            let alone = self.project.listed().filter(|n| self.project.parent_of(*n).is_none()).count();
            // In front of what is there, as seen by the reader.
            let object = Object { parent: None, size: 1.0, position: [0.0, -3.0 * alone as f32, 0.0], shape: p.shape, transform: p.transform, ..Object::default() };
            let n = self.project.add_object(object);
            self.choose_new(n);
            if self.selected.is_none() {
                self.face_text();
            }
        }
    }

    /// What the words turn into during a move.
    pub(super) fn words_become(&mut self, ui: &mut Ui, index: usize) {
        if !self.project.writes(0) {
            return;
        }
        ui.label("Words become");
        let before = self.project.forms_before(0, index).pop().map(|s| s.says.text()).unwrap_or_default();
        let t = &mut self.project.keyframes.items[index].config.transform;
        let mut says = t.says.text().to_owned();
        let rows = says.split('\n').count().clamp(1, 4);
        let edit = TextEdit::multiline(&mut says).font(FontId::proportional(16.0)).hint_text(format!("Still \"{}\"", before.replace('\n', " "))).desired_rows(rows).char_limit(letters::LONGEST).desired_width(ui.available_width());
        if ui.add(edit).on_hover_text("Every letter melts into the new one, and pieces fly to their new places. Leave it empty to keep the words.").changed() {
            t.says = Words::new(&says);
        }
    }
}
