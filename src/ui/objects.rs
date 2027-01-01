//! Objects: forms that grow on other forms, each with its own iterations.

use super::thumbs::{miniature, signature, studio};
use super::{App, Show, Tab, style::*};
use crate::project::{Shape, Sides, *};
use crate::presets;
use eframe::egui::*;

/// New objects are thinned out rather than asking for more copies than this.
const COMFORTABLE_COPIES: usize = 40_000;

/// What was asked for in the list, done once the whole list is drawn.
enum Wish {
    Delete(usize),
    Level(usize),
    Shape(usize, ShapeKind),
    Fold(usize),
}

/// What an entry or exit does in a few words.
fn passing(p: &Passage, words: [&str; 7]) -> String {
    let all: Vec<&str> = (0..7).filter(|w| p.does(*w)).map(|w| words[w]).collect();
    if all.len() > 1 { format!("{} +{}", all[0], all.len() - 1) } else { all[0].into() }
}

impl App {
    /// Counted as people see them, from 1.
    fn object_number(&self, n: usize) -> usize {
        n + 1 - self.project.no_main as usize
    }

    pub(super) fn object_name(&self, n: usize) -> String {
        let s = self.project.shape_of(n);
        if s.kind == ShapeKind::Text || s.structure == StructureKind::Writing {
            let words: String = s.text.says.split_whitespace().collect::<Vec<_>>().join(" ");
            let short: String = words.chars().take(12).collect();
            return format!("{} \u{201c}{short}{}\u{201d}", self.object_number(n), if short == words { "" } else { "..." });
        }
        format!("{} {}", self.object_number(n), s.kind.label())
    }

    /// Which object the panel below edits. Hidden while there is only one.
    pub(super) fn object_chips(&mut self, ui: &mut Ui) {
        if self.project.listed().count() < 2 {
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
            for n in self.project.listed() {
                let name = self.object_name(n);
                let chosen = self.object == n;
                let text = if chosen { name.clone() } else { format!(" {} ", self.object_number(n)) };
                if ui.add(Button::selectable(chosen, text)).on_hover_text(format!("Edit {name}. You can also click it in the 3D view.")).clicked() {
                    self.object = n;
                    self.map = 0;
                }
            }
        });
        ui.add_space(4.0);
    }

    /// Where an object is that is missing in the selected move.
    fn whereabouts(&self, n: usize) -> String {
        let p = &self.project;
        let now = self.selected.map_or(0, |i| i + 1);
        if let Some(i) = (now..p.keyframes.items.len()).find(|i| p.step_of(n, *i).enters.is_some()) {
            return format!("Comes in Move {}", i + 1);
        }
        match (0..now).rev().find(|i| p.step_of(n, *i).leaves.is_some()) {
            Some(i) => format!("Left in Move {}", i + 1),
            None => "In no move yet".into(),
        }
    }

    /// The objects in the selected move, each with an eye that brings it in or
    /// takes it away.
    pub(super) fn eyes(&mut self, ui: &mut Ui) {
        const HEIGHT: f32 = 26.0;
        let index = self.selected;
        let order: Vec<usize> = self.project.tree().into_iter().filter(|n| *n > 0 || !self.project.no_main).collect();
        let others = self.others();
        let here: Vec<usize> = order.iter().copied().filter(|n| self.project.eye(*n, index)).collect();
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(if index.is_none() { "Objects at the start" } else { "Objects in this move" }).size(13.0).strong());
            if here.len() > 1 {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let all = others.len() + 1 >= here.len();
                    let help = "Choose every object in this move, to change them together. Ctrl+click adds or takes out a single one, also in the 3D view.";
                    if ui.small_button(if all { "Only one" } else { "Choose all" }).on_hover_text(help).clicked() {
                        self.also = if all { Default::default() } else { (self.object, here.iter().copied().collect()) };
                        if !all && !here.contains(&self.object) {
                            self.object = here[0];
                            self.also.0 = here[0];
                        }
                    }
                });
            }
        });
        let list = |ui: &mut Ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            for n in &order {
                let n = *n;
                let (lead, chosen) = (self.object == n, self.object == n || others.contains(&n));
                let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), HEIGHT), Sense::click());
                let name = self.object_name(n);
                r.widget_info(|| WidgetInfo::selected(Role::Button, true, chosen, &name));
                let open = self.project.eye(n, index);
                let hidden = self.project.hidden_by(n, index);
                let p = ui.painter_at(rect.expand(1.0));
                p.rect_filled(rect, 5.0, if chosen { look().selection } else if r.hovered() { look().hover } else { look().card });
                if lead {
                    p.rect_stroke(rect, 5.0, Stroke::new(1.5, look().accent), StrokeKind::Inside);
                }
                let spot = Rect::from_min_size(rect.min, vec2(30.0, HEIGHT));
                let e = ui.interact(spot, ui.scope_id().with(("eye", n)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                e.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, open, format!("Eye of {name}")));
                let color = if e.hovered() { look().accent } else if !open || hidden.is_some() { look().dim } else { look().text };
                eye(&p, spot.center(), open, color);
                let dim = !open || hidden.is_some();
                let indent = (self.project.level_of(n) as f32 * 12.0).min(60.0);
                let says = match (hidden, index) {
                    _ if !open => self.whereabouts(n),
                    (Some(on), _) => format!("hidden with {}", self.object_number(on)),
                    (None, Some(i)) => {
                        let t = self.project.step_of(n, i);
                        let comes = t.enters.map(|e| passing(&e, ["appears", "grows in", "fades in", "turns in", "flies in", "gathers", "comes one by one"]));
                        let goes = t.leaves.map(|l| passing(&l, ["then goes", "shrinks away", "fades away", "turns away", "flies off", "scatters", "goes one by one"]));
                        [comes, goes].into_iter().flatten().collect::<Vec<_>>().join(", ")
                    }
                    _ => String::new(),
                };
                let status = p.text(rect.right_center() - vec2(8.0, 0.0), Align2::RIGHT_CENTER, says, FontId::proportional(10.5), look().dim);
                let clip = p.with_clip_rect(Rect::from_min_max(rect.min, pos2(status.left() - 6.0, rect.max.y)));
                clip.text(rect.left_center() + vec2(32.0 + indent, 0.0), Align2::LEFT_CENTER, &name, FontId::proportional(13.0), if dim { look().dim } else { look().text });
                let help = match (open, index) {
                    (true, None) => "Let it be away at the start",
                    (true, _) => "Take it away from this move on, until a later move brings it back",
                    (false, None) => "Have it there from the start",
                    (false, _) => "Bring it into this move. It stays for the next ones.",
                };
                if e.on_hover_text(help).clicked() {
                    // One eye of several chosen objects opens or closes them all.
                    let family = if chosen && !others.is_empty() { others.iter().copied().chain([self.object]).collect() } else { vec![n] };
                    family.into_iter().for_each(|n| self.project.set_eye(n, index, !open));
                    self.show_selection();
                } else if r.on_hover_text(format!("Edit {name}. Ctrl+click to choose several.")).clicked() {
                    let more = ui.input(|i| i.modifiers.command || i.modifiers.shift);
                    self.choose(n, more);
                }
            }
        };
        if order.len() > 9 {
            ScrollArea::vertical().max_height(9.5 * (HEIGHT + 2.0)).auto_shrink([false, true]).show(ui, list);
        } else {
            ui.scope(list);
        }
        if !others.is_empty() {
            note(ui, &format!("{} objects are chosen. What you change below changes in all of them.", others.len() + 1));
        }
    }

    /// Settle a new object: list it behind the one it grows on and choose it.
    pub(super) fn choose_new(&mut self, n: usize) {
        // Colours of its own, so each level stands out.
        let palettes = presets::PALETTES.len();
        let taken = |i: &usize| self.project.objects[..n - 1].iter().any(|o| o.own_colors && o.colors == presets::PALETTES[*i].1);
        let colors = (0..palettes).map(|i| (n * 2 + i) % palettes).find(|i| !taken(i)).unwrap_or(n * 2 % palettes);
        let o = &mut self.project.objects[n - 1];
        (o.own_colors, o.colors) = (true, presets::PALETTES[colors].1);
        // With a move selected, that is where the object comes in.
        self.project.set_stay(n, self.arrival(), None);
        self.object = n;
        self.map = 0;
        self.refit = true;
        let numbers = self.project.arrange();
        self.renumber(&numbers);
    }

    /// Follow the objects to their new numbers.
    fn renumber(&mut self, numbers: &[Option<usize>]) {
        let new = |n: usize| numbers.get(n).copied().flatten();
        self.object = new(self.object).unwrap_or(*self.project.listed().start());
        self.folded = self.folded.iter().filter_map(|n| new(*n)).collect();
        self.also.1.clear();
    }

    /// One more level of an object on itself, on the deepest there is.
    fn add_level(&mut self, on: usize) {
        let deepest = self.project.echoes(on).last().copied().unwrap_or(on);
        let n = self.project.nest(deepest, COMFORTABLE_COPIES);
        self.choose_new(n);
        // Stay with the object whose levels are being counted.
        self.object = on;
    }

    fn grow_shape(&mut self, on: usize, kind: ShapeKind) {
        let n = self.project.add_object(Object { parent: Some(on), shape: Shape { kind, ..Shape::default() }, ..Object::default() });
        if kind == ShapeKind::Text {
            let o = &mut self.project.objects[n - 1];
            (o.turn, o.shape.text.says) = ([0.0, 0.0, 90.0], self.words.clone());
        }
        self.choose_new(n);
    }

    fn delete_object(&mut self, n: usize) {
        let parent = self.project.parent_of(n).filter(|_| self.project.family(n).contains(&self.object));
        self.object = parent.unwrap_or(self.object);
        let numbers = self.project.remove_object(n);
        self.renumber(&numbers);
        self.map = 0;
        self.refit = true;
    }

    /// Asks before an object takes others with it.
    pub(super) fn delete_window(&mut self, ctx: &Context) {
        let Some(n) = self.deleting else { return };
        if n > self.project.objects.len() || !self.project.can_remove(n) {
            self.deleting = None;
            return;
        }
        let family = self.project.family(n);
        let mut answer = None;
        let closed = dialog(ctx, "Delete object?", 360.0, |ui| {
            ui.add_space(4.0);
            let others = match family.len() - 1 {
                1 => "the object growing on it".to_owned(),
                more => format!("the {more} objects growing on it"),
            };
            ui.label(format!("Delete {} and {others}?", self.object_name(n)));
            for m in &family[1..] {
                note(ui, &format!("     {}", self.object_name(*m)));
            }
            ui.add_space(2.0);
            note(ui, "Undo brings them back.");
            ui.add_space(8.0);
            answer = ui.horizontal(|ui| buttons(ui, &format!("Delete all {}", family.len()), true)).inner;
        });
        if closed || answer.is_some() {
            self.deleting = None;
        }
        if answer == Some(true) {
            self.delete_object(n);
            // Now, so that deleting and fitting are one undo step.
            self.refit = false;
            self.frame_all();
        }
    }

    /// The move during which a new object grows in, or `None` for the start.
    fn arrival(&self) -> Option<usize> {
        self.selected.filter(|_| self.show == Show::Selection && !self.playing)
    }

    pub(super) fn objects_tab(&mut self, ui: &mut Ui) {
        // The chosen object is never folded away.
        let mut up = self.project.parent_of(self.object);
        while let Some(n) = up {
            self.folded.remove(&n);
            up = self.project.parent_of(n);
        }
        let order = self.project.tree();
        let deepest = order.iter().map(|n| self.project.level_of(*n)).max().unwrap_or(0);
        let mut ends = vec![None; order.len()];
        let mut wish = None;
        let mut at = 0;
        while at < order.len() {
            let n = order[at];
            at += 1;
            if n == 0 && self.project.no_main {
                continue;
            }
            let family = self.project.family(n).len();
            if self.folded.contains(&n) {
                at += family - 1;
            }
            wish = self.object_row(ui, n, family, deepest, &mut ends).or(wish);
        }
        match wish {
            Some(Wish::Delete(n)) if self.project.family(n).len() > 1 => self.deleting = Some(n),
            Some(Wish::Delete(n)) => self.delete_object(n),
            Some(Wish::Level(n)) => self.add_level(n),
            Some(Wish::Shape(n, kind)) => self.grow_shape(n, kind),
            Some(Wish::Fold(n)) => {
                if !self.folded.remove(&n) {
                    if self.project.family(n).contains(&self.object) {
                        self.object = n;
                    }
                    self.folded.insert(n);
                }
            }
            None => {}
        }

        let room = self.project.objects.len() < MAX_OBJECTS;
        ui.add_space(2.0);
        ui.add_enabled_ui(room, |ui| {
            let full = vec2(ui.available_width(), 30.0);
            let add = Button::new(RichText::new("Add object").strong().color(look().on_accent)).fill(look().accent);
            if ui.add_sized(full, add).on_hover_text("Stand another form next to the others. It grows on nothing, and nothing grows on it until you say so.").clicked() {
                let alone = self.project.listed().filter(|n| self.project.parent_of(*n).is_none()).count();
                let n = self.project.add_object(Object { parent: None, size: 1.0, position: [6.0 * alone as f32, 0.0, 0.0], ..Object::default() });
                self.choose_new(n);
            }
        });
        if self.project.objects.is_empty() {
            note(ui, "Press + on an object to grow something on it.");
        }
        note(ui, &match self.arrival() {
            Some(i) => format!("New objects grow in during Move {}. Select Start to have them from the beginning. The eyes on the right say what is there in each move.", i + 1),
            None => "New objects are there from the start. Select a move on the timeline to make them grow in during it.".into(),
        });
        if !room {
            note(ui, &format!("A scene holds up to {} objects.", MAX_OBJECTS + 1));
        }

        self.wave(ui);
        self.trail(ui);
        self.magnet(ui);
        self.path_controls(ui);
        if self.object == 0 {
            ui.add_space(4.0);
            note(ui, "Pick an object here or click it in the 3D view. The Shape, Pattern, Fractal and Symmetry tabs then change that object only.");
            return;
        }
        self.placement(ui);
    }

    /// One line of the family tree. `family` counts the object and all that grows
    /// on it, and `ends` keeps where the line to each object's children starts.
    fn object_row(&mut self, ui: &mut Ui, n: usize, family: usize, deepest: usize, ends: &mut [Option<Pos2>]) -> Option<Wish> {
        const HEIGHT: f32 = 50.0;
        const GUTTER: f32 = 15.0;
        let on = self.object == n;
        let step = (60.0 / deepest.max(1) as f32).min(GUTTER);
        let indent = self.project.level_of(n) as f32 * step + GUTTER;
        let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), if on { HEIGHT + 30.0 } else { HEIGHT }), Sense::hover());
        let card = Rect::from_min_max(line.min + vec2(indent, 0.0), line.max);
        let rect = card.with_max_y(card.min.y + HEIGHT);
        let r = ui.interact(card, ui.scope_id().with(("object", n)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        let name = self.object_name(n);
        r.widget_info(|| WidgetInfo::selected(Role::Button, true, on, &name));
        let mut wish = None;

        // The branch it hangs on, and the arrow that folds its own.
        let stem = pos2(card.min.x - 8.0, rect.center().y);
        let branch = Stroke::new(1.5, look().dim.gamma_multiply(0.7));
        if let Some(from) = self.project.parent_of(n).and_then(|p| ends[p]) {
            let end = if family > 1 { stem.x - 6.0 } else { card.min.x - 1.0 };
            ui.painter().line_segment([from, pos2(from.x, stem.y)], branch);
            let twig = [pos2(from.x, stem.y), pos2(end.max(from.x), stem.y)];
            if self.project.follows(n) {
                ui.painter().line_segment(twig, branch);
            } else {
                // A loose branch for one that does not follow its parent.
                ui.painter().extend(epaint::Shape::dashed_line(&twig, Stroke::new(2.0, look().accent), 3.0, 2.5));
            }
        }
        let folded = self.folded.contains(&n);
        if family > 1 {
            let r = ui.interact(Rect::from_center_size(stem, vec2(15.0, 26.0)), ui.scope_id().with(("fold", n)), Sense::click());
            let color = if r.hovered() { look().accent } else { look().text };
            let points = if folded { [vec2(-3.0, -5.0), vec2(4.0, 0.0), vec2(-3.0, 5.0)] } else { [vec2(-5.0, -3.0), vec2(5.0, -3.0), vec2(0.0, 4.0)] };
            ui.painter().add(epaint::Shape::convex_polygon(points.map(|v| stem + v).to_vec(), color, Stroke::NONE));
            r.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Fold"));
            if r.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(if folded { "Show what grows on it" } else { "Fold away what grows on it" }).clicked() {
                wish = Some(Wish::Fold(n));
            }
            ends[n] = Some(stem + vec2(0.0, 7.0));
        }

        // The object by itself, without what grows on it.
        let mut alone = self.project.clone();
        alone.swap_with_main(n);
        if let Some(o) = n.checked_sub(1).map(|i| &self.project.objects[i]).filter(|o| o.own_colors) {
            alone.material.gradient_enabled = true;
            [alone.material.gradient_left, alone.material.gradient_mid, alone.material.gradient_right] = o.colors;
        }
        alone.objects.clear();
        (alone.hide_main, alone.no_main, alone.transform.absent) = (false, false, 0.0);
        alone.keyframes = Keyframes::default();
        alone.material.glow = 0.0;
        alone.shape.tail = Tail::default();
        let sig = signature(&(&alone.shape, &alone.transform, &alone.material));
        let picture = self.thumbs.get(ui.ctx(), &self.state, &format!("object{n}"), sig, r.hovered(), || {
            let p = miniature(alone);
            let pose = crate::timeline::pose_at(&p, 0);
            (p, pose)
        });

        let p = ui.painter_at(line.expand(1.0));
        p.rect_filled(card, 7.0, if r.hovered() { look().hover } else { look().card });
        if let Some(id) = picture {
            let at = Rect::from_min_size(rect.min + vec2(2.0, 2.0), vec2((HEIGHT - 4.0) * 1.375, HEIGHT - 4.0));
            p.add(epaint::RectShape::filled(at, 5.0, Color32::WHITE).with_texture(id, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0))));
        }
        let visible = self.project.is_visible(n);
        let text = rect.min + vec2(74.0, 0.0);
        let clip = p.with_clip_rect(Rect::from_min_max(text, rect.max - vec2(70.0, 0.0)));
        clip.text(text + vec2(0.0, 10.0), Align2::LEFT_TOP, &name, FontId::proportional(13.0), if visible { look().text } else { look().dim });
        let pose = self.current_pose();
        let copies = pose.of(n).iterations.round() as i32;
        let place = match n.checked_sub(1).map(|i| &self.project.objects[i]) {
            None => String::new(),
            Some(Object { parent: None, .. }) => ", on its own".into(),
            Some(o) => format!(", {} {}", if self.project.follows(n) { "on" } else { "loose on" }, self.object_number(o.parent.unwrap_or(0))),
        };
        let (count, place) = if pose.of(n).absent > 0.999 {
            (self.whereabouts(n), String::new())
        } else {
            (if copies == 1 { "Single".to_owned() } else { format!("{copies} copies") }, place)
        };
        let place = if folded { format!(", {} folded", family - 1) } else { place };
        clip.text(text + vec2(0.0, 27.0), Align2::LEFT_TOP, count + &place, FontId::proportional(11.0), look().dim);
        p.rect_stroke(card, 7.0, if on { Stroke::new(2.0, look().accent) } else { Stroke::new(1.0, look().line) }, StrokeKind::Inside);

        // Buttons on top of the row must not push the next row around.
        let mut ui = ui.new_child(UiBuilder::new().max_rect(line));
        ui.spacing_mut().button_padding = vec2(2.0, 1.0);
        let room = self.project.objects.len() < MAX_OBJECTS;
        let place = |i: f32| Rect::from_center_size(rect.right_center() - vec2(13.0 + 22.0 * i, 0.0), Vec2::splat(20.0));
        let full = format!("A scene holds up to {} objects.", MAX_OBJECTS + 1);

        let removable = self.project.can_remove(n);
        let help = if family > 1 { format!("Delete {name} and the {} growing on it", family - 1) } else { format!("Delete {name}") };
        let delete = ui.scope_builder(UiBuilder::new().max_rect(place(0.0)).layout(Layout::centered_and_justified(Direction::TopDown)), |ui| ui.add_enabled(removable, Button::new("x").small().min_size(Vec2::splat(20.0)))).inner;
        if delete.on_hover_text(help).on_disabled_hover_text("A scene needs at least one object").clicked() {
            wish = Some(Wish::Delete(n));
        }
        let mut show = visible;
        if ui.put(place(1.0), Checkbox::without_text(&mut show)).on_hover_text("Draw this object at all. What grows on it stays. To hide it in some moves only, use the eyes on the right.").changed() {
            if n == 0 { self.project.hide_main = !show } else { self.project.objects[n - 1].visible = show }
        }
        let grow = ui.scope_builder(UiBuilder::new().max_rect(place(2.0)).layout(Layout::centered_and_justified(Direction::TopDown)), |ui| ui.add_enabled(room, Button::new(RichText::new("+").strong().color(look().on_accent)).fill(look().accent).small().min_size(Vec2::splat(20.0)))).inner;
        let grow = grow.on_hover_text(format!("Grow something on {name}")).on_disabled_hover_text(&full);
        Popup::menu(&grow).show(|ui| {
            ui.label(RichText::new(format!("Grow on {name}")).strong());
            if ui.button("Itself, one level deeper").on_hover_text("Every copy sprouts the whole pattern again").clicked() {
                wish = Some(Wish::Level(n));
            }
            note(ui, "or another shape");
            let shapes: Vec<_> = ShapeKind::ALL.iter().filter(|k| **k != ShapeKind::Custom).collect();
            Grid::new("shapes").num_columns(3).spacing(vec2(4.0, 3.0)).show(ui, |ui| {
                for row in shapes.chunks(3) {
                    for kind in row {
                        if ui.add(Button::new(kind.label()).min_size(vec2(100.0, 0.0))).clicked() {
                            wish = Some(Wish::Shape(n, **kind));
                        }
                    }
                    ui.end_row();
                }
            });
        });

        if on {
            let strip = Rect::from_min_max(pos2(card.min.x + 8.0, rect.max.y - 2.0), card.max - vec2(5.0, 4.0));
            let levels = self.project.echoes(n);
            ui.scope_builder(UiBuilder::new().max_rect(strip).layout(Layout::left_to_right(Align::Center)), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                ui.label(RichText::new("Grows on itself").size(12.0).color(look().dim));
                let small = |text: &str| Button::new(RichText::new(text).strong()).fill(look().active).min_size(vec2(22.0, 20.0));
                if ui.add_enabled(!levels.is_empty(), small("−")).on_hover_text("One level less").clicked() {
                    wish = levels.last().map(|l| Wish::Delete(*l));
                }
                let count = match levels.len() {
                    0 => "no levels".to_owned(),
                    1 => "1 level".to_owned(),
                    l => format!("{l} levels"),
                };
                // As wide for any count, so the + stays under the pointer.
                ui.add_sized(vec2(56.0, 20.0), Label::new(RichText::new(count).size(12.0)));
                if ui.add_enabled(room, small("+")).on_hover_text("One level more: every copy of the last level sprouts the whole pattern again").on_disabled_hover_text(&full).clicked() {
                    wish = Some(Wish::Level(n));
                }
            });
        }
        if r.clicked() && wish.is_none() {
            self.object = n;
            self.map = 0;
        }
        wish
    }

    /// What the object takes over from the one it grows on.
    fn following(&mut self, ui: &mut Ui) {
        let n = self.object;
        let Some(parent) = self.project.parent_of(n) else { return };
        let name = self.object_name(parent);
        let mut follows = self.project.follows(n);
        ui.add_space(6.0);
        let help = format!("On: it turns, shrinks and moves with {name}.\nOff: the changes of {name} and all above it stop here, and it only keeps its place on every copy. What grows on this object follows this object.");
        let toggled = ui.checkbox(&mut follows, RichText::new("Follows parent").strong()).on_hover_text(help).changed();
        let o = &mut self.project.objects[n - 1];
        let mut still = o.takes_moves;
        if toggled {
            (o.takes_turn, o.takes_size, o.takes_moves) = (follows, follows, follows);
        } else if !follows {
            ui.horizontal(|ui| {
                ui.label(RichText::new("but takes its").size(12.0).color(look().dim));
                ui.checkbox(&mut o.takes_turn, "Turn").on_hover_text("Off: it stays upright however the parent turns, like the cabins of a Ferris wheel");
                ui.checkbox(&mut o.takes_size, "Size").on_hover_text("Off: it is equally big on large and small copies");
                ui.checkbox(&mut o.takes_moves, "Moves").on_hover_text("Off: it stays where the parent was when it grew in, while the parent goes on moving");
            });
        }
        still &= !o.takes_moves;
        if !self.project.follows(n) {
            self.letting_go(ui, &name);
        } else if toggled {
            self.project.set_grip(n, None, None);
        }
        // Let go of a parent that comes later, it would be there before it.
        if still {
            let line = std::iter::successors(Some(parent), |p| self.project.parent_of(*p));
            let first = line.filter_map(|p| self.project.stay_of(p).0).max();
            let (arrives, leaves) = self.project.stay_of(n);
            if first > arrives {
                self.project.set_stay(n, first, leaves);
            }
        }
    }

    /// The moves in which an object slowly lets go of its parent and takes hold again.
    fn letting_go(&mut self, ui: &mut Ui, parent: &str) {
        let n = self.object;
        let moves = self.project.keyframes.items.len();
        let was = self.project.grip_of(n);
        let (mut lets_go, mut returns) = was;
        let width = ui.available_width();
        let go = |m: usize| format!("Slowly lets go during Move {}", m + 1);
        let hold = |m: usize| format!("Takes hold again during Move {}", m + 1);
        ComboBox::from_id_salt("lets go").width(width).selected_text(lets_go.map_or("Loose from the start".into(), go)).show_ui(ui, |ui| {
            ui.selectable_value(&mut lets_go, None, "Loose from the start");
            (0..moves).for_each(|m| drop(ui.selectable_value(&mut lets_go, Some(m), go(m))));
        }).response.on_hover_text(format!("Until then it follows {parent} in everything, and during that move it comes free little by little"));
        let first = lets_go.map_or(0, |l| l + 1);
        if first < moves {
            ComboBox::from_id_salt("holds").width(width).selected_text(returns.map_or("Stays loose".into(), hold)).show_ui(ui, |ui| {
                ui.selectable_value(&mut returns, None, "Stays loose");
                (first..moves).for_each(|m| drop(ui.selectable_value(&mut returns, Some(m), hold(m))));
            });
        }
        if (lets_go, returns) != was {
            self.project.set_grip(n, lets_go, returns);
        }
    }

    /// What the copies of the chosen object leave behind.
    fn trail(&mut self, ui: &mut Ui) {
        heading(ui, "Trail");
        let mut chosen = None;
        let now = self.project.shape_of(self.object).tail.style;
        let about = [
            "Leaves nothing behind",
            "A glowing tail behind every copy, thinning out like a comet's",
            "Draws the way of every copy from the start and keeps it",
            "Threads from copy to copy, drawn again and again as they move. A single copy is tied to what it grows on.",
            "Fainter and smaller pictures of itself, where it was before",
        ];
        grid(ui, 5, 0.6, TailStyle::ALL.len(), |ui, size, i| {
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
            if now == TailStyle::None && style != TailStyle::None && self.project.material.glow == 0.0 {
                self.project.material.glow = 0.5;
            }
            self.project.shape_mut(self.object).tail.style = style;
        }
        let tail = &mut self.project.shape_mut(self.object).tail;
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
        slider(ui, "Glow", &mut self.project.material.glow, 0.0..=2.0, 0.0, "", "Light bleeding out of bright areas, in the whole scene. The same as under Material.");
        if gives {
            let m = &mut self.project.material;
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
    fn wave(&mut self, ui: &mut Ui) {
        heading(ui, "Wave");
        let n = self.object;
        let wave = &mut self.project.shape_mut(n).wave;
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
        if !crate::ifs::has_order(&self.project, n) {
            note(ui, "There is only one copy, so nothing can run through it. Raise Copies under Start.");
        } else if !self.project.waves(n) {
            note(ui, "It runs through what the moves change about this object: select a move and change its Turn, Facing, Move or Scale.");
        }
    }

    /// What the chosen object does to the copies of others.
    fn magnet(&mut self, ui: &mut Ui) {
        heading(ui, "Magnet");
        let n = self.object;
        let now = self.project.shape_of(n).magnet.does;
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
            self.project.shape_mut(n).magnet.does = does;
        }
        let m = &mut self.project.shape_mut(n).magnet;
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

        let p = &self.project;
        let felt = p.listed().any(|o| crate::magnet::reaches(p, n, o));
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
        note(ui, "Hide the object with its eye and an unseen hand does the work. Start and every move can switch it on or off on the right.");
    }

    /// A curve the object travels on.
    fn path_controls(&mut self, ui: &mut Ui) {
        heading(ui, "Path");
        let n = self.object;
        let had = self.project.shape_of(n).path.points.len();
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
                let reach = (self.project.camera.distance * 0.32).clamp(0.5, 100.0);
                let path = &mut self.project.shape_mut(n).path;
                (path.points, path.closed) = crate::path::curve(kind, reach);
                self.drawing = None;
            }
        });
        ui.horizontal(|ui| {
            let on = self.drawing.is_some();
            if ui.selectable_label(on, if on { "Drawing: drag in the 3D view" } else { "Draw your own" }).on_hover_text("Then hold the mouse button and draw in the 3D view. End near the start for a closed path.").clicked() {
                self.drawing = if on { None } else { Some(vec![]) };
                if !on {
                    self.show_selection();
                }
            }
        });
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.draw_flat, true, "On the ground").on_hover_text("Draw flat, seen from above");
            ui.selectable_value(&mut self.draw_flat, false, "Facing me").on_hover_text("Draw upright, as on a sheet of glass in front of you");
        });
        self.set_off(n, had);
        if self.project.shape_of(n).path.points.len() < 2 {
            return;
        }
        let point = self.bend.0;
        let path = &mut self.project.shape_mut(n).path;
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
                self.bend.0 = i + 1;
            }
            if ui.add_enabled(path.points.len() > 2, Button::new("Remove point")).clicked() {
                path.points.remove(point.min(path.points.len() - 1));
                self.bend.0 = point.saturating_sub(1);
            }
            if ui.button("No path").clicked() {
                *path = Route::default();
            }
        });
        if self.project.shape_of(n).path.points.is_empty() {
            // Nor any travelling.
            self.project.travels_mut(n).for_each(|t| *t = 0.0);
            return;
        }
        note(ui, "Drag the dots in the 3D view to bend it. How far each move travels is on the right, under Along the path.");
    }

    /// Let an object that just got its first path travel all of it.
    pub(super) fn set_off(&mut self, n: usize, had: usize) {
        if had >= 2 || self.project.shape_of(n).path.points.len() < 2 || self.project.travels_mut(n).any(|t| *t != 0.0) {
            return;
        }
        let whole: f32 = self.project.keyframes.items.iter().map(|k| k.duration).sum();
        let parts: Vec<f32> = self.project.keyframes.items.iter().map(|k| k.duration / whole).collect();
        self.project.travels_mut(n).skip(1).zip(parts).for_each(|(t, part)| *t = part);
        self.bend = (0, None);
    }

    fn placement(&mut self, ui: &mut Ui) {
        let index = self.object - 1;
        self.following(ui);
        heading(ui, "Grows on");
        let own = self.project.family(self.object);
        let parent = self.project.objects[index].parent;
        let label = parent.map_or("Nothing, stands on its own".into(), |p| self.object_name(p));
        let mut on = parent;
        ComboBox::from_id_salt("parent").width(ui.available_width()).selected_text(label).show_ui(ui, |ui| {
            ui.selectable_value(&mut on, None, "Nothing, stands on its own");
            for n in self.project.listed().filter(|n| !own.contains(n)) {
                ui.selectable_value(&mut on, Some(n), self.object_name(n));
            }
        });
        if on != parent
            && let Some(numbers) = self.project.regrow(self.object, on)
        {
            self.renumber(&numbers);
            self.refit = true;
            return;
        }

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

/// An open eye, or a closed one.
fn eye(p: &Painter, at: Pos2, open: bool, color: Color32) {
    let stroke = Stroke::new(1.4, color);
    let lid = |way: f32| -> Vec<Pos2> { (0..=12).map(|i| i as f32 / 6.0 - 1.0).map(|x| at + vec2(x * 8.0, way * 4.6 * (1.0 - x * x))).collect() };
    p.add(epaint::Shape::line(lid(1.0), stroke));
    if open {
        p.add(epaint::Shape::line(lid(-1.0), stroke));
        p.circle_filled(at, 2.4, color);
    } else {
        for x in [-0.6, 0.0, 0.6_f32] {
            let from = at + vec2(x * 8.0, 4.6 * (1.0 - x * x));
            p.line_segment([from, from + vec2(x * 3.0, 3.0)], stroke);
        }
    }
}

/// A magnet in the middle and what it does to a few copies.
fn magnet_picture(p: &Painter, r: Rect, does: Force, color: Color32) {
    let r = r.with_max_y(r.max.y - 12.0);
    let (c, unit) = (r.center() + vec2(0.0, 2.0), r.height() * 0.11);
    let faint = color.gamma_multiply(0.55);
    if does != Force::None {
        p.circle_filled(c, unit * 1.3, color);
    }
    for i in -4..=4i32 {
        for j in -1..=1i32 {
            if (i, j) == (0, 0) && does != Force::None {
                continue;
            }
            let v = vec2(i as f32 * 2.1, j as f32 * 2.6) * unit;
            let far = v.length() / unit;
            let near = (1.0 - (far / 8.0).powi(2)).max(0.0).powi(2);
            let mut dot = unit * 0.5;
            let at = match does {
                Force::None | Force::Face => v,
                Force::Pull => v * (1.0 - near * (1.0 - 2.0 / far).max(0.0)),
                Force::Push => v * (1.0 + 3.0 * near / far),
                Force::Swirl => eframe::egui::emath::Rot2::from_angle(near * 1.6) * v,
                Force::Swell => {
                    dot *= 1.0 + 1.3 * near;
                    v
                }
            };
            if does == Force::Face {
                let d = v.normalized() * unit * 0.9;
                p.line_segment([c + at + d, c + at - d], Stroke::new(1.6, faint));
                p.circle_filled(c + at - d, unit * 0.4, color);
            } else {
                p.circle_filled(c + at, dot, faint);
            }
        }
    }
}

/// A small drawing of each kind of trail.
fn trail_picture(p: &Painter, r: Rect, style: TailStyle, color: Color32) {
    let at = |t: f32| r.lerp_inside(vec2(0.14 + 0.68 * t, 0.72 - 0.44 * (t * std::f32::consts::PI * 0.62).sin()));
    let ball = |t: f32, k: f32, c: Color32| {
        p.circle_filled(at(t), r.height() * 0.13 * k, c);
    };
    const N: usize = 16;
    let line = |wide: &dyn Fn(f32) -> f32| {
        for i in 0..N {
            let (a, b) = (i as f32 / N as f32, (i + 1) as f32 / N as f32);
            p.line_segment([at(a), at(b)], Stroke::new(wide(b), color));
        }
    };
    match style {
        TailStyle::None => {}
        TailStyle::Tail => line(&|t| 3.4 * t * t + 0.2),
        TailStyle::Path => line(&|_| 1.4),
        TailStyle::Strings => (0..=8).for_each(|i| {
            let t = i as f32 / 8.0;
            p.line_segment([at(t), r.lerp_inside(vec2(0.3 + 0.55 * t, 0.9))], Stroke::new(0.9, color));
        }),
        TailStyle::Echoes => (0..4).for_each(|i| ball(i as f32 * 0.25, 0.45 + 0.13 * i as f32, color.gamma_multiply(0.2 + 0.15 * i as f32))),
    }
    ball(1.0, 1.0, color);
}
