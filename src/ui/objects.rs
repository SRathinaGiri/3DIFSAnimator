//! Objects: forms that grow on other forms, each with its own iterations.

use super::thumbs::{miniature, signature, studio};
use super::{App, Show, Tab, style::*};
use crate::project::{Shape, Sides, *};
use crate::presets;
use eframe::egui::*;

/// New objects are thinned out rather than asking for more copies than this.
const COMFORTABLE_COPIES: usize = 40_000;

impl App {
    fn object_name(&self, n: usize) -> String {
        format!("{} {}", n + 1, self.project.shape_of(n).kind.label())
    }

    /// Which object the panel below edits. Hidden while there is only one.
    pub(super) fn object_chips(&mut self, ui: &mut Ui) {
        if self.project.objects.is_empty() {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            for n in 0..=self.project.objects.len() {
                let name = self.object_name(n);
                let chosen = self.object == n;
                let text = if chosen { name.clone() } else { format!(" {} ", n + 1) };
                if ui.add(Button::selectable(chosen, text)).on_hover_text(format!("Edit {name}. You can also click it in the 3D view.")).clicked() {
                    self.object = n;
                    self.map = 0;
                }
            }
        });
        ui.add_space(4.0);
    }

    fn choose_new(&mut self, n: usize) {
        // Colours of its own, so each level stands out.
        let o = &mut self.project.objects[n - 1];
        (o.own_colors, o.colors) = (true, presets::PALETTES[(n * 2) % presets::PALETTES.len()].1);
        // With a move selected, that is where the object comes in.
        self.project.set_stay(n, self.arrival(), None);
        self.object = n;
        self.map = 0;
        self.refit = true;
    }

    /// The move during which a new object grows in, or `None` for the start.
    fn arrival(&self) -> Option<usize> {
        self.selected.filter(|_| self.show == Show::Selection && !self.playing)
    }

    pub(super) fn objects_tab(&mut self, ui: &mut Ui) {
        let mut remove = None;
        for n in 0..=self.project.objects.len() {
            if self.object_row(ui, n) {
                remove = Some(n);
            }
        }
        if let Some(n) = remove {
            self.project.remove_object(n);
            self.object = 0;
            self.refit = true;
        }

        let on = self.object;
        let room = self.project.objects.len() < MAX_OBJECTS;
        let name = self.object_name(on);
        ui.add_space(2.0);
        ui.add_enabled_ui(room, |ui| {
            let full = vec2(ui.available_width(), 30.0);
            let nest = Button::new(RichText::new("Grow it on itself").strong().color(look().on_accent)).fill(look().accent);
            let help = format!("Every copy of {name} sprouts the whole pattern again. Press again to go a level deeper.");
            if ui.add_sized(full, nest).on_hover_text(help).clicked() {
                let n = self.project.nest(on, COMFORTABLE_COPIES);
                self.choose_new(n);
            }
            ui.horizontal(|ui| {
                let half = vec2((ui.available_width() - 8.0) * 0.5, 26.0);
                if ui.add_sized(half, Button::new("Grow another shape")).on_hover_text(format!("Put a different shape on every copy of {name}")).clicked() {
                    let kind = if self.project.shape_of(on).kind == ShapeKind::Cone { ShapeKind::Gem } else { ShapeKind::Cone };
                    let n = self.project.add_object(Object { parent: Some(on), shape: Shape { kind, ..Shape::default() }, ..Object::default() });
                    self.choose_new(n);
                }
                if ui.add_sized(half, Button::new("Add separate object")).on_hover_text("Stand another form next to this one").clicked() {
                    let object = Object { parent: None, size: 1.0, position: [6.0, 0.0, 0.0], ..Object::default() };
                    let n = self.project.add_object(object);
                    self.choose_new(n);
                }
            });
        });
        note(ui, &match self.arrival() {
            Some(i) => format!("New objects grow in during Move {}. Select Start to have them from the beginning.", i + 1),
            None => "New objects are there from the start. Select a move on the timeline to make them grow in during it.".into(),
        });
        if !room {
            note(ui, &format!("A scene holds up to {} objects.", MAX_OBJECTS + 1));
        }

        if self.object == 0 || remove.is_some() {
            ui.add_space(4.0);
            note(ui, "Pick an object here or click it in the 3D view. The Shape, Pattern, Fractal and Symmetry tabs then change that object only.");
            return;
        }
        self.placement(ui);
    }

    /// One line of the object list. Returns true when it should be removed.
    fn object_row(&mut self, ui: &mut Ui, n: usize) -> bool {
        const HEIGHT: f32 = 50.0;
        let indent = self.project.level_of(n) as f32 * 12.0;
        let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), HEIGHT), Sense::hover());
        let rect = Rect::from_min_max(line.min + vec2(indent.min(110.0), 0.0), line.max);
        let r = ui.interact(rect, ui.scope_id().with(("object", n)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let name = self.object_name(n);
        r.widget_info(|| WidgetInfo::selected(Role::Button, true, self.object == n, &name));

        // The object by itself, without what grows on it.
        let mut alone = self.project.clone();
        alone.swap_with_main(n);
        if let Some(o) = n.checked_sub(1).map(|i| &self.project.objects[i]).filter(|o| o.own_colors) {
            alone.material.gradient_enabled = true;
            [alone.material.gradient_left, alone.material.gradient_mid, alone.material.gradient_right] = o.colors;
        }
        alone.objects.clear();
        alone.hide_main = false;
        alone.keyframes = Keyframes::default();
        alone.material.glow = 0.0;
        let sig = signature(&(&alone.shape, &alone.transform, &alone.material));
        let picture = self.thumbs.get(ui.ctx(), &self.state, &format!("object{n}"), sig, r.hovered(), || {
            let p = miniature(alone);
            let pose = crate::timeline::pose_at(&p, 0);
            (p, pose)
        });

        let p = ui.painter_at(line.expand(1.0));
        p.rect_filled(rect, 7.0, if r.hovered() { look().hover } else { look().card });
        if let Some(id) = picture {
            let at = Rect::from_min_size(rect.min + vec2(2.0, 2.0), vec2((HEIGHT - 4.0) * 1.375, HEIGHT - 4.0));
            p.add(epaint::RectShape::filled(at, 5.0, Color32::WHITE).with_texture(id, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))));
        }
        let visible = self.project.is_visible(n);
        let text = rect.min + vec2(74.0, 0.0);
        let clip = p.with_clip_rect(Rect::from_min_max(text, rect.max - vec2(if n == 0 { 30.0 } else { 54.0 }, 0.0)));
        clip.text(text + vec2(0.0, 10.0), Align2::LEFT_TOP, &name, FontId::proportional(13.0), if visible { look().text } else { look().dim });
        let pose = self.current_pose();
        let copies = pose.of(n).iterations.round() as i32;
        let place = match n.checked_sub(1).map(|i| &self.project.objects[i]) {
            None => String::new(),
            Some(Object { parent: None, .. }) => ", on its own".into(),
            Some(o) => format!(", on {}", o.parent.unwrap_or(0) + 1),
        };
        let (count, place) = if n > 0 && pose.of(n).absent > 0.999 {
            let when = match self.project.stay_of(n) {
                (Some(a), l) if self.selected.is_none_or(|s| s < a) || l.is_none() => format!("Grows in during Move {}", a + 1),
                (_, Some(l)) => format!("Gone since Move {}", l + 1),
                _ => "Not in this pose".into(),
            };
            (when, String::new())
        } else {
            (if copies == 1 { "Single".to_owned() } else { format!("{copies} copies") }, place)
        };
        clip.text(text + vec2(0.0, 27.0), Align2::LEFT_TOP, count + &place, FontId::proportional(11.0), look().dim);
        let on = self.object == n;
        p.rect_stroke(rect, 7.0, if on { Stroke::new(2.0, look().accent) } else { Stroke::new(1.0, look().line) }, StrokeKind::Inside);

        // Buttons on top of the row must not push the next row around.
        let mut ui = ui.new_child(UiBuilder::new().max_rect(line));
        let mut remove = false;
        if n > 0 {
            let at = Rect::from_center_size(rect.right_center() - vec2(14.0, 0.0), Vec2::splat(20.0));
            remove = ui.put(at, Button::new("x").small()).on_hover_text("Remove this object and everything growing on it").clicked();
        }
        let mut show = visible;
        let at = Rect::from_center_size(rect.right_center() - vec2(if n == 0 { 14.0 } else { 38.0 }, 0.0), Vec2::splat(20.0));
        if ui.put(at, Checkbox::without_text(&mut show)).on_hover_text("Draw this object. What grows on it stays.").changed() {
            if n == 0 { self.project.hide_main = !show } else { self.project.objects[n - 1].visible = show }
        }
        if r.clicked() && !remove {
            self.object = n;
            self.map = 0;
        }
        remove
    }

    /// When the object comes and goes.
    fn stay(&mut self, ui: &mut Ui) {
        heading(ui, "When");
        let n = self.object;
        let moves = self.project.keyframes.items.len();
        let (was_in, was_out) = self.project.stay_of(n);
        let (mut arrives, mut leaves) = (was_in, was_out);
        let during = |what: &str, m: usize| format!("{what} during Move {}", m + 1);
        let width = ui.available_width();
        let text = arrives.map_or("There from the start".into(), |m| during("Grows in", m));
        ComboBox::from_id_salt("arrives").width(width).selected_text(text).show_ui(ui, |ui| {
            ui.selectable_value(&mut arrives, None, "There from the start");
            for m in 0..moves {
                ui.selectable_value(&mut arrives, Some(m), during("Grows in", m));
            }
        });
        let first = arrives.map_or(0, |a| a + 1);
        let text = leaves.map_or("Stays to the end".into(), |m| during("Shrinks away", m));
        ComboBox::from_id_salt("leaves").width(width).selected_text(text).show_ui(ui, |ui| {
            ui.selectable_value(&mut leaves, None, "Stays to the end");
            for m in first..moves {
                ui.selectable_value(&mut leaves, Some(m), during("Shrinks away", m));
            }
        });
        if (arrives, leaves) != (was_in, was_out) {
            self.project.set_stay(n, arrives, leaves);
            // Show the pose where the object is whole.
            self.select(if arrives != was_in { arrives } else { leaves.map_or(self.selected, |l| l.checked_sub(1)) });
        }
    }

    fn placement(&mut self, ui: &mut Ui) {
        let index = self.object - 1;
        self.stay(ui);
        heading(ui, "Grows on");
        let names: Vec<String> = (0..self.object).map(|n| self.object_name(n)).collect();
        let parent = self.project.objects[index].parent;
        let label = parent.map_or("Nothing, stands on its own", |p| &names[p]);
        ComboBox::from_id_salt("parent").width(ui.available_width()).selected_text(label).show_ui(ui, |ui| {
            let parent = &mut self.project.objects[index].parent;
            ui.selectable_value(parent, None, "Nothing, stands on its own");
            for (n, name) in names.iter().enumerate() {
                ui.selectable_value(parent, Some(n), name);
            }
        });

        if parent.is_some() {
            heading(ui, "From which sides");
            grid(ui, 3, 0.62, Sides::ALL.len(), |ui, size, i| {
                let sides = Sides::ALL[i];
                let make = || {
                    let mut p = Project::default();
                    p.shape.kind = ShapeKind::Sphere;
                    p.transform = Transform { iterations: 1.0, ..Transform::default() };
                    studio(&mut p);
                    let bud = Object {
                        sides,
                        side_count: if sides == Sides::Everywhere { 20 } else { 6 },
                        size: 0.45,
                        turn: [0.0, 90.0, 0.0],
                        own_colors: true,
                        colors: [[255, 176, 59]; 3],
                        shape: Shape { kind: if sides == Sides::Center { ShapeKind::Star } else { ShapeKind::Cone }, ..Shape::default() },
                        ..Object::default()
                    };
                    p.hide_main = sides == Sides::Center;
                    p.add_object(bud);
                    miniature(p)
                };
                let about = [
                    "Up, down, left, right, front and back", "Only on top", "On top and underneath", "In a ring", "On the eight corners",
                    "Scattered evenly over the whole surface", "At the centre of every copy. Hide the parent to replace it.",
                ][i];
                let on = self.project.objects[index].sides == sides;
                if self.scene_tile(ui, size, &format!("sides{i}"), sides.label(), on, 0, about, make) {
                    self.project.objects[index].sides = sides;
                }
            });
        }

        let o = &mut self.project.objects[index];
        let default = Object::default();
        if parent.is_some() {
            if o.sides.uses_count() {
                let mut n = o.side_count as f32;
                if slider_with(ui, "How many", &mut n, 6.0, "Places on each copy", |v| Slider::new(v, 2.0..=32.0).integer()) {
                    o.side_count = n as i32;
                }
            }
            slider(ui, "Size", &mut o.size, 0.05..=2.0, default.size, "x", "Compared with the copy it grows on");
            if o.sides != Sides::Center {
                slider(ui, "Distance", &mut o.distance, 0.0..=4.0, 1.0, "", "1 is the surface of the copy it grows on");
            }
            let mut every = o.every as f32;
            if slider_with(ui, "On every", &mut every, 1.0, "2 skips every other copy, 3 uses each third one, and so on", |v| Slider::new(v, 1.0..=20.0).integer()) {
                o.every = every as i32;
            }
        } else {
            slider(ui, "Size", &mut o.size, 0.05..=5.0, 1.0, "x", "Size of the whole object");
            let [x, y, z] = &mut o.position;
            xyz(ui, "Place", [x, y, z], 0.02, -500.0..=500.0, "", "Where it stands in the scene");
        }
        let [x, y, z] = &mut o.turn;
        xyz(ui, "Turn", [x, y, z], 0.5, -3600.0..=3600.0, "°", "Turn the whole object where it stands");

        heading(ui, "Colours");
        ui.checkbox(&mut o.own_colors, "Its own colours").on_hover_text("Otherwise it shares the scene's colours");
        if o.own_colors {
            grid(ui, 5, 0.3, presets::PALETTES.len(), |ui, size, i| {
                let (name, c) = presets::PALETTES[i];
                let r = tile(ui, size, "", o.colors == c, |p, r, _| gradient_bar(p, r.with_max_y(r.max.y + 14.0).shrink(3.0), c));
                if r.on_hover_text(name).clicked() {
                    o.colors = c;
                }
            });
            ui.columns_const(|[a, b, c]| {
                a.color_edit_button_srgb(&mut o.colors[0]);
                b.vertical_centered(|ui| ui.color_edit_button_srgb(&mut o.colors[1]));
                c.with_layout(Layout::right_to_left(Align::TOP), |ui| ui.color_edit_button_srgb(&mut o.colors[2]));
            });
        }
        ui.add_space(4.0);
        note(ui, "Its shape, pattern and symmetry are set in their own tabs. The handles in the 3D view move, turn and size it here.");
        ui.horizontal_wrapped(|ui| {
            for tab in [Tab::Shape, Tab::Pattern, Tab::Fractal, Tab::Symmetry] {
                if ui.button(tab.label()).clicked() {
                    self.tab = tab;
                }
            }
        });
    }
}
