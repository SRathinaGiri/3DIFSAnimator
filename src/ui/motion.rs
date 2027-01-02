//! The timeline at the bottom and the pose inspector on the right.

use super::{App, Show, style::*};
use crate::project::*;
use crate::timeline;
use eframe::egui::*;

const MIN_BLOCK: f32 = 46.0;

/// How dust flies.
fn flying(ui: &mut Ui, s: &mut Scatter) {
    let d = Scatter::default();
    let about = ["Out in all directions", "Around the middle like a whirlwind, and it keeps circling", "Blown away to one side", "Crumbles to the ground like sand"];
    ui.horizontal(|ui| {
        for (way, about) in ScatterWay::ALL.iter().zip(about) {
            ui.selectable_value(&mut s.way, *way, way.label()).on_hover_text(about);
        }
    });
    slider(ui, "Reach", &mut s.reach, 0.1..=4.0, d.reach, "x", "How far the pieces go, compared with the whole form");
    slider(ui, "Grain", &mut s.grain, 0.1..=3.0, d.grain, "x", "Size of the pieces once they fly");
}

impl App {
    fn add_move(&mut self, at: usize, item: Keyframe) {
        self.project.keyframes.items.insert(at, item);
        self.project.sanitize();
        self.select(Some(at));
    }

    pub(super) fn delete_move(&mut self) {
        if let Some(i) = self.selected
            && self.project.keyframes.items.len() > 1
        {
            self.project.remove_move(i);
            self.select(i.checked_sub(1));
        }
    }

    pub(super) fn timeline_panel(&mut self, ui: &mut Ui) {
        let total = timeline::total_frames(&self.project);
        ui.horizontal(|ui| {
            if ui.add_sized([72.0, 26.0], Button::new(RichText::new(if self.playing { "Pause" } else { "Play" }).strong())).on_hover_text("Space").clicked() {
                self.toggle_play();
            }
            if ui.button("To start").on_hover_text("Home").clicked() {
                self.scrub(0);
            }
            let fps = self.project.animation.fps;
            ui.label(RichText::new(format!("{:.2} s", self.frame as f32 / fps)).monospace());
            ui.label(RichText::new(format!("frame {} of {total}", self.frame + 1)).color(look().dim).size(12.0));
            ui.separator();
            ui.add(DragValue::new(&mut self.project.animation.fps).range(1.0..=120.0).speed(0.2).max_decimals(0).suffix(" fps"));
            ui.checkbox(&mut self.project.animation.seamless_loop, "Seamless loop")
                .on_hover_text("Skip the repeated last frame, for animations that end where they began");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let count = self.project.keyframes.items.len();
                if let Some(i) = self.selected {
                    if ui.add_enabled(count > 1, Button::new("Delete")).clicked() {
                        self.delete_move();
                    }
                    if ui.button("Duplicate").clicked() {
                        self.add_move(i + 1, self.project.keyframes.items[i].clone());
                    }
                    if ui.button("Reverse").on_hover_text("Add a move that undoes this one, so the animation returns").clicked() {
                        self.add_move(i + 1, reversed(&self.project, i));
                        if stays_changed(&self.project, i) {
                            self.say("This move shrinks something to nothing, which the new move cannot undo. Use a small size such as 0.01 instead of 0.", true);
                        }
                    }
                    if ui.add_enabled(i + 1 < count, Button::new(">")).on_hover_text("Move later").clicked() {
                        self.project.keyframes.items.swap(i, i + 1);
                        self.select(Some(i + 1));
                    }
                    if ui.add_enabled(i > 0, Button::new("<")).on_hover_text("Move earlier").clicked() {
                        self.project.keyframes.items.swap(i, i - 1);
                        self.select(Some(i - 1));
                    }
                }
            });
        });

        let (rect, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        let start_w = 86.0;
        let add_w = 74.0;
        let ruler_h = 20.0;
        let row = Rect::from_min_max(rect.min + vec2(0.0, ruler_h), rect.max);
        let track = Rect::from_min_max(row.min + vec2(start_w + 8.0, 0.0), row.max - vec2(add_w + 8.0, 0.0));

        // Short moves keep a grabbable width; the rest share what is left by duration.
        let durations: Vec<f32> = self.project.keyframes.items.iter().map(|k| k.duration).collect();
        let sum: f32 = durations.iter().sum();
        let floor = MIN_BLOCK.min(track.width() / durations.len() as f32);
        let spare = (track.width() - floor * durations.len() as f32).max(0.0);
        let mut x = track.left();
        let blocks: Vec<Rect> = durations
            .iter()
            .map(|d| {
                let w = floor + spare * d / sum;
                let r = Rect::from_min_size(pos2(x, track.top()), vec2(w, track.height()));
                x += w;
                r
            })
            .collect();
        let starts: Vec<u32> = (0..=durations.len()).map(|i| timeline::segment_start(&self.project, i)).collect();
        let x_of = |frame: u32| {
            let i = starts[1..].iter().position(|s| frame < *s).unwrap_or(blocks.len() - 1);
            let t = (frame - starts[i]) as f32 / (starts[i + 1] - starts[i]) as f32;
            blocks[i].left() + blocks[i].width() * t.min(1.0)
        };

        // Ruler and scrubbing.
        let ruler = Rect::from_min_max(pos2(track.left(), rect.top()), pos2(track.right(), track.top()));
        let scrub = ui.interact(ruler.expand2(vec2(6.0, 0.0)), ui.scope_id().with("ruler"), Sense::click_and_drag());
        if let Some(p) = scrub.interact_pointer_pos() {
            let i = blocks.iter().position(|b| p.x < b.right()).unwrap_or(blocks.len() - 1);
            let t = ((p.x - blocks[i].left()) / blocks[i].width()).clamp(0.0, 1.0);
            let frame = starts[i] as f32 + t * (starts[i + 1] - starts[i]) as f32;
            self.scrub((frame.round() as u32).min(total - 1));
        }
        let painter = ui.painter().clone();
        painter.rect_filled(Rect::from_min_max(ruler.left_center() - vec2(0.0, 2.0), ruler.right_center() + vec2(0.0, 2.0)), 2.0, look().line);
        if let Some(song) = crate::music::of(&self.project.view.audio_file) {
            let a = &self.project.animation;
            for (i, b) in blocks.iter().enumerate() {
                let second = |f: u32| crate::music::second(a, self.project.music.start, f as f32);
                let count = (b.width() / 3.0) as usize;
                for (k, v) in song.outline(MusicPart::Volume, second(starts[i]), second(starts[i + 1]), count).iter().enumerate() {
                    let at = pos2(b.left() + (k as f32 + 0.5) * b.width() / count as f32, ruler.center().y);
                    painter.line_segment([at - vec2(0.0, v * 8.0), at + vec2(0.0, v * 8.0)], Stroke::new(1.5, look().accent.gamma_multiply(0.45)));
                }
            }
        }
        let mut seconds = 0.0;
        for (b, d) in blocks.iter().zip(&durations) {
            seconds += d;
            painter.text(pos2(b.right(), ruler.center().y), Align2::CENTER_CENTER, format!("{seconds:.1}"), FontId::proportional(10.0), look().dim);
        }

        // Starting pose.
        let start_rect = Rect::from_min_size(row.min, vec2(start_w, row.height()));
        if self.block(ui, start_rect, None, "Start") {
            self.select(None);
        }

        for (i, b) in blocks.iter().enumerate() {
            let b = b.shrink2(vec2(2.0, 0.0));
            let label = format!("Move {}", i + 1);
            if self.block(ui, b, Some(i), &label) {
                self.select(Some(i));
            }
            // Drag the right edge to change the duration.
            let edge = Rect::from_center_size(b.right_center(), vec2(10.0, b.height()));
            let r = ui.interact(edge, ui.scope_id().with(("edge", i)), Sense::drag()).on_hover_and_drag_cursor(CursorIcon::ResizeHorizontal);
            if r.dragged() {
                let k = &mut self.project.keyframes.items[i];
                k.duration = (k.duration * (1.0 + r.drag_delta().x / 140.0)).clamp(0.1, 600.0);
            }
            if r.hovered() || r.dragged() {
                painter.rect_filled(Rect::from_center_size(b.right_center(), vec2(3.0, b.height() - 8.0)), 1.5, look().accent);
            }
        }

        let add = Rect::from_min_size(pos2(track.right() + 8.0, row.top()), vec2(add_w, row.height()));
        if ui.put(add, Button::new(RichText::new("+ Move").size(13.0))).on_hover_text("Add a move after the last one, then pose it in the 3D view").clicked() {
            self.add_move(durations.len(), Keyframe { duration: 2.0, easing: Easing::InOut, ..Keyframe::default() });
        }

        let x = if self.show == Show::Selection && !self.playing {
            self.selected.map_or(track.left(), |i| blocks.get(i).map_or(track.right(), |b| b.right()))
        } else {
            x_of(self.frame.min(total - 1))
        };
        painter.line_segment([pos2(x, ruler.center().y), pos2(x, track.bottom())], Stroke::new(2.0, look().strong));
        painter.circle_filled(pos2(x, ruler.center().y), 6.0, look().strong);
    }

    /// One pose on the timeline: its picture, name and easing curve.
    fn block(&mut self, ui: &mut Ui, rect: Rect, index: Option<usize>, label: &str) -> bool {
        let r = ui.interact(rect, ui.scope_id().with(("pose", index)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        r.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
        let on = self.selected == index && !self.playing && self.show == Show::Selection;
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 7.0, if r.hovered() { look().hover } else { look().card });

        let pose = timeline::arrived(&self.project, index);
        let q = &self.project;
        let forms: Vec<_> = (0..=q.objects.len()).flat_map(|n| q.forms_before(n, index.map_or(0, |i| i + 1)).pop()).map(|s| (s.kind, s.says)).collect();
        let sig = super::thumbs::signature(&(forms, &q.shape, &q.objects, q.hide_main, &q.material, &pose.transform, &pose.objects, &pose.camera, q.view.background_color, (q.needs_history() || (0..=q.objects.len()).any(|n| q.stages(n).len() > 1)).then_some((&q.keyframes, &q.transform, pose.frame))));
        let picture_w = (rect.height() * 1.375).min(rect.width());
        let picture = Rect::from_min_size(rect.right_top() - vec2(picture_w, 0.0), vec2(picture_w, rect.height()));
        let project = &self.project;
        let make = || {
            let mut q = project.clone();
            q.hold(&pose);
            let mut q = super::thumbs::miniature(q);
            if q.view.background_color == look().picture {
                let [r, g, b, _] = look().card.to_array();
                q.view.background_color = [r, g, b];
            }
            (q, pose)
        };
        let key = index.map_or("pose-start".to_owned(), |i| format!("pose{i}"));
        if let Some(id) = self.thumbs.get(ui.ctx(), &self.state, &key, sig, make) {
            // Fill the block, trimming the picture's sides if it is narrow.
            let u = 0.5 * picture.width() / (picture.height() * 1.375).max(1.0);
            let uv = Rect::from_min_max(pos2(0.5 - u, 0.0), pos2(0.5 + u, 1.0));
            p.add(epaint::RectShape::filled(picture.shrink(2.0), 5.0, Color32::WHITE).with_texture(id, uv));
        }
        if let Some(i) = index {
            let k = &self.project.keyframes.items[i];
            let space = Rect::from_min_max(rect.min + vec2(10.0, 24.0), pos2(picture.left() - 8.0, rect.max.y - 10.0));
            if space.width() > 24.0 {
                curve(&p, space, k.easing, Stroke::new(1.8, look().accent.gamma_multiply(0.8)));
            }
        }
        if index.is_none() {
            p.rect_filled(Rect::from_min_size(rect.min + vec2(3.0, 3.0), vec2(40.0, 19.0)), 4.0, look().card.gamma_multiply(0.85));
        }
        let name = p.text(rect.left_top() + vec2(8.0, 5.0), Align2::LEFT_TOP, label, FontId::proportional(11.5), look().text);
        if let Some(i) = index {
            let seconds = format!("{:.1} s", self.project.keyframes.items[i].duration);
            p.text(name.right_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, seconds, FontId::proportional(10.5), look().dim);
        }
        let stroke = if on { Stroke::new(2.0, look().accent) } else { Stroke::new(1.0, look().line) };
        p.rect_stroke(rect, 7.0, stroke, StrokeKind::Inside);
        r.clicked()
    }

    pub(super) fn pose_panel(&mut self, ui: &mut Ui) {
        ui.add_space(2.0);
        ui.label(RichText::new(self.selected.map_or("Start".to_owned(), |i| format!("Move {}", i + 1))).size(17.0).strong());
        note(ui, if self.selected.is_none() { "How the animation begins" } else { "What changes during this move" });
        self.eyes(ui);
        self.bending = false;
        self.alike(|app| app.focused(|app| app.pose_controls(ui)));
        ui.add_space(12.0);
    }

    /// Choose what the copies melt into during a move.
    fn becomes(&mut self, ui: &mut Ui, index: usize) {
        if self.project.is_guest(0) {
            return;
        }
        heading(ui, "Shape");
        let now = self.project.keyframes.items[index].config.transform.becomes;
        let before = self.project.forms_before(0, index).pop().map(|s| s.kind).unwrap_or_default();
        let title = now.map_or(format!("Stays {}", before.label()), |k| format!("{} becomes {}", before.label(), k.label()));
        let mut choice = now;
        let wide = ui.available_width();
        let button = ui.add_sized([wide, 26.0], Button::selectable(now.is_some(), title)).on_hover_text("Every copy melts into another shape during this move. Use a wave in the Objects tab to let it run through the copies.");
        Popup::menu(&button).close_behavior(PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            ui.set_width(wide.max(270.0));
            if ui.selectable_label(now.is_none(), format!("Stay {}", before.label())).clicked() {
                choice = None;
                ui.close();
            }
            ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
                if let Some(kind) = self.shape_tiles(ui, now) {
                    choice = Some(kind);
                    ui.close();
                }
            });
        });
        self.project.keyframes.items[index].config.transform.becomes = choice;
        self.words_become(ui, index);
    }

    /// Let the copies come apart and together again.
    fn scatter(&mut self, ui: &mut Ui, selected: Option<usize>) {
        let state = selected.map(|i| timeline::state_before(&self.project, i).transform);
        let (before, earlier) = state.map_or((0.0, Scatter::default()), |s| (s.scatter, s.flight()));
        let t = match selected {
            None => &mut self.project.transform,
            Some(i) => &mut self.project.keyframes.items[i].config.transform,
        };
        heading(ui, "Scatter and gather");
        let choices: &[(&str, f32, &str)] = if selected.is_none() {
            &[("Whole", 0.0, "The animation begins with whole copies"), ("Scattered", 1.0, "The animation begins with dust. Let a later move gather it.")]
        } else {
            &[("Leave", 0.0, "Whole copies stay whole, and dust stays dust and drifts"), ("Scatter", 1.0, "Every copy bursts into dust"), ("Gather", -1.0, "The dust comes together again, in whatever form the copies have by then")]
        };
        ui.horizontal(|ui| {
            for (label, value, about) in choices {
                if ui.selectable_label(t.scatter == 0.0 && *value == 0.0 || t.scatter * value > 0.0, *label).on_hover_text(*about).clicked() {
                    t.scatter = *value;
                }
            }
        });
        if t.scatter != 0.0 {
            let sign = t.scatter.signum();
            let mut much = t.scatter.abs();
            if slider(ui, "How much", &mut much, 0.02..=1.0, 1.0, "", "Below 1 only part of the pieces leave, or come back") {
                t.scatter = much * sign;
            }
        }
        if t.scatter < 0.0 && before <= 0.0 {
            note(ui, "Nothing is scattered before this move, so there is nothing to gather. Let an earlier move scatter it.");
        }
        // Only where something is in the air, or the music may throw it there.
        let dances = self.project.shape.dance.scatter.amount > 0.0 && !self.project.view.audio_file.is_empty();
        if t.scatter <= 0.0 && before <= 0.0 && !dances && t.flies.is_none() {
            return;
        }
        let own = t.flies.is_some();
        let mut s = t.flies.unwrap_or(earlier);
        flying(ui, &mut s);
        // What is the same as before goes on following it.
        t.flies = (s != earlier).then_some(s);
        if selected.is_none() {
            note(ui, "Every move goes on like this until one chooses another way.");
        } else if !own {
            note(ui, "As in the moves before. Choose another way here to change it from this move on.");
        } else if ui.button("As before").on_hover_text("Fly as in the moves before this one").clicked() {
            t.flies = None;
        }
    }

    /// Switch the chosen magnet on or off.
    pub(super) fn magnet_works(&mut self, ui: &mut Ui, selected: Option<usize>) {
        if self.project.shape.magnet.does == Force::None {
            return;
        }
        let before = selected.map_or(0.0, |i| timeline::state_before(&self.project, i).transform.rest);
        let t = match selected {
            None => &mut self.project.transform,
            Some(i) => &mut self.project.keyframes.items[i].config.transform,
        };
        if selected.is_some() && before == 0.0 && t.rest == 0.0 {
            // Only one that rests needs waking; to end a force there is None above.
            return;
        }
        heading(ui, "Resting magnet");
        let choices: &[(&str, f32, &str)] = if selected.is_none() {
            &[("Works", 0.0, "Its force is there from the beginning"), ("Rests", 1.0, "It has no force until a move wakes it")]
        } else {
            &[("Leave", 0.0, "It goes on as before"), ("Wake", -1.0, "Its force comes up during this move"), ("Rest", 1.0, "Its force fades during this move, and the copies go back to their places")]
        };
        ui.horizontal(|ui| {
            for (label, value, about) in choices {
                if ui.selectable_label(t.rest == 0.0 && *value == 0.0 || t.rest * value > 0.0, *label).on_hover_text(*about).clicked() {
                    t.rest = *value;
                }
            }
        });
        if t.rest < 0.0 && before <= 0.0 {
            note(ui, "It works already before this move. Let it rest under Start or in an earlier move.");
        }
    }

    fn pose_controls(&mut self, ui: &mut Ui) {
        let selected = self.selected;
        let (pose, moves) = ((self.project.transform, self.project.camera), self.project.keyframes.items.clone());
        if let Some(i) = selected {
            let k = &mut self.project.keyframes.items[i];
            heading(ui, "Timing");
            slider_with(ui, "Length", &mut k.duration, 1.0, "Seconds this move takes", |v| {
                Slider::new(v, 0.1..=30.0).logarithmic(true).suffix(" s").max_decimals(1).clamping(SliderClamping::Never)
            });
            grid(ui, 5, 0.6, Easing::ALL.len(), |ui, size, n| {
                let e = Easing::ALL[n];
                let name = ["Even", "Start slow", "End slow", "Both", "Smooth", "Over", "Spring", "Bounce", "Hold"][n];
                let r = tile(ui, size, "", k.easing == e, |p, r, hover| {
                    let room = Rect::from_min_max(r.min + vec2(6.0, 8.0), r.max + vec2(-6.0, 5.0));
                    curve(p, room, e, Stroke::new(1.8, if hover || k.easing == e { look().accent } else { look().dim }));
                });
                if r.on_hover_text(name).clicked() {
                    k.easing = e;
                }
            });
        }

        if let Some(i) = selected.filter(|i| !self.project.eye(0, Some(*i))) {
            ui.add_space(8.0);
            let t = self.project.step_of(0, i);
            let kept = if t.hidden && (t.enters.is_some() || t.leaves.is_some()) { " Its entry and exit are kept until then." } else { "" };
            note(ui, &format!("This object is not in Move {}. Open its eye above to bring it in.{kept}", i + 1));
            self.waiting(ui, i);
        } else {
            self.object_controls(ui, selected);
        }
        self.camera_controls(ui, selected);
        // Edits here are about the selected pose, so bring it into view.
        if pose != (self.project.transform, self.project.camera) || moves != self.project.keyframes.items {
            self.show_selection();
        }
    }

    /// How the object comes into the move.
    fn entry(&mut self, ui: &mut Ui, index: usize) {
        if !self.project.can_enter(0, index) {
            self.waiting(ui, index);
            return;
        }
        heading(ui, "Entry");
        let was = self.project.entry_of(0, index);
        let mut now = was;
        ui.push_id("entry", |ui| self.passage(ui, index, &mut now, None));
        if now != was {
            self.project.set_entry(0, index, now);
        }
    }

    /// Show that a move has an entry or an exit that cannot take place now.
    fn waiting(&mut self, ui: &mut Ui, index: usize) {
        let text = match self.project.waits(0, index) {
            (true, _) => "This move has an entry for this object, but it is there already. The entry is used again once the object leaves in an earlier move.",
            (_, true) => "This move has an exit for this object, but it is not there. The exit is used again once the object comes in.",
            _ => return,
        };
        ui.add_space(6.0);
        note(ui, text);
        if ui.button("Remove it").clicked() {
            self.project.drop_waiting(0, index);
        }
    }

    /// How the object goes at the end of the move, if it does.
    fn exit(&mut self, ui: &mut Ui, index: usize) {
        heading(ui, "Exit");
        let was = self.project.step_of(0, index).leaves;
        let mut now = was.unwrap_or_default();
        let mut stays = was.is_none();
        ui.push_id("exit", |ui| self.passage(ui, index, &mut now, Some(&mut stays)));
        let now = (!stays).then_some(now);
        if now != was {
            self.project.set_exit(0, index, now);
        }
    }

    /// What an entry or an exit does, several things together if wanted. Only an
    /// exit has the choice to stay.
    fn passage(&self, ui: &mut Ui, index: usize, p: &mut Passage, mut stays: Option<&mut bool>) {
        let key = &self.project.keyframes.items[index];
        let (names, about) = if stays.is_some() {
            (Passage::EXITS, [
                "It is gone once this move is over",
                "It shrinks to nothing",
                "It becomes more and more see-through",
                "It turns while it goes",
                "It flies out of the picture",
                "It bursts into dust",
                "Its copies go one after another, the last one first",
            ])
        } else {
            (Passage::ENTRIES, [
                "It is there from the first picture of this move",
                "It grows from nothing to its full size",
                "It is see-through at first",
                "It turns into its place",
                "It flies in from outside the picture",
                "It comes together out of dust",
                "Its copies come one after another",
            ])
        };
        ui.horizontal_wrapped(|ui| {
            if let Some(stays) = &mut stays
                && ui.selectable_label(**stays, "Stays").on_hover_text("It is there in the next move too").clicked()
            {
                **stays = true;
            }
            let going = stays.as_ref().is_none_or(|s| !**s);
            for (what, (name, about)) in names.iter().zip(about).enumerate() {
                let on = going && p.does(what);
                if !ui.selectable_label(on, *name).on_hover_text(about).clicked() {
                    continue;
                }
                if !going {
                    p.set(0, true);
                }
                p.set(what, what == 0 || !on);
                if what == 5 && !on {
                    p.dust = Some(timeline::state_before(&self.project, index).transform.flight());
                }
                if let Some(stays) = &mut stays {
                    **stays = false;
                }
            }
        });
        if p.is_cut() || stays.as_ref().is_some_and(|s| **s) {
            return;
        }
        if p.fly != Side::None {
            ui.horizontal_wrapped(|ui| {
                ui.label(if stays.is_some() { "To" } else { "From" });
                for side in &Side::ALL[1..] {
                    ui.selectable_value(&mut p.fly, *side, side.label());
                }
            });
            slider(ui, "Distance", &mut p.far, 0.1..=4.0, 1.0, "x", "At 1 it is just out of the picture, as the camera stands then");
        }
        if p.turn != 0.0 {
            let mut turn = p.turn;
            if slider(ui, "Turn", &mut turn, -720.0..=720.0, 180.0, "\u{b0}", "How far it turns about its upright axis") {
                // At 0 it would be switched off and the slider gone.
                p.turn = if turn == 0.0 { 1.0 } else { turn };
            }
        }
        if let Some(dust) = &mut p.dust {
            flying(ui, dust);
        }
        let mut seconds = p.part * key.duration;
        let help = if stays.is_some() { "Seconds it takes, at the end of this move" } else { "Seconds it takes, at the beginning of this move" };
        if slider(ui, "Takes", &mut seconds, 0.1_f32.min(key.duration)..=key.duration, key.duration, " s", help) {
            p.part = (seconds / key.duration).clamp(0.01, 1.0);
        }
        ComboBox::from_id_salt("pace").width(ui.available_width()).selected_text(p.easing.map_or("Pace of the move", |e| e.label())).show_ui(ui, |ui| {
            ui.selectable_value(&mut p.easing, None, "Pace of the move");
            for e in Easing::ALL.iter().filter(|e| **e != Easing::Hold) {
                ui.selectable_value(&mut p.easing, Some(*e), e.label());
            }
        });
    }

    fn object_controls(&mut self, ui: &mut Ui, selected: Option<usize>) {
        let made = self.project.shape_after(0, selected.map_or(0, |i| i + 1)).into_owned();
        let fractal = made.structure != StructureKind::None;
        let warped = match selected {
            None => made.warp != Warp::None,
            Some(i) => self.project.shape.warp != Warp::None || self.project.last_said(0, i, |t| t.bend).is_some(),
        };
        let on_path = self.project.shape.path.points.len() > 1;
        let morphs = warped || crate::equations::morphs(made.structure);
        let folds = made.fold_mode == FoldMode::PolyFold || self.project.shape.kind == ShapeKind::Petal;
        if let Some(i) = selected {
            self.entry(ui, i);
            self.becomes(ui, i);
        } else if !self.project.eye(0, None) {
            ui.add_space(4.0);
            note(ui, "Not there at the start. This is how it is when it first comes in.");
        }
        self.scatter(ui, selected);
        match selected {
            Some(i) => self.effects(ui, i),
            None => self.magnet_works(ui, None),
        }
        let link = &mut self.link_scale;
        let base = selected.is_none();
        let t = match selected {
            None => &mut self.project.transform,
            Some(i) => &mut self.project.keyframes.items[i].config.transform,
        };
        heading(ui, if base { "Each copy, compared with the last" } else { "Change to each copy" });
        if base {
            slider_with(ui, "Copies", &mut t.iterations, 12.0, "How many times the shape repeats", |v| {
                Slider::new(v, 1.0..=200.0).logarithmic(true).integer().clamping(SliderClamping::Never)
            });
        } else {
            slider_with(ui, "Add copies", &mut t.iterations, 0.0, "Copies gained or lost during this move", |v| {
                Slider::new(v, -60.0..=60.0).integer().clamping(SliderClamping::Never)
            });
        }
        if *link {
            let mut s = t.scale_x;
            if slider(ui, "Scale", &mut s, 0.5..=1.5, if base { 0.9 } else { 1.0 }, "x", "Below 1 each copy shrinks, above 1 it grows") {
                let k = if t.scale_x.abs() > 1e-3 { s / t.scale_x } else { 1.0 };
                t.scale_x = s;
                t.scale_y *= k;
                t.scale_z *= k;
            }
        } else {
            let most = if base { 5.0 } else { Transform::MOST };
            xyz(ui, "Scale", [&mut t.scale_x, &mut t.scale_y, &mut t.scale_z], 0.003, -most..=most, "", "Size of each copy compared with the last");
        }
        xyz(ui, "Turn", [&mut t.rotate_x, &mut t.rotate_y, &mut t.rotate_z], 0.3, -36000.0..=36000.0, "°", "Rotation added by each copy");
        xyz(ui, "Move", [&mut t.add_x, &mut t.add_y, &mut t.add_z], 0.01, -100.0..=100.0, "", "Distance from one copy to the next");
        ui.checkbox(link, "Keep proportions when scaling");
        if folds || t.raise != 0.0 || t.raise_step != 0.0 {
            slider(ui, "Raise", &mut t.raise, -90.0..=90.0, 0.0, "°", "Lift every copy from lying flat to upright. Opens and closes a flower.");
            slider(ui, "Raise more", &mut t.raise_step, -30.0..=30.0, 0.0, "°", "Extra lift from one copy to the next. No copy goes past upright.");
        }
        if fractal && !base {
            slider(ui, "Twist", &mut t.twist, -180.0..=180.0, 0.0, "°", "Turn every branch of the fractal");
            slider(ui, "Spread", &mut t.spread, 0.0..=3.0, 1.0, "x", "Pull branches apart or together");
        }
        if warped {
            slider(ui, "Warp", &mut t.warp, -3.0..=3.0, if base { 1.0 } else { 0.0 }, "", "Strength of the curved transformation");
        }
        if morphs {
            slider(ui, "Morph", &mut t.morph, -720.0..=720.0, 0.0, "°", "Carries the equation through its shapes. 360° comes back to the start.");
        }
        if on_path && base {
            heading(ui, "Along the path");
            slider(ui, "Begins at", &mut t.travel, 0.0..=1.0, 0.0, "", "Where on the path it is at the start. 1 is the end.");
        }
        heading(ui, if base { "The whole object" } else { "Turn the whole object" });
        xyz(ui, "Facing", [&mut t.turn_x, &mut t.turn_y, &mut t.turn_z], 0.5, -36000.0..=36000.0, "°", "Turns all copies together. You can also drag it in the 3D view: choose Object under the ball.");
        if !base {
            slider(ui, "Hue", &mut t.hue, -360.0..=360.0, 0.0, "°", "Shift the colours during this move");
        }
        if let Some(i) = selected {
            self.exit(ui, i);
        }
    }

    fn camera_controls(&mut self, ui: &mut Ui, selected: Option<usize>) {
        heading(ui, if selected.is_none() { "Camera" } else { "Camera movement" });
        match selected {
            None => {
                let c = &mut self.project.camera;
                slider_with(ui, "Distance", &mut c.distance, 12.0, "How far away the camera is", |v| {
                    Slider::new(v, 0.5..=200.0).logarithmic(true).max_decimals(1).clamping(SliderClamping::Never)
                });
                slider(ui, "Around", &mut c.azimuth, -180.0..=180.0, 35.0, "°", "Angle around the scene");
                slider(ui, "Above", &mut c.elevation, -90.0..=90.0, 20.0, "°", "Angle above the ground");
                slider(ui, "Lens", &mut c.fov, 10.0..=120.0, 60.0, "°", "Small is telephoto, large is wide-angle");
                xyz(ui, "Look at", [&mut c.center_x, &mut c.center_y, &mut c.center_z], 0.02, -500.0..=500.0, "", "Point the camera is aimed at");
            }
            Some(i) => {
                let m = &mut self.project.keyframes.items[i].config.camera_motion;
                let mut orbit = m.yaw_turns * 360.0;
                if slider(ui, "Orbit", &mut orbit, -720.0..=720.0, 0.0, "°", "How far to travel around the scene. 360° is a full circle.") {
                    m.yaw_turns = orbit / 360.0;
                }
                slider(ui, "Tilt", &mut m.pitch_delta, -90.0..=90.0, 0.0, "°", "Rise above or sink below");
                slider(ui, "Zoom", &mut m.zoom_delta, -20.0..=20.0, 0.0, "", "Negative moves closer");
                slider(ui, "Lens", &mut m.fov_delta, -60.0..=60.0, 0.0, "°", "Widen or narrow the view");
                xyz(ui, "Travel", [&mut m.pan_x, &mut m.pan_y, &mut m.pan_z], 0.02, -1000.0..=1000.0, "", "Shift the point the camera looks at");
                if ui.button("Keep the camera still").clicked() {
                    *m = CameraMotion::default();
                }
            }
        }
    }
}

/// Whether the move after this one fails to bring every size back.
fn stays_changed(p: &Project, index: usize) -> bool {
    let (before, after) = (timeline::state_before(p, index), timeline::state_before(p, index + 2));
    let sizes = |t: &Transform| [t.scale_x, t.scale_y, t.scale_z, t.spread];
    (0..=p.objects.len()).any(|n| sizes(before.of(n)).iter().zip(sizes(after.of(n))).any(|(a, b)| (a - b).abs() > 1e-3 * a.abs().max(1e-3)))
}

/// The move that takes the scene back to where `k` started.
fn reversed(p: &Project, index: usize) -> Keyframe {
    let k = &p.keyframes.items[index];
    let m = &k.config.camera_motion;
    // Some values stop at a limit, so only what really changed is undone.
    let from = timeline::state_before(p, index);
    let to = timeline::state_before(p, index + 1);
    // Taken from zero, as a plain minus makes -0 of 0.
    let back = |step: f32, from: f32, to: f32| if (to - from - step).abs() < 1e-3 { 0.0 - step } else { from - to };
    let inverse = |v: f32| if v.abs() < 1e-4 { 1.0 } else { 1.0 / v };
    let undo = |t: &Transform, (enters, leaves): (Option<Passage>, Option<Passage>), a: &Transform, b: &Transform| Transform {
        scale_x: inverse(t.scale_x),
        scale_y: inverse(t.scale_y),
        scale_z: inverse(t.scale_z),
        rotate_x: 0.0 - t.rotate_x,
        rotate_y: 0.0 - t.rotate_y,
        rotate_z: 0.0 - t.rotate_z,
        add_x: 0.0 - t.add_x,
        add_y: 0.0 - t.add_y,
        add_z: 0.0 - t.add_z,
        iterations: back(t.iterations, a.iterations, b.iterations),
        twist: 0.0 - t.twist,
        spread: inverse(t.spread),
        hue: 0.0 - t.hue,
        warp: 0.0 - t.warp,
        morph: 0.0 - t.morph,
        absent: if t.hidden || enters.is_some() || leaves.is_some() {
            0.0
        } else {
            back(t.absent, a.absent, b.absent)
        },
        // What a closed eye took away is there again.
        enters: if t.hidden { (a.absent <= GONE).then_some(Passage { less: a.absent, ..Passage::CUT }) } else { leaves.map(|l| Passage { turn: 0.0 - l.turn, less: enters.map_or(a.absent, |e| e.less), ..l }) },
        leaves: enters.map(|e| Passage { turn: 0.0 - e.turn, less: 0.0, ..e }),
        raise: 0.0 - t.raise,
        raise_step: 0.0 - t.raise_step,
        turn_x: 0.0 - t.turn_x,
        turn_y: 0.0 - t.turn_y,
        turn_z: 0.0 - t.turn_z,
        grip: back(t.grip, a.grip, b.grip),
        scatter: back(t.scatter, a.scatter, b.scatter),
        // Whatever was in the air already flies as it did.
        flies: (a.scatter > 0.0 && a.flight() != b.flight()).then(|| a.flight()),
        flew: None,
        hidden: false,
        absent_before: 0.0,
        passing: Passing::default(),
        veered: 0.0,
        rest: back(t.rest, a.rest, b.rest),
        travel: 0.0 - t.travel,
        becomes: None,
        says: Default::default(),
        form: 0.0,
        beat: Beat::default(),
        // What it was before is found below. Going back on a path needs no other one.
        tail: None,
        wave: None,
        magnet: None,
        surface: None,
        path: None,
        pattern: None,
        fractal: None,
        symmetry: None,
        bend: None,
        change: t.change,
        now: None,
    };
    let camera_motion = CameraMotion {
        zoom_delta: back(m.zoom_delta, from.camera.distance, to.camera.distance),
        pitch_delta: 0.0 - m.pitch_delta,
        yaw_turns: 0.0 - m.yaw_turns,
        pan_x: 0.0 - m.pan_x,
        pan_y: 0.0 - m.pan_y,
        pan_z: 0.0 - m.pan_z,
        fov_delta: back(m.fov_delta, from.camera.fov, to.camera.fov),
    };
    let undo = |n: usize, t: &Transform| {
        let was = p.forms_before(n, index).pop().filter(|_| t.changes_form());
        Transform { becomes: was.map(|w| w.kind).filter(|_| t.becomes.is_some()), says: was.map(|w| w.says).filter(|_| !t.says.is_empty()).unwrap_or_default(),
            tail: t.tail.map(|_| p.said_before(n, index, |t| t.tail, |s| s.tail)),
            wave: t.wave.map(|_| p.said_before(n, index, |t| t.wave, |s| s.wave)),
            magnet: t.magnet.map(|_| p.said_before(n, index, |t| t.magnet, |s| s.magnet)),
            surface: t.surface.map(|_| p.said_before(n, index, |t| t.surface, |s| s.surface)),
            ..undo(t, p.passages(n, index), from.of(n), to.of(n))
        }
    };
    // What was set anew is set back as a whole.
    let undo = |n: usize, t: &Transform| {
        let mut back = undo(n, t);
        if t.pattern.is_some() {
            back = Pattern::of(&Transform::default(), IterationRule::Repeat).onto(&back);
            back.pattern = Some(Pattern::of(from.of(n), p.shape_after(n, index).rule));
        }
        if t.bend.is_some() {
            back.warp = 0.0;
            back.bend = Some(from.of(n).works(p.shape_of(n)).bend);
        }
        back.symmetry = t.symmetry.map(|_| p.said_before(n, index, |t| t.symmetry, Symmetry::of));
        back.fractal = t.fractal.map(|_| p.said_before(n, index, |t| t.fractal, |_| 0));
        back
    };
    let objects = k.config.objects.iter().enumerate().map(|(i, t)| undo(i + 1, t)).collect();
    Keyframe { config: KeyframeConfig { transform: undo(0, &k.config.transform), objects, camera_motion }, ..*k }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reversed_move_returns_from_every_limit() {
        for way in [-1.0, 1.0] {
            let mut p = Project::default();
            p.add_object(Object::default());
            p.transform.iterations = 5.0;
            p.objects[0].transform = Transform { iterations: 7.0, absent: 0.4, grip: 0.3, scatter: 0.6, rest: 0.2, ..Transform::base_default() };
            p.keyframes.items = vec![Keyframe::default()];
            let far = Transform { scale_x: 0.5, spread: 3.0, rotate_z: 70.0, iterations: 900.0 * way, absent: way, grip: way, scatter: way, rest: way, ..Transform::default() };
            let c = &mut p.keyframes.items[0].config;
            (c.transform, c.objects) = (far, vec![far]);
            c.camera_motion = CameraMotion { zoom_delta: 20.0 * way, fov_delta: 200.0 * way, pan_x: 3.0, yaw_turns: 0.7, ..CameraMotion::default() };
            p.keyframes.items.push(reversed(&p, 0));
            assert!(!stays_changed(&p, 0));
            let (a, b) = (timeline::state_before(&p, 0), timeline::state_before(&p, 2));
            let near = |a: f32, b: f32| assert!((a - b).abs() < 1e-3, "{a} {b}");
            for n in 0..2 {
                let (a, b) = (a.of(n), b.of(n));
                [(a.scale_x, b.scale_x), (a.spread, b.spread), (a.rotate_z, b.rotate_z), (a.iterations, b.iterations), (a.absent, b.absent), (a.grip, b.grip), (a.scatter, b.scatter), (a.rest, b.rest)].into_iter().for_each(|(a, b)| near(a, b));
            }
            let (a, b) = (a.camera, b.camera);
            [(a.distance, b.distance), (a.fov, b.fov), (a.center_x, b.center_x), (a.azimuth, b.azimuth)].into_iter().for_each(|(a, b)| near(a, b));
            // Nothing stops at a limit here, so the numbers stay round.
            p.keyframes.items[0].config = KeyframeConfig { camera_motion: CameraMotion { zoom_delta: -0.1, ..CameraMotion::default() }, ..KeyframeConfig::default() };
            assert_eq!(reversed(&p, 0).config.camera_motion.zoom_delta, 0.1);
        }
    }

    #[test]
    fn a_reversed_move_melts_back() {
        let mut p = Project::default();
        p.shape.kind = ShapeKind::Cone;
        p.keyframes.items = vec![Keyframe::default()];
        p.keyframes.items[0].config.transform.becomes = Some(ShapeKind::Star);
        p.keyframes.items.push(reversed(&p, 0));
        assert_eq!(p.forms_of(0).iter().map(|s| s.kind).collect::<Vec<_>>(), [ShapeKind::Cone, ShapeKind::Star, ShapeKind::Cone]);
    }

    #[test]
    fn a_reversed_move_brings_back_every_size() {
        for s in [0.001, 0.01, 0.1, 0.19, 0.2, 0.21, 3.0, -0.01, -0.1, -2.0] {
            let mut p = Project::default();
            p.objects = vec![Object { parent: None, ..Object::default() }];
            (p.transform.scale_x, p.transform.spread, p.objects[0].transform.scale_z) = (0.9, 1.5, 1.2);
            p.keyframes.items = vec![Keyframe::default()];
            p.sanitize();
            let c = &mut p.keyframes.items[0].config;
            (c.transform.scale_x, c.transform.spread, c.objects[0].scale_z) = (s, s, s);
            p.keyframes.items.push(reversed(&p, 0));
            p.sanitize();
            assert!(!stays_changed(&p, 0), "{s}");
        }
        let mut p = Project::default();
        p.keyframes.items = vec![Keyframe::default()];
        p.keyframes.items[0].config.transform.scale_y = 0.0;
        p.keyframes.items.push(reversed(&p, 0));
        p.sanitize();
        assert!(stays_changed(&p, 0));
    }

    #[test]
    fn a_reversed_move_brings_back_what_was_hidden() {
        let own = Passage { turn: 90.0, ..Passage::GROW };
        // The main form, one that grows on it and one that stands alone.
        for n in 0..3 {
            for (enters, leaves) in [(None, None), (Some(own), None), (None, Some(own)), (Some(own), Some(own))] {
                for absent in [0.0, 0.4, 1.0] {
                    let mut p = Project::default();
                    p.objects = vec![Object::default(), Object { parent: None, ..Object::default() }];
                    p.keyframes.items = vec![Keyframe::default(); 3];
                    p.sanitize();
                    p.start_mut(n).absent = absent;
                    *p.step_mut(n, 1) = Transform { rotate_z: 70.0, enters, leaves, hidden: true, ..Transform::default() };
                    p.keyframes.items.insert(2, reversed(&p, 1));
                    p.sanitize();
                    let at = |i| {
                        let t = *timeline::state_before(&p, i).of(n);
                        (t.rotate_z, (t.absent * 1000.0).round())
                    };
                    assert_eq!((at(1).1, at(2).1, at(3)), ((absent * 1000.0).round(), 1000.0, at(1)), "{n} {absent}");
                    assert_eq!([1, 2, 3].map(|i| p.eye(n, Some(i))), [false, absent < 1.0, absent < 1.0], "{n} {absent}");
                }
            }
        }
    }

    #[test]
    fn a_reversed_exit_brings_back_as_much_as_there_was() {
        for n in 0..3 {
            for leaves in [Passage::CUT, Passage::GROW, Passage { fade: true, turn: 90.0, ..Passage::GROW }] {
                for absent in [0.0, 0.0005, 0.01, 0.4, 0.8, 0.99, 0.991, 0.995, GONE] {
                    let mut p = Project::default();
                    p.objects = vec![Object::default(), Object { parent: None, ..Object::default() }];
                    p.keyframes.items = vec![Keyframe::default(); 3];
                    p.sanitize();
                    p.start_mut(n).absent = absent;
                    p.step_mut(n, 1).leaves = Some(leaves);
                    p.keyframes.items.insert(2, reversed(&p, 1));
                    p.sanitize();
                    let p = Project::from_json(&p.to_json()).unwrap();
                    let at = |i| timeline::state_before(&p, i).of(n).absent;
                    assert!(at(2) == 1.0 && (at(3) - absent).abs() < 1e-5 && (at(4) - absent).abs() < 1e-5, "{n} {absent} {}", at(3));
                    // As it went, and still so when it is undone once more.
                    assert_eq!(p.step_of(n, 2).enters, Some(Passage { turn: 0.0 - leaves.turn, less: absent, ..leaves }));
                    let end = |p: &Project| timeline::state_before(p, p.keyframes.items.len()).of(n).absent;
                    let mut q = p.clone();
                    q.keyframes.items.insert(3, reversed(&q, 2));
                    q.sanitize();
                    assert_eq!(end(&q), 1.0);
                    // Without the move that brings it back, its neighbour does.
                    let mut q = p.clone();
                    q.remove_move(2);
                    let q = Project::from_json(&q.to_json()).unwrap();
                    assert!((end(&q) - absent).abs() < 1e-5, "{n} {absent} {}", end(&q));
                    // Nor does it grow where it never went.
                    let mut q = p.clone();
                    q.remove_move(1);
                    assert!((end(&q) - absent).abs() < 1e-5, "{n} {absent} {}", end(&q));
                }
            }
        }
    }

    #[test]
    fn a_reversed_visit_is_as_large_halfway() {
        for n in 0..3 {
            for less in [0.0, 0.4, 0.8, GONE] {
                // Shrinking mirrors growing. What just shows is compared halfway only.
                for (way, handed) in [(Passage::GROW, false), (Passage::GROW, true), (Passage::CUT, false)] {
                    let mut p = Project::default();
                    p.objects = vec![Object::default(), Object { parent: None, ..Object::default() }];
                    p.animation.fps = 10.0;
                    p.animation.seamless_loop = false;
                    p.keyframes.items = vec![Keyframe { duration: 1.0, easing: Easing::Linear, ..Keyframe::default() }; 3 + handed as usize];
                    p.sanitize();
                    p.start_mut(n).absent = 1.0;
                    p.step_mut(n, 1).enters = Some(Passage { less, ..way });
                    if handed {
                        // The size comes from a deleted neighbour.
                        p.remove_move(1);
                    }
                    p.step_mut(n, 1).leaves = Some(way);
                    p.sanitize();
                    p.keyframes.items.insert(2, reversed(&p, 1));
                    p.sanitize();
                    let p = Project::from_json(&p.to_json()).unwrap();
                    let at = |f: u32| timeline::pose_at(&p, f).of(n).absent;
                    assert!((at(15) - less).abs() < 1e-5 && (at(25) - less).abs() < 1e-5, "{n} {less} {} {}", at(15), at(25));
                    for d in (1..10).filter(|_| !way.is_cut()) {
                        assert!((at(20 - d) - at(20 + d)).abs() < 1e-5, "{n} {less} {d}: {} {}", at(20 - d), at(20 + d));
                    }
                }
            }
        }
    }

    #[test]
    fn a_reversed_move_brings_back_what_left() {
        let mut p = Project::default();
        p.objects = vec![Object { parent: None, ..Object::default() }; 2];
        p.sanitize();
        p.set_exit(1, 0, Some(Passage::CUT));
        p.set_entry(2, 0, Passage::GROW);
        let back = reversed(&p, 0);
        p.keyframes.items.push(back);
        p.sanitize();
        let (one, two) = (p.step_of(1, 1), p.step_of(2, 1));
        assert_eq!((one.enters, one.leaves, two.enters, two.leaves), (Some(Passage::CUT), None, None, Some(Passage::GROW)));
        let there = |i| (1..3).map(|n| timeline::state_before(&p, i).of(n).absent).collect::<Vec<_>>();
        assert_eq!([0, 1, 2].map(there), [[0.0, 1.0], [1.0, 0.0], [0.0, 1.0]]);
    }

    #[test]
    fn a_shared_change_leaves_the_rest_alone() {
        let before = Transform { rotate_z: 10.0, hue: 5.0, ..Transform::default() };
        let after = Transform { rotate_z: 45.0, scatter: 1.0, flies: Some(Scatter { way: ScatterWay::Fall, ..Scatter::default() }), enters: Some(Passage::GROW), ..before };
        let other = Transform { rotate_z: -3.0, add_x: 2.0, hue: 7.0, leaves: Some(Passage::GROW), ..Transform::default() };
        let want = Transform { rotate_z: 45.0, scatter: 1.0, flies: after.flies, ..other };
        assert_eq!(other.with_changes(&before, &after), want);
    }

    #[test]
    fn a_reversed_move_returns_to_the_start() {
        let mut p = crate::presets::starter("Symmetry Burst").unwrap();
        let back = reversed(&p, 0);
        p.keyframes.items.push(back);
        let timeline::Pose { transform: t, camera: c, .. } = timeline::state_before(&p, 2);
        assert!((t.rotate_z - p.transform.rotate_z).abs() < 1e-3);
        assert!((t.scale_x - p.transform.scale_x).abs() < 1e-5);
        assert_eq!(t.iterations, p.transform.iterations);
        assert!((c.azimuth - p.camera.azimuth).abs() < 1e-3 && (c.distance - p.camera.distance).abs() < 1e-4);
    }
}
