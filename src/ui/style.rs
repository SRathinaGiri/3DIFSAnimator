//! Colours and the handful of custom widgets the editor is built from.

use eframe::egui::{self, *};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Arc;

pub const AXES: [Color32; 3] = [Color32::from_rgb(244, 92, 92), Color32::from_rgb(108, 208, 108), Color32::from_rgb(98, 156, 255)];

/// The colours of one theme.
pub struct Palette {
    pub bg: Color32,
    pub panel: Color32,
    pub card: Color32,
    pub hover: Color32,
    pub active: Color32,
    pub field: Color32,
    pub line: Color32,
    pub text: Color32,
    pub dim: Color32,
    /// Text and marks that stand out most.
    pub strong: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub selection: Color32,
    pub good: Color32,
    pub bad: Color32,
    /// Behind the gallery pictures.
    pub picture: [u8; 3],
}

/// Also used in both themes for whatever is drawn over the 3D picture.
pub static DARK: Palette = Palette {
    bg: Color32::from_rgb(13, 15, 19),
    panel: Color32::from_rgb(20, 23, 29),
    card: Color32::from_rgb(29, 33, 41),
    hover: Color32::from_rgb(42, 48, 60),
    active: Color32::from_rgb(52, 60, 76),
    field: Color32::from_rgb(12, 14, 18),
    line: Color32::from_rgb(44, 50, 61),
    text: Color32::from_rgb(220, 225, 233),
    dim: Color32::from_rgb(142, 151, 166),
    strong: Color32::WHITE,
    accent: Color32::from_rgb(76, 164, 255),
    on_accent: Color32::from_rgb(13, 15, 19),
    selection: Color32::from_rgb(34, 86, 144),
    good: Color32::from_rgb(130, 220, 160),
    bad: Color32::from_rgb(255, 140, 120),
    picture: [24, 27, 34],
};

pub static LIGHT: Palette = Palette {
    bg: Color32::from_rgb(208, 214, 224),
    panel: Color32::from_rgb(246, 247, 250),
    card: Color32::from_rgb(226, 230, 238),
    hover: Color32::from_rgb(211, 218, 230),
    active: Color32::from_rgb(196, 206, 222),
    field: Color32::WHITE,
    line: Color32::from_rgb(200, 206, 217),
    text: Color32::from_rgb(28, 33, 42),
    dim: Color32::from_rgb(84, 93, 108),
    strong: Color32::from_rgb(10, 14, 22),
    accent: Color32::from_rgb(20, 104, 214),
    on_accent: Color32::WHITE,
    selection: Color32::from_rgb(168, 205, 250),
    good: Color32::from_rgb(18, 116, 62),
    bad: Color32::from_rgb(188, 40, 28),
    picture: [226, 230, 238],
};

static IS_LIGHT: AtomicBool = AtomicBool::new(false);

/// The colours in use.
pub fn look() -> &'static Palette {
    if IS_LIGHT.load(Relaxed) { &LIGHT } else { &DARK }
}

/// Follow the theme egui has settled on. True when it has just changed.
pub fn follow(ctx: &Context) -> bool {
    let light = ctx.theme() == Theme::Light;
    IS_LIGHT.swap(light, Relaxed) != light
}

pub fn install(ctx: &Context, theme: ThemePreference) {
    if let Some(signs) = crate::letters::more_signs() {
        let mut fonts = FontDefinitions::default();
        fonts.font_data.insert("signs".into(), Arc::new(FontData::from_owned(signs)));
        fonts.families.values_mut().for_each(|f| f.push("signs".into()));
        ctx.set_fonts(fonts);
    }
    ctx.set_theme(theme);
    follow(ctx);
    for (theme, c) in [(Theme::Dark, &DARK), (Theme::Light, &LIGHT)] {
        ctx.style_mut_of(theme, |s| {
            s.spacing.item_spacing = vec2(6.0, 6.0);
            s.spacing.button_padding = vec2(9.0, 4.0);
            s.spacing.interact_size.y = 22.0;
            s.spacing.slider_rail_height = 5.0;
            s.interaction.tooltip_delay = 0.35;
            let v = &mut s.visuals;
            v.panel_fill = c.panel;
            v.window_fill = c.panel;
            v.window_stroke = Stroke::new(1.0, c.line);
            v.extreme_bg_color = c.field;
            v.override_text_color = Some(c.text);
            v.selection.bg_fill = c.selection;
            v.selection.stroke = Stroke::new(1.0, c.strong);
            v.slider_trailing_fill = true;
            v.handle_shape = style::HandleShape::Circle;
            v.window_corner_radius = CornerRadius::same(10);
            v.menu_corner_radius = CornerRadius::same(8);
            for (w, fill) in [
                (&mut v.widgets.inactive, c.card),
                (&mut v.widgets.hovered, c.hover),
                (&mut v.widgets.active, c.active),
                (&mut v.widgets.open, c.hover),
            ] {
                w.bg_fill = fill;
                w.weak_bg_fill = fill;
                w.corner_radius = CornerRadius::same(6);
                w.bg_stroke = Stroke::NONE;
                w.expansion = 0.0;
            }
            v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, c.line);
        });
    }
}

pub fn heading(ui: &mut Ui, text: &str) {
    ui.add_space(8.0);
    ui.label(RichText::new(text).size(13.0).strong().color(look().text));
}

/// A window that can be moved by its title. True once it is closed with the
/// cross or Escape.
pub fn dialog(ctx: &Context, title: &str, width: f32, add: impl FnOnce(&mut Ui)) -> bool {
    let popup = Popup::is_any_open(ctx);
    let mut open = true;
    let centre = ctx.content_rect().center() - vec2(0.0, 20.0);
    Window::new(title).open(&mut open).collapsible(false).resizable(false).default_width(width).pivot(Align2::CENTER_CENTER).default_pos(centre).show(ctx, |ui| {
        ui.set_width(width);
        add(ui);
    });
    !open || (!popup && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)))
}

/// Cancel and the main button at the right end of a row. True for the main one.
pub fn buttons(ui: &mut Ui, main: &str, enabled: bool) -> Option<bool> {
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let size = vec2(96.0, 30.0);
        let b = Button::new(RichText::new(main).strong().color(look().on_accent)).fill(look().accent).min_size(size);
        let yes = ui.add_enabled(enabled, b).on_disabled_hover_text("Another export is still running").clicked();
        let no = ui.add(Button::new("Cancel").min_size(size)).clicked();
        if yes { Some(true) } else { no.then_some(false) }
    })
    .inner
}

pub fn note(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(11.5).color(look().dim));
}

/// Label on the left, slider filling the row. Double-click the label to reset.
pub fn slider(ui: &mut Ui, label: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>, default: f32, suffix: &str, help: &str) -> bool {
    slider_with(ui, label, value, default, help, |v| {
        let span = range.end() - range.start();
        let decimals = if span > 60.0 { 0 } else if span > 8.0 { 1 } else { 2 };
        Slider::new(v, range.clone()).suffix(suffix.to_owned()).max_decimals(decimals).clamping(SliderClamping::Edits)
    })
}

pub fn slider_with<'a>(ui: &mut Ui, label: &str, value: &'a mut f32, default: f32, help: &str, make: impl FnOnce(&'a mut f32) -> Slider<'a>) -> bool {
    ui.horizontal(|ui| {
        let (rect, name) = ui.allocate_exact_size(vec2(82.0, 20.0), Sense::click());
        ui.painter().text(rect.left_center(), Align2::LEFT_CENTER, label, FontId::proportional(12.5), look().dim);
        let name = name.on_hover_text(format!("{help}\nDouble-click to reset."));
        let reset = name.double_clicked();
        if reset {
            *value = default;
        }
        ui.spacing_mut().slider_width = (ui.available_width() - 62.0).max(40.0);
        ui.add(make(value)).on_hover_text(help).changed() || reset
    })
    .inner
}

/// Three axis-coloured drag fields.
pub fn xyz(ui: &mut Ui, label: &str, v: [&mut f32; 3], speed: f32, range: std::ops::RangeInclusive<f32>, suffix: &str, help: &str) {
    ui.horizontal(|ui| {
        let (rect, name) = ui.allocate_exact_size(vec2(56.0, 20.0), Sense::hover());
        ui.painter().text(rect.left_center(), Align2::LEFT_CENTER, label, FontId::proportional(12.5), look().dim);
        name.on_hover_text(help);
        ui.spacing_mut().item_spacing.x = 4.0;
        let w = (ui.available_width() - 8.0) / 3.0;
        for (axis, value) in v.into_iter().enumerate() {
            let field = DragValue::new(value).speed(speed).range(range.clone()).max_decimals(2).suffix(suffix.to_owned());
            let r = ui.add_sized([w, 22.0], field).on_hover_text(format!("{help}\nDrag sideways, or click to type."));
            let mark = Rect::from_min_size(r.rect.left_top() + vec2(0.0, 4.0), vec2(3.0, r.rect.height() - 8.0));
            ui.painter().rect_filled(mark, 1.0, AXES[axis]);
        }
    });
}

/// A picture button with a caption, the main building block of the galleries.
pub fn tile(ui: &mut Ui, size: Vec2, label: &str, selected: bool, paint: impl FnOnce(&Painter, Rect, bool)) -> Response {
    let (rect, r) = ui.allocate_exact_size(size, Sense::click());
    r.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, label));
    if ui.is_rect_visible(rect) {
        let p = ui.painter_at(rect.expand(1.0));
        p.rect_filled(rect, 7.0, if r.hovered() { look().hover } else { look().card });
        let caption = 17.0;
        let picture = Rect::from_min_max(rect.min + vec2(2.0, 2.0), rect.max - vec2(2.0, caption));
        paint(&p, picture, r.hovered());
        // A long name gets smaller letters.
        let font = if label.len() > 14 { 9.5 } else { 11.0 };
        let wide = p.layout_no_wrap(label.to_owned(), FontId::proportional(font), Color32::WHITE).size().x;
        let font = font * ((rect.width() - 4.0) / wide.max(1.0)).min(1.0);
        p.text(
            pos2(rect.center().x, rect.max.y - caption * 0.5),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(font),
            if selected { look().strong } else { look().dim },
        );
        let stroke = if selected { Stroke::new(2.0, look().accent) } else { Stroke::new(1.0, look().line) };
        p.rect_stroke(rect, 7.0, stroke, StrokeKind::Inside);
    }
    r.on_hover_cursor(CursorIcon::PointingHand)
}

/// Lay tiles out in equal columns.
pub fn grid(ui: &mut Ui, columns: usize, aspect: f32, count: usize, mut add: impl FnMut(&mut Ui, Vec2, usize)) {
    let gap = 6.0;
    let w = ((ui.available_width() - gap * (columns - 1) as f32) / columns as f32).floor();
    let size = vec2(w, (w * aspect).round() + 17.0);
    for row in 0..count.div_ceil(columns) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for i in row * columns..((row + 1) * columns).min(count) {
                add(ui, size, i);
            }
        });
    }
}

pub fn color(ui: &mut Ui, label: &str, c: &mut [u8; 3]) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(82.0, 20.0), Sense::hover());
        ui.painter().text(rect.left_center(), Align2::LEFT_CENTER, label, FontId::proportional(12.5), look().dim);
        ui.spacing_mut().interact_size = vec2(ui.available_width().min(120.0), 22.0);
        ui.color_edit_button_srgb(c);
    });
}

pub fn gradient_bar(p: &Painter, rect: Rect, c: [[u8; 3]; 3]) {
    let mut mesh = egui::Mesh::default();
    for (i, c) in c.iter().enumerate() {
        let x = rect.left() + rect.width() * i as f32 / 2.0;
        let color = Color32::from_rgb(c[0], c[1], c[2]);
        mesh.colored_vertex(pos2(x, rect.top()), color);
        mesh.colored_vertex(pos2(x, rect.bottom()), color);
    }
    for i in 0..2 {
        mesh.add_triangle(i * 2, i * 2 + 1, i * 2 + 2);
        mesh.add_triangle(i * 2 + 1, i * 2 + 2, i * 2 + 3);
    }
    p.add(mesh);
}

pub fn curve(p: &Painter, rect: Rect, easing: crate::project::Easing, stroke: Stroke) {
    let points = (0..=40)
        .map(|i| {
            let t = i as f32 / 40.0;
            pos2(rect.left() + rect.width() * t, rect.bottom() - rect.height() * crate::timeline::ease(t, easing))
        })
        .collect();
    p.add(Shape::line(points, stroke));
}
