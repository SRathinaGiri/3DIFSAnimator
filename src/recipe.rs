//! Recipes: short scene descriptions, easy to write by hand or by an assistant.
//!
//! A recipe is a project file with shortcuts. Every key of the project format
//! works, and a few simpler ones stand for several keys at once. Unlike project
//! files, recipes are checked strictly, so a misspelt key is an error rather
//! than a setting that quietly does nothing.

use crate::flower;
use crate::guest::Guest;
use crate::presets;
use crate::project::*;
use serde_json::{Map, Value, json};

/// Everything that takes a name, by the key it is used under.
pub fn names() -> Vec<(&'static str, Vec<&'static str>)> {
    macro_rules! labels {
        ($t:ty) => { <$t>::ALL.iter().map(|v| v.label()).collect() };
    }
    macro_rules! pairs {
        ($t:ty) => { <$t>::ALL.iter().map(|v| v.1).collect() };
    }
    vec![
        ("scene", presets::STARTERS.iter().map(|s| s.name).collect()),
        ("type", labels!(ShapeKind)),
        ("pattern", presets::PATTERNS.iter().map(|s| s.name).collect()),
        ("structure", labels!(StructureKind)),
        ("fold_mode", labels!(FoldMode)),
        ("warp", labels!(Warp)),
        ("rule", labels!(IterationRule)),
        ("sides", labels!(Sides)),
        ("preset", presets::MATERIALS.iter().map(|s| s.name).collect()),
        ("palette", presets::PALETTES.iter().map(|s| s.0).collect()),
        ("gradient_source", labels!(ColorSource)),
        ("easing", labels!(Easing)),
        ("wire_style", labels!(WireStyle)),
        ("mode", labels!(ViewMode)),
        ("anaglyph", labels!(AnaglyphKind)),
        ("markings", labels!(Markings)),
        ("part", labels!(OrbitPart)),
        ("style", labels!(TailStyle)),
        ("order", labels!(WaveOrder)),
        ("way", labels!(ScatterWay)),
        ("enters", Passage::ENTRIES.to_vec()),
        ("leaves", Passage::EXITS.to_vec()),
        ("fly", labels!(Side)),
        ("to", labels!(MusicPart)),
        ("does", labels!(Force)),
        ("look", labels!(Look)),
        ("seen", labels!(GroundLook)),
        ("change", labels!(Change)),
        ("by", labels!(PathWay)),
        ("face", labels!(PathFace)),
        ("curve", labels!(PathCurve)),
        ("cut", labels!(LetterCut)),
        ("align", labels!(LineUp)),
        ("world", pairs!(crate::worlds::World)),
        ("colours", pairs!(crate::flower::Colours)),
        ("mirrors", pairs!(crate::worlds::Mirrors)),
        ("trails", pairs!(crate::worlds::Trails)),
        ("pieces", crate::worlds::Pieces::ALL.to_vec()),
    ]
}

#[derive(Debug)]
pub struct Cooked {
    pub project: Project,
    /// Things that were accepted but probably not meant.
    pub warnings: Vec<String>,
    /// The codes of its random scenes that the recipe left open, in order.
    pub codes: Vec<String>,
}

#[derive(Default)]
struct Notes {
    errors: Vec<String>,
    warnings: Vec<String>,
    codes: Vec<String>,
    /// Those to take instead of new ones, the last one first.
    given: Vec<String>,
}

impl Notes {
    fn error(&mut self, at: &str, what: impl std::fmt::Display) {
        self.errors.push(format!("{at}: {what}"));
    }

    /// The official spelling of a name, or an error listing the choices.
    fn name(&mut self, at: &str, key: &str, value: &Value) -> Option<&'static str> {
        let choices = names().into_iter().find(|n| n.0 == key).expect("a known key").1;
        let plain = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
        let Some(asked) = value.as_str() else {
            self.error(at, "needs a name in quotes");
            return None;
        };
        let found = choices.iter().find(|c| plain(c) == plain(asked));
        if found.is_none() {
            self.error(at, format!("there is no \"{asked}\"; choose from {}", choices.join(", ")));
        }
        found.copied()
    }
}

/// Settings of an object that name a move.
const STAY: [&str; 4] = ["arrives", "leaves", "lets_go", "holds"];

/// Turn a recipe into a finished project, or list everything wrong with it.
pub fn cook(text: &str) -> Result<Cooked, String> {
    cook_for(text, None)
}

/// The same for a picture of the given size, which the framing then suits.
pub fn cook_for(text: &str, picture: Option<(u32, u32)>) -> Result<Cooked, String> {
    cook_again(text, picture, &[])
}

/// The same with the codes that an earlier cooking found, see [`Cooked::codes`].
pub fn cook_again(text: &str, picture: Option<(u32, u32)>, codes: &[String]) -> Result<Cooked, String> {
    let recipe: Value = serde_json::from_str(text).map_err(|e| format!("not valid JSON: {e}"))?;
    let Value::Object(mut recipe) = recipe else { return Err("a recipe is a JSON object: { ... }".into()) };
    let mut notes = Notes { given: codes.iter().rev().cloned().collect(), ..Notes::default() };
    recipe.remove("about");

    // What the recipe builds on.
    let mut base = match recipe.remove("scene") {
        Some(name) => notes.name("scene", "scene", &name).and_then(presets::starter),
        None => None,
    }
    .unwrap_or_else(|| {
        let mut p = Project::default();
        p.transform = Transform { iterations: 1.0, ..Transform::default() };
        p.view.show_floor = false;
        presets::apply_material(&mut p.material, presets::MATERIALS.iter().find(|m| m.name == "Porcelain").expect("listed"));
        p
    });

    // Named choices change the base; settings beside them then override.
    if let Some(name) = recipe.remove("pattern")
        && let Some(found) = notes.name("pattern", "pattern", &name)
    {
        pattern(&mut base, found);
    }
    if let Some(m) = recipe.get_mut("material") {
        if m.is_string() {
            *m = json!({ "preset": m });
        }
        if let Some(name) = m.get("preset").cloned().filter(|n| *n != json!("Custom"))
            && let Some(found) = notes.name("material.preset", "preset", &name)
        {
            presets::apply_material(&mut base.material, presets::MATERIALS.iter().find(|p| p.name == found).expect("listed"));
            m["preset"] = json!(found);
        }
    }
    if let Some(p) = recipe.remove("palette")
        && let Some([l, c, r]) = palette(&mut notes, "palette", &p)
    {
        base.material.gradient_enabled = true;
        (base.material.gradient_left, base.material.gradient_mid, base.material.gradient_right) = (l, c, r);
    }

    let mut patch = Map::new();
    let mut fit = 1.0;
    let mut placed = [false; 2];
    let mut grounded = [false; 2];
    // The moves in which each object grows in and shrinks away.
    let mut stays: Vec<[Option<Value>; 4]> = vec![];
    for (key, value) in recipe {
        match key.as_str() {
            "shape" => drop(patch.insert(key, shape(value))),
            "transform" => drop(patch.insert(key, transform(&mut notes, "transform", value))),
            "loop" => {
                patch.entry("animation").or_insert(json!({}))["seamless_loop"] = value;
            }
            "animation" => {
                let slot = patch.entry("animation").or_insert(json!({}));
                match value {
                    Value::Object(o) => o.into_iter().for_each(|(k, v)| slot[k.as_str()] = v),
                    _ => notes.error("animation", "needs { ... }"),
                }
            }
            "music" => {
                let mut m = if value.is_string() { json!({ "file": value }) } else { value };
                if let Some(o) = m.as_object_mut() {
                    if let Some(file) = o.remove("file") {
                        patch.entry("view").or_insert(json!({}))["audio_file"] = file;
                    }
                    for k in ["glow", "zoom"] {
                        o.get_mut(k).into_iter().for_each(step);
                    }
                }
                patch.insert(key, m);
            }
            "shadows" => {
                patch.entry("material").or_insert(json!({}))["shadows"] = match value {
                    Value::Bool(on) => json!({ "on": on }),
                    Value::Object(mut o) => {
                        o.entry("on").or_insert(json!(true));
                        Value::Object(o)
                    }
                    other => other,
                };
            }
            "ground" => {
                let mut g = if value.is_string() { json!({ "seen": value }) } else { value };
                if let Some(o) = g.as_object_mut() {
                    o.entry("seen").or_insert(json!("Stage"));
                    grounded = [o.contains_key("height"), o.contains_key("size")];
                }
                patch.entry("material").or_insert(json!({}))["ground"] = g;
            }
            "material" => match value {
                Value::Object(o) => {
                    let slot = patch.entry("material").or_insert(json!({}));
                    o.into_iter().for_each(|(k, v)| slot[k.as_str()] = v);
                }
                _ => drop(patch.insert(key, value)),
            },
            "blur" => patch.entry("view").or_insert(json!({}))["blur"] = value,
            "background" => {
                let view = patch.entry("view").or_insert(json!({}));
                match value {
                    Value::Array(two) if two.len() == 2 => {
                        (view["background_color"], view["background_top"], view["background_gradient"]) = (two[0].clone(), two[1].clone(), json!(true));
                    }
                    one => (view["background_color"], view["background_gradient"]) = (one, json!(false)),
                }
            }
            "view" => {
                let slot = patch.entry("view").or_insert(json!({}));
                match value {
                    Value::Object(o) => o.into_iter().for_each(|(k, v)| slot[k.as_str()] = v),
                    _ => notes.error("view", "needs { ... }"),
                }
            }
            "camera" => {
                let mut c = value;
                if let Some(o) = c.as_object_mut() {
                    if let Some(f) = o.remove("fit") {
                        match f.as_f64() {
                            Some(v) if v > 0.0 => fit = v as f32,
                            _ => notes.error("camera.fit", "needs a number above 0; 1 fits the scene, 0.7 moves in"),
                        }
                    }
                    triple(&mut notes, "camera", o, "look_at", ["center_x", "center_y", "center_z"], false);
                    placed = [o.contains_key("distance"), o.contains_key("center_x") || o.contains_key("center_y") || o.contains_key("center_z")];
                }
                patch.insert(key, c);
            }
            "objects" => {
                let Value::Array(list) = value else {
                    notes.error("objects", "needs a list: [ { ... }, { ... } ]");
                    continue;
                };
                if list.len() > MAX_OBJECTS {
                    notes.error("objects", format!("a scene holds {MAX_OBJECTS} besides the main form"));
                }
                let made = list
                    .into_iter()
                    .enumerate()
                    .map(|(i, mut o)| {
                        stays.push(STAY.map(|k| o.as_object_mut().and_then(|o| o.remove(k)).filter(|v| !v.is_null())));
                        object(&mut notes, i, o)
                    })
                    .collect();
                patch.insert(key, Value::Array(made));
            }
            "moves" => {
                let Value::Array(list) = value else {
                    notes.error("moves", "needs a list: [ { ... }, { ... } ]");
                    continue;
                };
                let items: Vec<Value> = list.into_iter().enumerate().map(|(i, m)| movement(&mut notes, i, m)).collect();
                patch.insert("keyframes".into(), json!({ "items": items }));
            }
            _ => drop(patch.insert(key, value)),
        }
    }
    if patch.get("shape").is_some_and(|s| s.get("text").is_some()) {
        // Words are read from the front.
        let c = patch.entry("camera").or_insert(json!({}));
        if let Some(c) = c.as_object_mut() {
            c.entry("azimuth").or_insert(json!(-72));
            c.entry("elevation").or_insert(json!(10));
        }
    }
    let mut patch = Value::Object(patch);
    colors(&mut patch);
    let mut full = serde_json::to_value(&base).expect("project serialises");
    let (paths, anew) = carry_on(&mut notes, &full, &mut patch);
    lay_over(&mut notes, "", &mut full, &mut patch);
    if !notes.errors.is_empty() {
        return Err(notes.errors.join("\n"));
    }
    let mut project: Project = serde_json::from_value(full).map_err(|e| e.to_string())?;
    let objects = project.objects.len();
    for (i, k) in project.keyframes.items.iter().enumerate() {
        if k.config.objects.len() > objects {
            notes.error(&format!("moves[{i}].objects[{objects}]"), format!("there is no such object; the recipe has {objects} in \"objects\", and the main form is moved by \"transform\""));
        }
    }
    project.keyframes.items.iter_mut().for_each(|k| k.config.objects.resize(objects, Transform::default()));
    // Numbers name what the shape lists itself, as in a saved project.
    for n in 0..=objects {
        for i in 0..project.keyframes.items.len() {
            let (t, s) = (project.step_of(n, i), project.shape_of(n));
            for (what, k, most) in [("path", t.path, s.paths.len()), ("fractal", t.fractal, s.fractals.len())] {
                if let Some(k) = k.filter(|k| *k > most) {
                    notes.error(&format!("{}.{what}", step_name(n, i)), format!("there is no number {k} in the shape's \"{what}s\", which has {most}; describe it here instead, or use \"None\""));
                }
            }
        }
    }
    for (n, i, route) in paths.into_iter().filter(|p| p.0 <= objects) {
        project.set_out(n, i, route);
    }
    // Earlier moves first, as later ones go on from them.
    let mut anew: Vec<Anew> = anew.into_iter().filter(|a| a.object <= objects).collect();
    anew.sort_by_key(|a| a.index);
    for a in anew {
        make_anew(&mut notes, &mut project, a);
    }
    for k in &mut project.keyframes.items {
        for t in std::iter::once(&mut k.config.transform).chain(&mut k.config.objects) {
            for p in [&mut t.enters, &mut t.leaves].into_iter().flatten().filter(|p| p.part < 0.0) {
                p.part = (-p.part / k.duration.max(0.1)).min(1.0);
            }
        }
    }
    for (i, o) in project.objects.iter().enumerate() {
        if o.parent.is_some_and(|p| p > i) {
            notes.error(&format!("objects[{i}].parent"), format!("must be 0 (the main form) to {i}; an object grows on an earlier one"));
        }
    }
    let moves = project.keyframes.items.len();
    for (i, stay) in stays.iter().enumerate() {
        let mut which = |k: usize| {
            let v = stay[k].as_ref()?;
            let n = v.as_u64().filter(|n| (1..=moves as u64).contains(n));
            if n.is_none() {
                notes.error(&format!("objects[{i}].{}", STAY[k]), format!("needs the number of a move, 1 to {moves}"));
            }
            n.map(|n| n as usize - 1)
        };
        let [arrives, leaves, lets_go, holds] = [0, 1, 2, 3].map(&mut which);
        if arrives.zip(leaves).is_some_and(|(a, l)| l <= a) {
            notes.error(&format!("objects[{i}].leaves"), "must be a later move than arrives");
        }
        if (arrives.is_some() || leaves.is_some()) && notes.errors.is_empty() {
            come_and_go(&mut notes, &mut project, i, arrives, leaves);
        }
        if lets_go.zip(holds).is_some_and(|(l, h)| h <= l) {
            notes.error(&format!("objects[{i}].holds"), "must be a later move than lets_go");
        }
        if (lets_go.is_some() || holds.is_some()) && notes.errors.is_empty() {
            if project.follows(i + 1) {
                // It lets go of everything unless told what to keep.
                let o = &mut project.objects[i];
                (o.takes_turn, o.takes_size, o.takes_moves) = (false, false, false);
            }
            project.set_grip(i + 1, lets_go, holds);
        }
    }
    if !notes.errors.is_empty() {
        return Err(notes.errors.join("\n"));
    }
    // What first comes in during a move is not there before it, unless the recipe says so.
    for n in 0..=project.objects.len() {
        let first = project.keyframes.items.iter().enumerate().find_map(|(i, _)| {
            let t = project.step_of(n, i);
            // What goes or is hidden was there before.
            (t.enters.is_some() || t.leaves.is_some() || t.hidden || t.absent > 0.0).then_some(t.enters.is_some())
        });
        let said = n.checked_sub(1).map_or(&patch["transform"], |o| &patch["objects"][o]["transform"]);
        if first == Some(true) && said.get("absent").is_none() {
            project.start_mut(n).absent = 1.0;
        }
    }
    for n in 0..=project.objects.len() {
        for i in 0..moves {
            let waits = project.waits(n, i);
            for (_, what, why) in [(waits.0, "enters", "the object is there already"), (waits.1, "leaves", "the object is not there")].into_iter().filter(|w| w.0) {
                notes.warnings.push(format!("{}.{what} does nothing, as {why}", step_name(n, i)));
            }
        }
    }
    stand(&mut project, &patch);
    // A warp without a strength was surely meant to show.
    let strength = |t: &Value| t.get("warp").is_some();
    if project.shape.warp != Warp::None && project.transform.warp == 0.0 && !patch.get("transform").is_some_and(strength) {
        project.transform.warp = 1.0;
    }
    for (i, o) in project.objects.iter_mut().enumerate() {
        if o.shape.warp != Warp::None && o.transform.warp == 0.0 && !patch["objects"][i].get("transform").is_some_and(strength) {
            o.transform.warp = 1.0;
        }
    }
    if let Some((w, h)) = picture {
        // Overruled on purpose, so not worth a warning.
        if let Some(v) = patch.get_mut("view").and_then(Value::as_object_mut) {
            v.retain(|k, _| k != "render_width" && k != "render_height");
        }
        (project.view.render_width, project.view.render_height) = (w as f32, h as f32);
    }
    project.project = ProjectInfo::default();
    project.sanitize();
    let known = notes.warnings.len();
    limited(&mut notes, "", &patch, &serde_json::to_value(&project).expect("project serialises"));
    // As a recipe calls them.
    notes.warnings[known..].iter_mut().for_each(|w| *w = w.replacen("keyframes.items[", "moves[", 1).replacen("].config.", "].", 1));
    idle(&mut notes, &project);

    if !placed[0] || !placed[1] {
        let fitted = presets::frame_animation(&project);
        if !placed[1] {
            (project.camera.center_x, project.camera.center_y, project.camera.center_z) = (fitted.center_x, fitted.center_y, fitted.center_z);
        }
        if !placed[0] {
            project.camera.distance = fitted.distance * fit;
        }
        project.sanitize();
    }
    if project.material.ground.seen != GroundLook::None && grounded != [true; 2] {
        let asked = project.material.ground;
        presets::lay_ground(&mut project);
        let g = &mut project.material.ground;
        if grounded[0] {
            g.height = asked.height;
        }
        if grounded[1] {
            g.size = asked.size;
        }
    }
    Ok(Cooked { project, warnings: notes.warnings, codes: notes.codes })
}

/// Where a recipe says what a move does to an object.
fn step_name(n: usize, i: usize) -> String {
    n.checked_sub(1).map_or_else(|| format!("moves[{i}].transform"), |o| format!("moves[{i}].objects[{o}]"))
}

/// The short way to say when an object comes and goes. What the moves say about
/// how it does so counts as well, unless it is about other moves.
fn come_and_go(notes: &mut Notes, p: &mut Project, i: usize, arrives: Option<usize>, leaves: Option<usize>) {
    let n = i + 1;
    if let Some(a) = arrives {
        if let Some(early) = (0..a).find(|m| p.step_of(n, *m).enters.is_some() || p.step_of(n, *m).leaves.is_some()) {
            notes.error(&format!("objects[{i}].arrives"), format!("says move {}, but {} has it come or go before that", a + 1, step_name(n, early)));
            return;
        }
        p.start_mut(n).absent = 1.0;
        p.step_mut(n, a).enters.get_or_insert(Passage::GROW);
    }
    if let Some(l) = leaves {
        if let Some(early) = (arrives.unwrap_or(0)..l).find(|m| p.step_of(n, *m).leaves.is_some()) {
            notes.error(&format!("objects[{i}].leaves"), format!("says move {}, but {} has it go before that", l + 1, step_name(n, early)));
            return;
        }
        p.step_mut(n, l).leaves.get_or_insert(Passage::GROW);
    }
}

fn pattern(p: &mut Project, name: &str) {
    (presets::PATTERNS.iter().find(|x| x.name == name).expect("checked").apply)(p);
}

fn palette(notes: &mut Notes, at: &str, value: &Value) -> Option<[Rgb; 3]> {
    if value.is_string() {
        let name = notes.name(at, "palette", value)?;
        return presets::PALETTES.iter().find(|p| p.0 == name).map(|p| p.1);
    }
    let mut value = value.clone();
    colors(&mut value);
    let three = serde_json::from_value(value).ok();
    if three.is_none() {
        notes.error(at, "needs a palette name or three colours like [\"#ff5e4d\", \"#ffb03b\", \"#783cb4\"]");
    }
    three
}

/// "#rrggbb" anywhere becomes [r, g, b].
fn colors(v: &mut Value) {
    match v {
        Value::String(s) if s.len() == 7 && s.starts_with('#') => {
            if let Ok(n) = u32::from_str_radix(&s[1..], 16) {
                *v = json!([n >> 16, n >> 8 & 255, n & 255]);
            }
        }
        Value::Array(a) => a.iter_mut().for_each(colors),
        Value::Object(o) => o.values_mut().for_each(colors),
        _ => {}
    }
}

/// Replace a shortcut holding one number or three with three separate keys.
fn triple(notes: &mut Notes, at: &str, o: &mut Map<String, Value>, short: &str, long: [&str; 3], one: bool) {
    let Some(v) = o.remove(short) else { return };
    let three = match &v {
        Value::Number(_) if one => vec![v.clone(); 3],
        Value::Array(a) if a.len() == 3 => a.clone(),
        _ => {
            notes.error(&format!("{at}.{short}"), if one { "needs a number or [x, y, z]" } else { "needs [x, y, z]" });
            return;
        }
    };
    for (key, v) in long.iter().zip(three) {
        o.entry(*key).or_insert(v);
    }
}

/// "glow": 0.5 is short for how much, "glow": "Bass" for what it follows.
fn step(v: &mut Value) {
    if v.is_number() {
        *v = json!({ "amount": v });
    } else if v.is_string() {
        *v = json!({ "to": v, "amount": 0.5 });
    }
}

/// What a name alone says about each effect.
const EFFECTS: [(&str, &str); 4] = [("tail", "style"), ("wave", "order"), ("magnet", "does"), ("surface", "look")];

/// "tail": "Echoes" is short for its style, and so on.
fn effects(o: &mut Map<String, Value>) {
    for (effect, name) in EFFECTS {
        if let Some(v) = o.get_mut(effect).filter(|v| v.is_string()) {
            // Every effect can be ended by the same word.
            let none = effect == "surface" && v.as_str().is_some_and(|s| s.eq_ignore_ascii_case("none"));
            *v = if none { json!({ name: "Plain" }) } else { json!({ name: v }) };
        }
    }
}

/// A path may be the name of a curve or a list of points.
fn route(p: &mut Value) {
    if p.is_string() || p.is_array() {
        *p = if p.is_string() { json!({ "curve": p }) } else { json!({ "points": p }) };
    }
    let size = p.get("size").map_or(Some(5.0), Value::as_f64);
    let plain = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    let kind = p.get("curve").and_then(Value::as_str).and_then(|c| PathCurve::ALL.iter().find(|k| plain(k.label()) == plain(c)));
    // A wrong name stays and is reported later.
    if let (Some(kind), Some(size), Some(p)) = (kind, size, p.as_object_mut()) {
        let (points, closed) = crate::path::curve(*kind, size as f32);
        p.remove("curve");
        p.remove("size");
        p.insert("points".into(), json!(points));
        p.entry("closed").or_insert(json!(closed));
    }
}

/// Settings of an effect that a move leaves out stay as they were before it.
/// Gives the paths that moves set out on: object, move and path.
fn carry_on(notes: &mut Notes, full: &Value, patch: &mut Value) -> (Vec<(usize, usize, Route)>, Vec<Anew>) {
    let (mut paths, mut anew) = (vec![], vec![]);
    let count = |v: &Value| v.as_array().map_or(0, Vec::len);
    let objects = if patch["objects"].is_array() { count(&patch["objects"]) } else { count(&full["objects"]) };
    let plain = json!(Object::default());
    for n in 0..=objects {
        let (under, over) = match n.checked_sub(1) {
            None => (&full["shape"], &patch["shape"]),
            Some(i) if patch["objects"].is_array() => (&plain["shape"], &patch["objects"][i]["shape"]),
            Some(i) => (&full["objects"][i]["shape"], &Value::Null),
        };
        let lay = |under: &mut Value, over: &Value| {
            if let (Some(u), Some(o)) = (under.as_object_mut(), over.as_object()) {
                o.iter().for_each(|(k, v)| drop(u.insert(k.clone(), v.clone())));
            }
        };
        let mut now = EFFECTS.map(|(e, _)| {
            let mut v = under[e].clone();
            lay(&mut v, &over[e]);
            v
        });
        let moves = patch.get_mut("keyframes").and_then(|k| k.get_mut("items")).and_then(Value::as_array_mut);
        for (i, m) in moves.into_iter().flatten().enumerate() {
            let config = m.get_mut("config");
            let (step, at) = match n.checked_sub(1) {
                None => (config.and_then(|c| c.get_mut("transform")), format!("moves[{i}].transform.path")),
                Some(o) => (config.and_then(|c| c.get_mut("objects")).and_then(|c| c.get_mut(o)), format!("moves[{i}].objects[{o}].path")),
            };
            let Some(step) = step.and_then(Value::as_object_mut) else { continue };
            for ((e, _), now) in EFFECTS.iter().zip(&mut now) {
                if let Some(v) = step.get_mut(*e).filter(|v| v.is_object()) {
                    lay(now, v);
                    *v = now.clone();
                }
            }
            for what in MAKEUP {
                if let Some(v) = step.get_mut(what).filter(|v| !v.is_null() && !v.is_u64()) {
                    anew.push(Anew { object: n, index: i, what, at: at.replace(".path", &format!(".{what}")), value: v.take() });
                }
            }
            if let Some(p) = step.get_mut("path").filter(|p| !p.is_null() && !p.is_u64()) {
                if p.as_str().is_some_and(|s| s.eq_ignore_ascii_case("none")) {
                    *p = json!(0);
                    continue;
                }
                let (mut asked, mut whole) = (p.take(), json!(Route::default()));
                route(&mut asked);
                lay_over(notes, &at, &mut whole, &mut asked);
                if asked.is_object() && whole["points"].as_array().is_none_or(Vec::is_empty) && notes.errors.is_empty() {
                    notes.error(&at, "needs a curve like \"Circle\", or points");
                }
                paths.extend(serde_json::from_value(whole).ok().map(|r| (n, i, r)));
            }
        }
    }
    (paths, anew)
}

/// How copies are made can change in a move too. What that leaves out depends on
/// the moves before, so it is worked out when those are known.
const MAKEUP: [&str; 4] = ["pattern", "fractal", "symmetry", "bend"];

struct Anew {
    object: usize,
    index: usize,
    what: &'static str,
    at: String,
    value: Value,
}

fn make_anew(notes: &mut Notes, p: &mut Project, Anew { object: n, index: i, what, at, mut value }: Anew) {
    let before = p.shape_after(n, i).into_owned();
    let state = *crate::timeline::state_before(p, i).of(n);
    let name = value.as_str().map(str::to_owned);
    let none = name.as_deref().is_some_and(|s| s.eq_ignore_ascii_case("none"));
    let short = |key: &str| json!({ key: if none { "None" } else { name.as_deref().unwrap_or_default() } });
    let mut full = match what {
        "pattern" => {
            let mut now = Pattern::of(&state, before.rule);
            if none {
                value = json!("Single");
            }
            let named = value.as_str().map(|_| value.clone()).or_else(|| value.as_object_mut()?.remove("name"));
            if let Some(v) = named {
                let Some(found) = notes.name(&at, "pattern", &v) else { return };
                let mut q = Project { transform: Transform::default(), ..Project::default() };
                pattern(&mut q, found);
                now = Pattern::of(&q.transform, q.shape.rule);
            }
            value = if value.is_string() { json!({}) } else { transform(notes, &at, value) };
            json!(now)
        }
        "fractal" => {
            if name.is_some() {
                value = short("structure");
            }
            let mut now = Fractal::of(&before);
            if value.get("structure").is_some() && value.get("structure_depth").is_none() {
                now.structure_depth = Shape::default().structure_depth;
            }
            json!(now)
        }
        "symmetry" => {
            if name.is_some() {
                value = short("fold_mode");
            }
            json!(Symmetry::of(&before))
        }
        _ => {
            if name.is_some() {
                value = short("warp");
            }
            let mut now = state.works(p.shape_of(n)).bend;
            if value.get("warp").is_some() {
                // A warp that is named was surely meant to show.
                now.strength = 1.0;
            }
            json!(now)
        }
    };
    lay_over(notes, &at, &mut full, &mut value);
    if !notes.errors.is_empty() {
        return;
    }
    let wrong = |e: serde_json::Error| e.to_string();
    let done = match what {
        "pattern" => serde_json::from_value(full).map(|v| p.step_mut(n, i).pattern = Some(v)),
        "fractal" => serde_json::from_value(full).map(|v| p.set_fractal(n, i, v)),
        "symmetry" => serde_json::from_value(full).map(|v| p.step_mut(n, i).symmetry = Some(v)),
        _ => serde_json::from_value(full).map(|v| p.step_mut(n, i).bend = Some(v)),
    };
    if let Err(e) = done.map_err(wrong) {
        notes.error(&at, e);
    }
}

/// A flower, kaleidoscope or planetarium, by its name or with all its settings.
fn guest(notes: &mut Notes, at: &str, full: &mut Value, patch: &mut Value) {
    let mut g = if patch.is_string() { json!({ "world": patch }) } else { patch.clone() };
    *full = json!(Guest::default());
    if let Some(o) = g.as_object_mut() {
        // Flowers bloom once unless they close again; planets go on.
        let name = o.get("world").and_then(Value::as_str).unwrap_or("Flower");
        let once = crate::worlds::World::ALL.iter().any(|w| w.0.ends() && w.1.eq_ignore_ascii_case(name));
        let closes = o.get("closes").and_then(Value::as_bool).unwrap_or(false);
        o.entry("again").or_insert(json!(!once || closes));
        let code = o.entry("code").or_insert(json!("new"));
        if code == "new" {
            let new = notes.given.pop().unwrap_or_else(|| flower::code(flower::new_seed()));
            *code = json!(new);
            notes.codes.push(new);
        } else if code.as_str().and_then(flower::seed).is_none() {
            notes.error(&format!("{at}.code"), "needs \"new\" or a code such as \"1A2B-3C4D-5E6F7\"");
        }
    }
    if let Some(list) = g.as_object_mut().and_then(|o| o.remove("pieces")) {
        let names = list.as_array().and_then(|l| l.iter().map(Value::as_str).collect::<Option<Vec<_>>>());
        match names.ok_or("needs a list of names: [\"Hearts\", \"Rings\"]".to_owned()).and_then(crate::worlds::Pieces::named) {
            Ok(all) => full["pieces"] = json!(all),
            Err(e) => notes.error(&format!("{at}.pieces"), e),
        }
    }
    // Left out of projects while there are none.
    full["words"] = json!("");
    if let Some(list) = g.as_object_mut().and_then(|o| o.remove("things")) {
        let Value::Array(list) = list else {
            return notes.error(&format!("{at}.things"), "needs a list of shapes: [\"Gear\", {\"type\": \"Skull\"}]");
        };
        let things = list.into_iter().enumerate().map(|(i, v)| {
            let mut v = if v.get("shape").is_some() { v } else { json!({ "shape": v }) };
            v["shape"] = shape(v["shape"].take());
            let mut thing = json!(crate::worlds::Thing::default());
            lay_over(notes, &format!("{at}.things[{i}]"), &mut thing, &mut v);
            thing
        });
        full["things"] = things.collect();
    }
    lay_over(notes, at, full, &mut g);
}

fn shape(mut v: Value) -> Value {
    if v.is_string() {
        v = json!({ "type": v });
    }
    if let Some(o) = v.as_object_mut() {
        if let Some(t) = o.get_mut("text") {
            if t.is_string() {
                *t = json!({ "says": t });
            }
            let written = o.get("structure").and_then(Value::as_str).is_some_and(|s| s.eq_ignore_ascii_case("writing"));
            if !written {
                o.entry("type").or_insert(json!("Text"));
            }
        }
        effects(o);
        if let Some(d) = o.get_mut("dance").and_then(Value::as_object_mut) {
            d.iter_mut().filter(|(k, _)| *k != "ripple").for_each(|(_, v)| step(v));
        }
        o.get_mut("path").into_iter().for_each(route);
        // A wrong size is reported later, under its own name.
        triple(&mut Notes::default(), "shape", o, "size", ["size_x", "size_y", "size_z"], true);
    }
    v
}

fn transform(notes: &mut Notes, at: &str, mut v: Value) -> Value {
    if let Some(o) = v.as_object_mut() {
        triple(notes, at, o, "scale", ["scale_x", "scale_y", "scale_z"], true);
        triple(notes, at, o, "rotate", ["rotate_x", "rotate_y", "rotate_z"], false);
        triple(notes, at, o, "move", ["add_x", "add_y", "add_z"], false);
        triple(notes, at, o, "turn", ["turn_x", "turn_y", "turn_z"], false);
        effects(o);
        if let Some(n) = o.remove("copies") {
            o.entry("iterations").or_insert(n);
        }
    }
    v
}

fn object(notes: &mut Notes, i: usize, v: Value) -> Value {
    let at = format!("objects[{i}]");
    let Value::Object(mut o) = v else {
        notes.error(&at, "needs { ... }");
        return json!({});
    };
    if let Some(s) = o.remove("shape") {
        o.insert("shape".into(), shape(s));
    }
    let given = o.remove("transform").map(|t| transform(notes, &format!("{at}.transform"), t));
    if let Some(name) = o.remove("pattern")
        && let Some(found) = notes.name(&format!("{at}.pattern"), "pattern", &name)
    {
        let mut p = Project { transform: Transform::default(), ..Project::default() };
        pattern(&mut p, found);
        let mut t = serde_json::to_value(p.transform).expect("serialises");
        if let Some(t) = t.as_object_mut() {
            t.remove("warp"); // unset, so a named warp still gets its usual strength
        }
        if let (Some(t), Some(Value::Object(g))) = (t.as_object_mut(), &given) {
            g.iter().for_each(|(k, v)| drop(t.insert(k.clone(), v.clone())));
        }
        o.insert("transform".into(), t);
        let slot = o.entry("shape").or_insert(json!({}));
        if let Some(s) = slot.as_object_mut() {
            s.entry("rule").or_insert(json!(p.shape.rule));
        }
    } else if let Some(g) = given {
        o.insert("transform".into(), g);
    }
    if o.get("parent").is_some_and(Value::is_null) {
        // The usual size is for growing on something much bigger.
        o.entry("size").or_insert(json!(1.0));
    }
    if let Some(p) = o.remove("palette")
        && let Some(three) = palette(notes, &format!("{at}.palette"), &p)
    {
        o.insert("own_colors".into(), json!(true));
        o.insert("colors".into(), json!(three));
    } else if o.contains_key("colors") {
        o.entry("own_colors").or_insert(json!(true));
    }
    Value::Object(o)
}

fn movement(notes: &mut Notes, i: usize, v: Value) -> Value {
    let at = format!("moves[{i}]");
    let Value::Object(mut o) = v else {
        notes.error(&at, "needs { ... }");
        return json!({});
    };
    let mut config = json!({});
    if let Some(t) = o.remove("transform") {
        config["transform"] = transform(notes, &format!("{at}.transform"), t);
    }
    if let Some(list) = o.remove("objects") {
        match list {
            Value::Array(a) => {
                let list: Vec<Value> = a.into_iter().enumerate().map(|(n, t)| transform(notes, &format!("{at}.objects[{n}]"), t)).collect();
                config["objects"] = Value::Array(list);
            }
            _ => notes.error(&format!("{at}.objects"), "needs a list with one { ... } per object, in the same order"),
        }
    }
    if let Some(c) = o.remove("camera") {
        let mut c = c;
        if let Some(m) = c.as_object_mut() {
            triple(notes, &format!("{at}.camera"), m, "travel", ["pan_x", "pan_y", "pan_z"], false);
            if let Some(d) = m.remove("orbit") {
                match d.as_f64() {
                    Some(d) => drop(m.insert("yaw_turns".into(), json!(d / 360.0))),
                    None => notes.error(&format!("{at}.camera.orbit"), "needs a number of degrees"),
                }
            }
            for (short, long) in [("tilt", "pitch_delta"), ("zoom", "zoom_delta"), ("lens", "fov_delta")] {
                if let Some(d) = m.remove(short) {
                    m.insert(long.into(), d);
                }
            }
        }
        config["camera_motion"] = c;
    }
    let mut item = json!({ "config": config });
    if let Some(s) = o.remove("seconds") {
        item["duration"] = s;
    }
    for (k, v) in o {
        item[k.as_str()] = v;
    }
    item
}

/// Lay the recipe over the full project, reporting whatever does not belong.
fn lay_over(notes: &mut Notes, at: &str, full: &mut Value, patch: &mut Value) {
    let path = |k: &str| if at.is_empty() { k.to_owned() } else { format!("{at}.{k}") };
    match (full, patch) {
        (Value::Object(f), Value::Object(p)) => {
            for (k, v) in p.iter_mut() {
                let here = path(k);
                if k == "stand" && at.starts_with("objects[") {
                    if !v.is_boolean() {
                        notes.error(&here, "needs true or false");
                    }
                    continue;
                }
                if k == "curve" && at.ends_with(".path") {
                    if notes.name(&here, k, v).is_some() {
                        notes.error(&format!("{at}.size"), "needs a number");
                    }
                    continue;
                }
                let Some(slot) = f.get_mut(k) else {
                    let last = at.rsplit('.').next().unwrap_or("");
                    let shortcuts: &[&str] = match last {
                        "" => &["about", "scene", "pattern", "palette", "background", "blur", "shadows", "ground", "moves", "loop"],
                        "shape" => &["size"],
                        "path" => &["curve", "size"],
                        "music" => &["file"],
                        "transform" => &["copies", "scale", "rotate", "move", "turn"],
                        "enters" | "leaves" => &["does", "seconds"],
                        "camera" => &["look_at", "fit"],
                        "camera_motion" => &["orbit", "tilt", "zoom", "travel", "lens"],
                        l if l.starts_with("objects[") => &["pattern", "palette", "stand", "arrives", "leaves", "lets_go", "holds"],
                        _ => &[],
                    };
                    let known: Vec<&str> = shortcuts.iter().copied().chain(f.keys().map(String::as_str)).collect();
                    notes.error(&here, format!("there is no such setting; {} has {}", if at.is_empty() { "a recipe" } else { at }, known.join(", ")));
                    continue;
                };
                // Names: "warp" is a kind in a shape but a number in a transform.
                if slot.is_string() && names().iter().any(|n| n.0 == k) {
                    if k != "preset"
                        && let Some(name) = notes.name(&here, k, v)
                    {
                        *v = json!(name);
                    }
                    *slot = v.clone();
                    continue;
                }
                let template = match k.as_str() {
                    "objects" if at.is_empty() => Some(json!(Object::default())),
                    "objects" => Some(json!(Transform::default())),
                    "maps" => Some(json!(IfsMap::default())),
                    "paths" => Some(json!(Route::default())),
                    "fractals" => Some(json!(Fractal::default())),
                    "lights" => Some(json!(Light::default())),
                    "items" => Some(json!(Keyframe::default())),
                    _ => None,
                };
                if let (Some(template), Some(list)) = (template, v.as_array_mut()) {
                    let mut made = vec![];
                    for (i, e) in list.iter_mut().enumerate() {
                        let mut whole = template.clone();
                        let shown = if k == "items" { format!("moves[{i}]") } else { format!("{here}[{i}]") };
                        lay_over(notes, &shown, &mut whole, e);
                        made.push(whole);
                    }
                    *slot = Value::Array(made);
                } else {
                    lay_over(notes, &here, slot, v);
                }
            }
        }
        (f, p) if at.ends_with("shape.guest") => {
            if !p.is_null() {
                guest(notes, at, f, p);
            }
        }
        (f, p) if at.ends_with(".flies") || at.ends_with(".dust") => {
            if p.is_null() {
                *f = Value::Null;
            } else {
                let mut way = if p.is_string() { json!({ "way": p }) } else { p.clone() };
                *f = json!(Scatter::default());
                lay_over(notes, at, f, &mut way);
            }
        }
        (f @ Value::Null, p) if EFFECTS.iter().any(|e| at.ends_with(&format!(".{}", e.0))) || at.ends_with(".path") || MAKEUP.iter().any(|m| at.ends_with(&format!(".{m}"))) => {
            if p.is_null() {
            } else if MAKEUP.iter().any(|m| at.ends_with(&format!(".{m}"))) {
                if at.starts_with("moves[") && p.is_u64() { *f = p.clone() } else { notes.error(at, "belongs in the transform of a move; at the start the \"shape\" says it, or \"pattern\" beside it") }
            } else if !at.starts_with("moves[") {
                notes.error(at, "belongs in the \"shape\"; only the transform of a move can change it");
            } else if at.ends_with(".path") {
                *f = p.clone();
            } else {
                *f = match at.rsplit('.').next() {
                    Some("tail") => json!(Tail::default()),
                    Some("wave") => json!(Wave::default()),
                    Some("magnet") => json!(Magnet::default()),
                    _ => json!(Surface::default()),
                };
                lay_over(notes, at, f, p);
            }
        }
        (f, p) if at.ends_with(".enters") || at.ends_with(".leaves") => {
            let key = if at.ends_with(".enters") { "enters" } else { "leaves" };
            if p.is_null() {
                *f = Value::Null;
            } else if !at.starts_with("moves[") {
                notes.error(at, "belongs in the transform of a move");
            } else {
                let mut more = if p.is_object() { p.clone() } else { json!({ "does": p }) };
                let o = more.as_object_mut().expect("made so above");
                let does = match o.remove("does") {
                    None => vec![],
                    Some(Value::Array(all)) => all,
                    Some(one) => vec![one],
                };
                let mut way = Passage::CUT;
                let choices = if key == "enters" { Passage::ENTRIES } else { Passage::EXITS };
                for name in does.iter().filter_map(|d| notes.name(at, key, d)) {
                    way.set(choices.iter().position(|c| *c == name).expect("one of them"), true);
                }
                let seconds = o.remove("seconds");
                *f = json!(way);
                lay_over(notes, at, f, &mut more);
                match seconds.map(|s| s.as_f64().filter(|s| *s > 0.0)) {
                    None => {}
                    // Below 0 until the length of the move is known.
                    Some(Some(s)) => f["part"] = json!(-s),
                    Some(None) => notes.error(&format!("{at}.seconds"), "needs a number above 0"),
                }
            }
        }
        (f, p) if at.ends_with(".enters.easing") || at.ends_with(".leaves.easing") => {
            if p.is_null() {
                *f = Value::Null;
            } else if let Some(name) = notes.name(at, "easing", p) {
                *f = json!(name);
            }
        }
        (f, p) if at.ends_with(".becomes") => {
            if p.is_null() {
                *f = p.clone();
            } else if !at.starts_with("moves[") {
                notes.error(at, "belongs in the transform of a move");
            } else if let Some(name) = notes.name(at, "type", p) {
                *f = json!(name);
            }
        }
        (Value::String(_), Value::String(new)) if !new.is_empty() && at.ends_with(".says") && !at.ends_with(".text.says") && !at.starts_with("moves[") => {
            notes.error(at, "belongs in the transform of a move; what it says at first is \"text\" in the shape");
        }
        // "parent": null stands alone, a number grows on that object.
        (f, p) if at.ends_with(".parent") => {
            if p.is_null() || p.is_u64() { *f = p.clone() } else { notes.error(at, "needs 0 for the main form, 1 for the first object, or null to stand alone") }
        }
        (f @ Value::Array(_), Value::Array(p)) if at.ends_with(".path.points") || (at.contains(".paths[") && at.ends_with(".points")) => {
            let good = |p: &Value| p.as_array().is_some_and(|a| a.len() == 3 && a.iter().all(Value::is_number));
            if p.len() != 1 && p.iter().all(good) { *f = json!(p) } else { notes.error(at, "needs two or more points: [ [x, y, z], ... ]") }
        }
        (Value::Array(f), Value::Array(p)) if f.len() == p.len() => {
            for (i, (f, p)) in f.iter_mut().zip(p).enumerate() {
                lay_over(notes, &format!("{at}[{i}]"), f, p);
            }
        }
        (f @ Value::Number(_), p @ Value::Number(_)) => {
            // Whole numbers stay whole: 3.0 is fine where 3 is wanted.
            let whole = f.is_i64() || f.is_u64();
            match p.as_f64() {
                Some(v) if whole && v.fract() != 0.0 => notes.error(at, "needs a whole number"),
                Some(v) if whole => *f = json!(v as i64),
                _ => *f = p.clone(),
            }
        }
        (f @ Value::Bool(_), p @ Value::Bool(_)) | (f @ Value::String(_), p @ Value::String(_)) => *f = p.clone(),
        (f, _) => {
            let want = match f {
                Value::Number(_) => "a number",
                Value::Bool(_) => "true or false",
                Value::String(_) => "text in quotes",
                Value::Array(a) if a.len() == 3 => "three values, or a colour like \"#ff8800\"",
                Value::Array(_) => "a list: [ ... ]",
                _ => "{ ... }",
            };
            notes.error(at, format!("needs {want}"));
        }
    }
}

/// Objects marked "stand" get their feet on the parent's surface, heads out.
fn stand(p: &mut Project, patch: &Value) {
    for i in 0..p.objects.len() {
        let asked = &patch["objects"][i];
        if asked["stand"] != json!(true) {
            continue;
        }
        let Some(parent) = p.objects[i].parent else { continue };
        let s = p.shape_of(parent);
        let reach = match p.objects[i].sides {
            Sides::Top | Sides::Ends => s.size_z,
            Sides::Around => (s.size_x + s.size_y) * 0.5,
            _ => (s.size_x + s.size_y + s.size_z) / 3.0,
        };
        let o = &mut p.objects[i];
        o.turn[1] += 90.0;
        if asked.get("distance").is_none() {
            // Sink a little, so no gap shows on a rounded surface.
            // In a field it is each thing that stands, not the field on edge.
            let field = o.shape.structure == StructureKind::Field;
            let part = if field { crate::equations::field_share(o.shape.structure_depth) } else { 1.0 };
            o.distance = 1.0 + 0.94 * o.size * o.shape.size_z * part / reach;
        }
    }
}

/// Point out numbers that had to be brought into range.
fn limited(notes: &mut Notes, at: &str, asked: &Value, got: &Value) {
    match (asked, got) {
        (Value::Object(a), Value::Object(g)) => {
            let passes = ["enters", "leaves"].map(|k| g.get(k).is_some_and(|p| !p.is_null()));
            for (k, v) in a.iter().filter(|(k, _)| !matches!(k.as_str(), "distance" | "turn")) {
                if let ("absent", Some(x), [true, _] | [_, true]) = (k.as_str(), v.as_f64(), passes) {
                    let whole = (passes[0] && x <= -0.999) || (passes[1] && x >= 0.999);
                    if x.abs() > 1.001 {
                        notes.warnings.push(format!("{at}.absent: {x} is out of range and became {}", x.signum()));
                    } else if !whole && (x - g[k].as_f64().unwrap_or(0.0)).abs() > 1e-3 {
                        notes.warnings.push(format!("{at}.absent: {x} does nothing, as the entry or exit of the move decides"));
                    }
                    // A number for the whole way became an entry or an exit.
                    continue;
                }
                if let Some(g) = g.get(k) {
                    limited(notes, &if at.is_empty() { k.clone() } else { format!("{at}.{k}") }, v, g);
                }
            }
        }
        (Value::Array(a), Value::Array(g)) => {
            a.iter().zip(g).enumerate().for_each(|(i, (a, g))| limited(notes, &format!("{at}[{i}]"), a, g));
            if a.len() > g.len() {
                notes.warnings.push(format!("{at}: only the first {} of {} are used", g.len(), a.len()));
            }
        }
        (Value::Number(a), Value::Number(g)) => {
            let (a, g) = (a.as_f64().unwrap_or(0.0), g.as_f64().unwrap_or(0.0));
            if (a - g).abs() > 1e-3 * a.abs().max(1.0) {
                notes.warnings.push(format!("{at}: {a} is out of range and became {g}"));
            }
        }
        (a, Value::Null) if !a.is_null() => notes.warnings.push(format!("{at} cannot be used here and was left out")),
        _ => {}
    }
}

/// Point out settings that cannot be seen.
fn idle(notes: &mut Notes, p: &Project) {
    for n in 0..=p.objects.len() {
        let at = if n == 0 { "transform".to_owned() } else { format!("objects[{}].transform", n - 1) };
        let (s, t) = (p.shape_of(n), if n == 0 { &p.transform } else { &p.objects[n - 1].transform });
        let moves = || p.keyframes.items.iter().map(|k| if n == 0 { &k.config.transform } else { &k.config.objects[n - 1] });
        let ever = |f: fn(&Transform) -> f32| std::iter::once(t).chain(moves()).any(|t| f(t) != 0.0);
        if s.warp == Warp::None && ever(|t| t.warp) {
            notes.warnings.push(format!("{at}.warp does nothing until shape.warp names a warp"));
        }
        if s.warp == Warp::None && !crate::equations::morphs(s.structure) && ever(|t| t.morph) {
            notes.warnings.push(format!("{at}.morph does nothing without a warp or an equation structure"));
        }
        if moves().any(|t| !t.says.is_empty()) && !p.writes(n) {
            notes.warnings.push(format!("{at}.says does nothing for a form that is no text; give it \"text\", or the structure Writing"));
        }
        if p.writes(n) && !s.text.font.is_empty() && !crate::letters::families().iter().any(|f| f.eq_ignore_ascii_case(&s.text.font)) {
            notes.warnings.push(format!("this computer has no font named \"{}\", so another one is used; --fonts lists them", s.text.font));
        }
        let apart = |o: usize| {
            let r = p.shape_of(o);
            let clock = |n: usize| p.keyframes.items.iter().map(move |k| if n == 0 { k.config.transform.morph } else { k.config.objects[n - 1].morph });
            crate::equations::moves(s.structure) && r.structure == s.structure && r.chance.seed == s.chance.seed
                && (r.structure_depth != s.structure_depth || r.fold_mode != s.fold_mode || !clock(o).eq(clock(n)))
        };
        if let Some(o) = (0..n).find(|o| apart(*o)) {
            let with = if o == 0 { "the main form".to_owned() } else { format!("objects[{}]", o - 1) };
            notes.warnings.push(format!("{at}: shares its seed with {with} but not its structure_depth, fold_mode or morph, so they will not match"));
        }
        if s.warp != Warp::None && s.structure == StructureKind::None && t.iterations <= 1.0 {
            notes.warnings.push(format!("{at}: a warp bends where copies go, so a single copy hardly shows it; add copies or a structure"));
        }
        if t.iterations > 1.0 && !moves().any(|t| *t != Transform::default()) {
            let still = |a: f32, b: f32| (a - b).abs() < 1e-6;
            if t.raise_step == 0.0 && [t.add_x, t.add_y, t.add_z, t.rotate_x, t.rotate_y, t.rotate_z, t.twist].iter().all(|v| still(*v, 0.0)) && [t.scale_x, t.scale_y, t.scale_z].iter().all(|v| still(*v, 1.0)) {
                notes.warnings.push(format!("{at}: every copy lies exactly on the last; add a move, a turn or a scale, or a pattern"));
            }
        }
    }
    for n in (0..=p.objects.len()).filter(|n| p.shape_of(*n).wave.order != WaveOrder::None) {
        let at = if n == 0 { "shape".to_owned() } else { format!("objects[{}].shape", n - 1) };
        if !p.waves(n) {
            notes.warnings.push(format!("{at}.wave delays what the moves change about this form itself, and no move changes it"));
        } else if !crate::ifs::has_order(p, n) {
            notes.warnings.push(format!("{at}.wave needs more than one copy to run through"));
        }
    }
    let flies = |n: usize| {
        let start = if n == 0 { &p.transform } else { &p.objects[n - 1].transform };
        start.flies.is_some() || p.keyframes.items.iter().any(|k| if n == 0 { k.config.transform.flies } else { k.config.objects[n - 1].flies }.is_some())
    };
    for n in (0..=p.objects.len()).filter(|n| flies(*n) && !p.scatters(*n)) {
        let at = if n == 0 { "transform".to_owned() } else { format!("objects[{}].transform", n - 1) };
        notes.warnings.push(format!("{at}: \"flies\" only says how it comes apart; give a move \"scatter\": 1 in its transform, and a later one -1 to gather"));
    }
    for n in 0..=p.objects.len() {
        let mut q = p.clone();
        if (p.shape_of(n).path.points.len() > 1 || !p.shape_of(n).paths.is_empty()) && q.travels_mut(n).all(|t| *t == 0.0) {
            let at = if n == 0 { "shape".to_owned() } else { format!("objects[{}].shape", n - 1) };
            notes.warnings.push(format!("{at}.path is not travelled; give the moves \"travel\" in the transform, 1 for the whole way"));
        }
    }
    for n in 0..=p.objects.len() {
        let at = |what: &str| if n == 0 { what.to_owned() } else { format!("objects[{}].{what}", n - 1) };
        if crate::magnet::is_magnet(p, n) {
            if !p.listed().any(|o| crate::magnet::reaches(p, n, o)) {
                notes.warnings.push(format!("{} moves nothing: it leaves alone what it grows on, what grows on it, and other magnets; give it \"parent\": null", at("shape.magnet")));
            }
        } else if p.shape_of(n).magnet != Magnet::default() {
            notes.warnings.push(format!("{} needs \"does\" and a strength other than 0", at("shape.magnet")));
        } else if std::iter::once(if n == 0 { &p.transform } else { &p.objects[n - 1].transform }).chain(p.keyframes.items.iter().map(|k| if n == 0 { &k.config.transform } else { &k.config.objects[n - 1] })).any(|t| t.rest != 0.0) {
            notes.warnings.push(format!("{} only matters for a magnet", at("transform.rest")));
        }
    }
    for n in 0..=p.objects.len() {
        let at = if n == 0 { "shape.surface".to_owned() } else { format!("objects[{}].shape.surface", n - 1) };
        let s = p.shape_of(n).surface;
        if s.look == Look::Plain && s != Surface::default() {
            notes.warnings.push(format!("{at} needs a \"look\": \"Mirror\" or \"Glass\""));
        } else if p.material.hollow && (s.look != Look::Plain || p.steps(n).any(|s| s.surface.is_some_and(|s| s.look != Look::Plain))) {
            notes.warnings.push(format!("{at} needs solid forms; choose a finish without lines, such as Porcelain"));
        }
    }
    let (shadows, ground) = (p.material.shadows, p.material.ground);
    if shadows.on && (p.material.hollow || p.material.additive) {
        notes.warnings.push("shadows need solid forms that do not add light; choose a finish such as Porcelain or Matte Solid".into());
    } else if shadows.on && p.material.alpha < 99.5 {
        notes.warnings.push("see-through forms cast pale shadows but none show on them; for those use a solid finish".into());
    }
    if ground.seen == GroundLook::Shadows && !shadows.on {
        notes.warnings.push("ground \"Shadows\" is invisible without \"shadows\": true".into());
    }
    let danced = p.music.glow.amount != 0.0 || p.music.zoom.amount != 0.0 || (0..=p.objects.len()).any(|n| p.shape_of(n).dance.is_on());
    if danced && p.view.audio_file.is_empty() {
        notes.warnings.push("nothing dances without a song; add \"music\": \"song.mp3\"".into());
    } else if !danced && !p.view.audio_file.is_empty() {
        notes.warnings.push("the song is only heard; add a \"dance\" to a shape, or glow or zoom to the music, to make something follow it".into());
    }
    if p.view.blur.motion > 0.0 && p.view.blur.lens == 0.0 && p.keyframes.items.iter().all(|k| k.config == KeyframeConfig { objects: vec![Transform::default(); p.objects.len()], ..KeyframeConfig::default() }) {
        notes.warnings.push("blur.motion needs moves: nothing moves here".into());
    }
    let tails = (0..=p.objects.len()).any(|n| p.trails(n, |_| true));
    if (0..=p.objects.len()).any(|n| p.trails(n, Tail::gives_light)) && (p.material.hollow || p.material.additive || p.material.alpha < 99.5) && ground.seen != GroundLook::Stage {
        notes.warnings.push("the light of a tail falls only on solid forms and on \"ground\": \"Stage\"; choose a finish such as Porcelain or add the ground".into());
    }
    let still = |k: &Keyframe| k.config.transform == Transform::default() && k.config.objects.iter().all(|t| *t == Transform::default());
    if tails && p.keyframes.items.iter().all(still) {
        notes.warnings.push("a tail only shows behind copies that move, and only the camera moves here".into());
    }
    if p.hide_main && p.objects.iter().all(|o| !o.visible) {
        notes.warnings.push("nothing is visible: hide_main is on and there is no visible object".into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A film that was stopped has to go on with the flowers it began with.
    #[test]
    fn a_recipe_left_to_chance_can_be_cooked_again() {
        let text = r#"{"objects": [{"parent": null, "shape": {"guest": "Flower"}}, {"parent": null, "shape": {"guest": {"world": "Galaxy", "code": "new"}}}, {"parent": null, "shape": {"guest": {"world": "Tree", "code": "1A2B-3C4D-5E6F7"}}}], "moves": [{"seconds": 5}]}"#;
        let (a, b) = (cook(text).unwrap(), cook(text).unwrap());
        assert!(a.codes.len() == 2 && a.codes != b.codes && a.project != b.project);
        let again = cook_again(text, None, &a.codes).unwrap();
        assert!(again.project == a.project && again.codes == a.codes);
    }

    #[test]
    fn a_guest_is_named_or_described() {
        let p = cook(r#"{"shape": {"guest": "kaleidoscope", "size": 6}, "objects": [
            {"parent": null, "shape": {"guest": {"world": "Flower", "code": "1A2B-3C4D-5E6F7", "start": 2}}},
            {"parent": null, "shape": {"guest": {"closes": true}}}]}"#).unwrap().project;
        let [a, b, c] = [0, 1, 2].map(|n| p.shape_of(n).guest.clone().unwrap());
        assert_eq!((a.order.world, a.again, p.shape.size_x), (crate::worlds::World::Kaleidoscope, true, 6.0));
        assert_eq!((flower::code(b.code).as_str(), b.start, b.again), ("1A2B-3C4D-5E6F7", 2.0, false));
        assert!(c.again && c.code != a.code && c.code != 0);
        let p = cook(r#"{"shape": {"guest": {"world": "Kaleidoscope", "pieces": ["hearts", "Rings"]}}}"#).unwrap().project;
        assert_eq!(p.shape.guest.unwrap().order.pieces.names(), ["Rings", "Hearts"]);
        assert!(cook(r#"{"shape": {"guest": {"world": "Kaleidoscope", "pieces": ["teapots"]}}}"#).unwrap_err().contains("no piece \"teapots\""));
        let p = cook(r##"{"shape": {"guest": {"world": "Kaleidoscope", "words": "Hope, 2027", "things": ["Gear", {"shape": {"type": "Skull", "size": 3}, "colors": ["#cc0000", "#cc0000", "#cc0000"]}]}}}"##).unwrap().project;
        let order = p.shape.guest.unwrap().order;
        assert_eq!((order.spoken(), order.things[0].shape.kind, order.things[1].shape.size_x), (vec!["Hope", "2027"], ShapeKind::Gear, 3.0));
        assert!(cook(r#"{"shape": {"guest": {"world": "Kaleidoscope", "things": ["Teapot"]}}}"#).is_err());
        let wrong = cook(r#"{"shape": {"guest": {"world": "Rose", "code": "rose", "sped": 2}}}"#).unwrap_err();
        for part in ["Kaleidoscope, Planets", "guest.code", "guest.sped"] {
            assert!(wrong.contains(part), "{part}: {wrong}");
        }
    }

    #[test]
    fn objects_let_go_and_leave_tails() {
        let recipe = |more: &str| format!(r#"{{"objects": [{{"shape": {{"type": "Cone", "tail": "tail"}}{more}}}], "moves": [{{"transform": {{"rotate": [0, 0, 9]}}}}, {{}}, {{}}]}}"#);
        let made = cook(&recipe(r#", "lets_go": 1, "holds": 3"#)).unwrap();
        assert!(made.warnings.is_empty(), "{:?}", made.warnings);
        let p = made.project;
        assert_eq!((p.grip_of(1), p.follows(1), p.shape_of(1).tail.style), ((Some(0), Some(2)), false, TailStyle::Tail));
        assert!(cook(&recipe(r#", "lets_go": 2, "holds": 2"#)).unwrap_err().contains("later move"));
        assert!(cook(r#"{"shape": {"type": "Cone", "tail": "Smoke"}}"#).unwrap_err().contains("Echoes"));
        let soft = cook(r#"{"blur": {"motion": 0.5, "lens": 0.3}}"#).unwrap();
        assert_eq!((soft.project.view.blur.motion, soft.project.view.blur.samples, soft.warnings.len()), (0.5, 48, 0));
        assert_eq!(cook(r#"{"blur": {"motion": 0.5}}"#).unwrap().warnings.len(), 1);
        let c = cook(r#"{"shape": "Cube", "objects": [{}], "moves": [{"transform": {"becomes": "sphere"}}, {}, {"transform": {"becomes": "star"}, "objects": [{"becomes": "gem"}]}]}"#).unwrap().project;
        assert_eq!(c.forms_of(0).iter().map(|s| s.kind).collect::<Vec<_>>(), [ShapeKind::Cube, ShapeKind::Sphere, ShapeKind::Star]);
        assert_eq!(c.forms_of(1)[1].kind, ShapeKind::Gem);
        assert!(cook(r#"{"transform": {"becomes": "Star"}}"#).unwrap_err().contains("a move"));
        assert!(cook(r#"{"moves": [{"transform": {"becomes": "Blob"}}]}"#).unwrap_err().contains("Blob"));
        let c = cook(r#"{"shape": "Cube", "transform": {"flies": "swirl"}, "objects": [{}, {"takes_moves": false}], "moves": [{"transform": {"scatter": 1}}, {"transform": {"scatter": -1}}, {"transform": {"scatter": 1, "flies": {"way": "wind", "reach": 2}}}]}"#).unwrap();
        assert!(c.warnings.is_empty(), "{:?}", c.warnings);
        let ways: Vec<_> = crate::timeline::states(&c.project).map(|s| (s.transform.flight().way, s.transform.flight().reach)).collect();
        assert_eq!(ways, [(ScatterWay::Swirl, 0.6), (ScatterWay::Swirl, 0.6), (ScatterWay::Swirl, 0.6), (ScatterWay::Wind, 2.0)]);
        assert!(cook(r#"{"moves": [{"transform": {"flies": "sideways"}}]}"#).unwrap_err().contains("Burst"));
        assert_eq!([0, 1, 2].map(|n| c.project.scattered_by(n)), [Some(0), Some(0), None]);
        assert_eq!(cook(r#"{"shape": "Cube", "transform": {"flies": "wind"}}"#).unwrap().warnings.len(), 1);
        let magnet = |m: &str, on: &str| cook(&format!(r#"{{"shape": "Cube", "objects": [{{"parent": {on}, "shape": {{"type": "Sphere", "magnet": {m}}}, "transform": {{"rest": 1}}}}], "moves": [{{"objects": [{{"rest": -1}}]}}]}}"#));
        let c = magnet(r#""swirl""#, "null").unwrap();
        assert_eq!((c.project.objects[0].shape.magnet.does, c.warnings.len()), (Force::Swirl, 0), "{:?}", c.warnings);
        assert_eq!(magnet(r#"{"does": "push", "reach": 2}"#, "0").unwrap().warnings.len(), 1);
        assert_eq!(magnet(r#"{"reach": 2}"#, "null").unwrap().warnings.len(), 1);
        assert!(magnet(r#""lick""#, "null").is_err());
        let surface = |s: &str, m: &str| cook(&format!(r#"{{"shape": {{"type": "Cube", "surface": {s}}}, "material": {m}}}"#));
        let c = surface(r#""glass""#, r#""Porcelain""#).unwrap();
        assert_eq!((c.project.shape.surface.look, c.warnings.len()), (Look::Glass, 0), "{:?}", c.warnings);
        assert_eq!(surface(r#"{"tint": 1}"#, r#""Porcelain""#).unwrap().warnings.len(), 1);
        assert_eq!(surface(r#""mirror""#, r#""Neon Cyan""#).unwrap().warnings.len(), 1);
        assert!(surface(r#""mud""#, r#""Porcelain""#).is_err());
        let c = cook(r#"{"shape": {"type": "Cube", "size": 2}, "shadows": true, "ground": "stage", "material": {"ambient": 0.3}}"#).unwrap();
        let m = &c.project.material;
        assert_eq!((m.shadows, m.ground.seen, m.ambient, c.warnings.len()), (Shadows { on: true, ..Shadows::default() }, GroundLook::Stage, 0.3, 0), "{:?}", c.warnings);
        assert!((m.ground.height + 1.0).abs() < 0.01 && m.ground.size > 2.0, "{:?}", m.ground);
        let c = cook(r#"{"shadows": {"softness": 0}, "ground": {"seen": "Shadows", "height": -7}, "material": "Porcelain"}"#).unwrap();
        assert_eq!((c.project.material.shadows.on, c.project.material.shadows.softness, c.project.material.ground.height), (true, 0.0, -7.0));
        assert_eq!(cook(r#"{"shadows": true, "material": "Neon Cyan"}"#).unwrap().warnings.len(), 1);
        assert_eq!(cook(r#"{"ground": "Shadows"}"#).unwrap().warnings.len(), 1);
        assert!(cook(r#"{"ground": "mud"}"#).is_err() && cook(r#"{"shadows": {"soft": 1}}"#).is_err());
        let lamp = |m: &str| cook(&format!(r#"{{"shape": {{"type": "Cone", "tail": {{"style": "Tail", "light": 1}}}}, "moves": [{{"transform": {{"turn": [0, 0, 90]}}}}], {m}}}"#)).unwrap();
        assert_eq!((lamp(r#""material": "Porcelain""#).project.shape.tail.light, lamp(r#""material": "Porcelain""#).warnings.len()), (1.0, 0));
        assert_eq!((lamp(r#""material": "Neon Cyan""#).warnings.len(), lamp(r#""material": "Neon Cyan", "ground": "Stage""#).warnings.len()), (1, 0));
        let path = |path: &str, travel: f32| cook(&format!(r#"{{"shape": {{"type": "Cube", "path": {path}}}, "moves": [{{"transform": {{"travel": {travel}}}}}]}}"#));
        let c = path(r#"{"curve": "figure eight", "size": 4, "by": "parade"}"#, 1.0).unwrap();
        assert_eq!((c.project.shape.path.points.len(), c.project.shape.path.closed, c.project.shape.path.by, c.warnings.len()), (12, true, PathWay::Parade, 0));
        assert_eq!(path("[[0,0,0],[1,2,3],[4,4,4]]", 0.0).unwrap().warnings.len(), 1);
        assert!(path(r#""Squiggle""#, 1.0).unwrap_err().contains("Figure Eight") && path("[[0,0],[1,2]]", 1.0).unwrap_err().contains("points"));
        let dance = |music: &str, dance: &str| cook(&format!(r#"{{"shape": {{"type": "Cube", "dance": {dance}}}, "music": {music}}}"#));
        let c = dance(r#"{"file": "a.mp3", "start": 3, "glow": 0.7}"#, r#"{"pulse": "treble", "spin": 0.2, "jump": {"to": "Bass", "fade": 1}, "ripple": 1}"#).unwrap();
        let (m, d) = (c.project.music, c.project.shape.dance);
        assert_eq!((c.project.view.audio_file.as_str(), m.start, m.glow.amount, m.glow.to, c.warnings.len()), ("a.mp3", 3.0, 0.7, MusicPart::Beat, 0));
        assert_eq!((d.pulse.to, d.pulse.amount, d.spin.amount, d.spin.to, d.jump.fade, d.ripple), (MusicPart::Treble, 0.5, 0.2, MusicPart::Volume, 1.0, 1.0));
        assert_eq!((dance(r#""a.mp3""#, "{}").unwrap().warnings.len(), dance("{}", r#"{"size": 1}"#).unwrap().warnings.len()), (1, 1));
        assert!(dance(r#""a.mp3""#, r#"{"size": "Drums"}"#).unwrap_err().contains("Treble") && dance(r#""a.mp3""#, r#"{"wobble": 1}"#).unwrap_err().contains("ripple"));
        let wave = |copies: u8, turn: u8| cook(&format!(r#"{{"shape": {{"type": "Cone", "wave": "first to last"}}, "transform": {{"copies": {copies}, "move": [1, 0, 0]}}, "moves": [{{"transform": {{"turn": [0, 0, {turn}]}}}}]}}"#)).unwrap();
        assert_eq!((wave(9, 90).project.shape.wave.order, wave(9, 90).warnings.len()), (WaveOrder::Outward, 0));
        assert_eq!((wave(9, 0).warnings.len(), wave(1, 90).warnings.len()), (1, 1));
        assert_eq!(cook(r#"{"shape": {"type": "Cone", "tail": "Path"}}"#).unwrap().warnings.len(), 1);
    }

    #[test]
    fn a_move_changes_lasting_effects() {
        let c = cook(r#"{"shape": {"type": "Cube", "tail": {"style": "Tail", "seconds": 3}}, "transform": {"copies": 5, "move": [1, 0, 0]},
            "objects": [{"shape": "Cone", "parent": null}],
            "moves": [{"transform": {"turn": [0, 0, 90]}}, {"transform": {"tail": {"width": 2}, "wave": "first to last", "turn": [0, 0, 90]}},
                {"transform": {"tail": "None", "surface": "Glass"}, "objects": [{"path": {"curve": "Circle", "size": 3}, "travel": 1, "magnet": "Push"}]},
                {"objects": [{"path": "None", "magnet": {"strength": 0.3}}]}]}"#).unwrap();
        let p = &c.project;
        // What a move leaves out goes on as it was.
        let tail = p.step_of(0, 1).tail.unwrap();
        assert_eq!((tail.style, tail.seconds, tail.width), (TailStyle::Tail, 3.0, 2.0));
        assert_eq!((p.step_of(0, 2).tail.unwrap().style, p.step_of(0, 2).surface.unwrap().look), (TailStyle::None, Look::Glass));
        assert_eq!(p.step_of(0, 1).wave.unwrap().order, WaveOrder::Outward);
        assert_eq!((p.step_of(1, 2).path, p.step_of(1, 3).path, p.objects[0].shape.paths.len()), (Some(1), Some(0), 1));
        let magnet = p.step_of(1, 3).magnet.unwrap();
        assert_eq!((magnet.does, magnet.strength), (Force::Push, 0.3));
        assert_eq!(c.warnings, Vec::<String>::new());
        let wrong = |t: &str| cook(&format!(r#"{{"shape": "Cube", "moves": [{{"transform": {t}}}]}}"#)).unwrap_err();
        assert!(wrong(r#"{"path": "Squiggle"}"#).contains("moves[0].transform.path"));
        assert!(wrong(r#"{"tail": "Comet"}"#).contains("Echoes"));
        assert!(cook(r#"{"shape": "Cube", "transform": {"tail": "Tail"}}"#).unwrap_err().contains("belongs in the \"shape\""));
        // A finished project is a recipe too.
        let mut again = serde_json::to_value(p).unwrap();
        again.as_object_mut().unwrap().remove("project");
        again.as_object_mut().unwrap().remove("version");
        let again = cook(&again.to_string()).unwrap().project;
        assert_eq!((again.keyframes, again.objects), (p.keyframes.clone(), p.objects.clone()));
    }

    #[test]
    fn nothing_in_a_recipe_is_lost_in_silence() {
        let wrong = |r: &str| cook(r).map(|c| c.warnings).unwrap_err();
        // A move for an object that is not there.
        assert!(wrong(r#"{"moves": [{"objects": [{"rotate": [0, 0, 90]}]}]}"#).contains("moves[0].objects[0]"));
        // Paths and fractals by a number that does not exist. Zero is the shape's own or none.
        let both = wrong(r#"{"moves": [{}, {"transform": {"path": 999, "fractal": 1}}]}"#);
        assert!(both.contains("moves[1].transform.path") && both.contains("moves[1].transform.fractal"), "{both}");
        assert!(cook(r#"{"moves": [{"transform": {"path": 0, "fractal": 0}}]}"#).is_ok());
        let listed = |k: u32| format!(r#"{{"shape": {{"type": "Cube", "paths": [{{"points": [[0, 0, 0], [1, 0, 0]]}}]}}, "moves": [{{"transform": {{"path": {k}}}}}]}}"#);
        assert!(cook(&listed(1)).is_ok() && cook(&listed(2)).is_err());
        // Coming in twice, or going while away.
        let twice = cook(r#"{"moves": [{"transform": {"enters": "Fade"}}, {"transform": {"enters": "Grow"}}]}"#).unwrap();
        assert_eq!(twice.warnings, ["moves[1].transform.enters does nothing, as the object is there already"]);
        // The short way and the long one together.
        let both = |short: &str, moves: &str| cook(&format!(r#"{{"objects": [{{"shape": "Cone", "parent": null, {short}}}], "moves": [{moves}]}}"#));
        let c = both(r#""arrives": 2"#, r#"{}, {"objects": [{"enters": "Fade"}]}, {"objects": [{"leaves": "Shrink"}]}, {"objects": [{"enters": "Turn"}]}"#).unwrap();
        let p = &c.project;
        assert!(c.warnings.is_empty() && !p.eye(1, Some(0)), "{:?}", c.warnings);
        assert!(p.passages(1, 1).0.unwrap().fade && p.passages(1, 2).1.is_some() && p.passages(1, 3).0.unwrap().turn != 0.0);
        let c = both(r#""arrives": 1, "leaves": 2"#, r#"{}, {}, {"objects": [{"enters": "Fade"}]}"#).unwrap();
        assert!(c.project.passages(1, 0).0 == Some(Passage::GROW) && c.project.passages(1, 1).1 == Some(Passage::GROW) && c.project.eye(1, Some(2)));
        let error = both(r#""arrives": 2"#, r#"{"objects": [{"enters": "Fade"}]}, {}"#).unwrap_err();
        assert!(error.contains("objects[0].arrives") && error.contains("moves[0].objects[0]"), "{error}");
        assert!(both(r#""leaves": 3"#, r#"{}, {"objects": [{"leaves": "Fade"}]}, {}"#).unwrap_err().contains("objects[0].leaves"));
        // The short way and the long one say the same, also with several returns.
        for (parent, tail) in [("null", ""), ("0", ""), ("null", r#", {"objects": [{"leaves": "Fade"}]}, {"objects": [{"enters": "Turn"}]}"#)] {
            let form = |own: &str, second: &str| {
                let c = cook(&format!(r#"{{"objects": [{{"shape": "Cone", "parent": {parent}{own}}}], "moves": [{{}}, {second}, {{}}, {{"objects": [{{"enters": "Fade"}}]}}{tail}]}}"#)).unwrap();
                assert!(c.warnings.is_empty(), "{:?}", c.warnings);
                c.project
            };
            let (short, long) = (form(r#", "leaves": 2"#, "{}"), form("", r#"{"objects": [{"leaves": "Shrink"}]}"#));
            assert_eq!([0, 1, 2, 3].map(|i| short.eye(1, Some(i))), [true, true, false, true]);
            assert_eq!((short.transform, &short.objects, &short.keyframes), (long.transform, &long.objects, &long.keyframes));
        }
        // A move that hides it means that it was there, unless it comes in there.
        let eyes = |own: &str, second: &str| {
            let c = both(own, &format!(r#"{{}}, {{"objects": [{second}]}}, {{}}, {{"objects": [{{"enters": "Fade"}}]}}"#)).unwrap();
            assert!(c.warnings.is_empty(), "{:?}", c.warnings);
            [0, 1, 2, 3].map(|i| c.project.eye(1, Some(i)))
        };
        let plain = r#""size": 1"#;
        assert_eq!(eyes(plain, r#"{"hidden": true}"#), [true, false, false, true]);
        assert_eq!(eyes(plain, r#"{"hidden": true, "leaves": "Shrink"}"#), [true, false, false, true]);
        assert_eq!(eyes(plain, r#"{"hidden": true, "enters": "Grow"}"#), [false, false, false, true]);
        assert_eq!(eyes(r#""transform": {"absent": 0}"#, r#"{"hidden": true, "enters": "Grow"}"#), [true, false, false, true]);
        assert_eq!(eyes(r#""transform": {"absent": 1}"#, r#"{"hidden": true}"#), [false, false, false, true]);
        // So does one that takes it away by a number.
        assert_eq!(eyes(plain, r#"{"absent": 1}"#), [true, true, false, true]);
        // A wrong number is told, and one that an entry or exit overrules.
        for (move_, says) in [(r#"{"absent": 4}"#, "4 is out of range and became 1"), (r#"{"absent": -4}"#, "-4 is out of range and became -1"), (r#"{"absent": 1}"#, ""), (r#"{"absent": 0.4}"#, ""),
            (r#"{"leaves": "Fade", "absent": 0.4}"#, "0.4 does nothing"), (r#"{"leaves": "Fade", "absent": 1}"#, ""), (r#"{"leaves": "Fade", "absent": 0}"#, "")]
        {
            let c = both(plain, &format!(r#"{{"objects": [{move_}]}}"#)).unwrap();
            assert!(c.warnings.len() == !says.is_empty() as usize && c.warnings.iter().all(|w| w.starts_with("moves[0].objects[0].absent") && w.contains(says)), "{move_}: {:?}", c.warnings);
        }
        // While the entry waits or the eye is closed, the number stays and is no mistake.
        for x in [0.1, 0.125, 0.25, 0.4, 0.5, 0.8] {
            for (start, more, says) in [(0, "", "enters does nothing"), (1, "", "does nothing, as the entry or exit"), (0, r#", "hidden": true"#, "")] {
                let c = both(&format!(r#""transform": {{"absent": {start}}}"#), &format!(r#"{{"objects": [{{"enters": "Grow", "absent": {x}{more}}}]}}"#)).unwrap();
                assert!(c.warnings.len() == !says.is_empty() as usize && c.warnings.iter().all(|w| w.contains(says)), "{x} {start} {more}: {:?}", c.warnings);
            }
        }
        // Later than its first entry, it is still away before that.
        let c = both(r#""leaves": 3"#, r#"{}, {"objects": [{"enters": "Fade"}]}, {}"#).unwrap();
        assert_eq!([0, 1, 2].map(|i| c.project.eye(1, Some(i))), [false, true, true]);
        // There from the start when the recipe says so, even if an entry then waits.
        let c = both(r#""transform": {"absent": 0}"#, r#"{}, {"objects": [{"enters": "Fade"}]}"#).unwrap();
        assert!(c.project.eye(1, Some(0)) && c.warnings.len() == 1, "{:?}", c.warnings);
        // More than there is room for.
        let crowd = format!(r#"{{"objects": [{}]}}"#, vec![r#"{"shape": "Cube"}"#; 400].join(","));
        assert!(cook(&crowd).is_err() || cook(&crowd).unwrap().warnings.iter().any(|w| w.starts_with("objects: only the first")));
    }

    #[test]
    fn a_move_changes_how_copies_are_made() {
        let p = cook(r#"{ "shape": "Cube", "transform": { "copies": 5, "move": [1, 0, 0] }, "objects": [{ "shape": "Cube" }], "moves": [
            { "transform": { "pattern": "Nautilus", "symmetry": { "fold_mode": "PolyFold", "fold_count": 5 } } },
            { "transform": { "pattern": { "copies": 7 }, "fractal": "Menger sponge", "bend": "Twist", "change": "At once" },
              "objects": [{ "fractal": { "structure": "Menger sponge", "structure_depth": 1 } }] },
            { "transform": { "fractal": "None", "symmetry": "None", "bend": "None", "pattern": "None" } } ] }"#).unwrap().project;
        let first = p.step_of(0, 0).pattern.unwrap();
        assert!(first.iterations > 5.0);
        // What is left out stays as it was.
        assert_eq!(p.step_of(0, 1).pattern, Some(Pattern { iterations: 7.0, ..first }));
        assert_eq!((p.shape_after(0, 2).structure, p.shape_after(0, 2).fold_count, p.shape_after(1, 2).structure_depth), (StructureKind::Menger, 5, 1));
        assert_eq!((p.step_of(0, 1).bend.unwrap().warp, p.step_of(0, 1).change), (Warp::Twist, Change::Cut));
        let end = p.shape_after(0, 3);
        assert_eq!((end.structure, end.fold_mode, p.step_of(0, 2).pattern.unwrap().iterations), (StructureKind::None, FoldMode::None, 1.0));
        for wrong in [r#"{ "moves": [{ "transform": { "fractal": "Spnge" } }] }"#, r#"{ "moves": [{ "transform": { "symmetry": { "fold": 3 } } }] }"#, r#"{ "transform": { "bend": "Twist" } }"#] {
            assert!(cook(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn objects_arrive_and_leave_with_moves() {
        let recipe = |stay: &str| format!(r#"{{"objects": [{{"shape": "Cone"{stay}}}], "moves": [{{}}, {{}}, {{}}]}}"#);
        let p = cook(&recipe(r#", "arrives": 2, "leaves": 3"#)).unwrap().project;
        assert_eq!(p.stay_of(1), (Some(1), Some(2)));
        assert_eq!(cook(&recipe("")).unwrap().project.stay_of(1), (None, None));
        assert!(cook(&recipe(r#", "arrives": 4"#)).unwrap_err().contains("objects[0].arrives: needs the number of a move, 1 to 3"));
        assert!(cook(&recipe(r#", "arrives": 2, "leaves": 2"#)).unwrap_err().contains("later move"));
        // Or move by move, as often as one likes, the main form too.
        let moves = |m: &str| cook(&format!(r#"{{"objects": [{{"shape": "Cone", "parent": null}}], "moves": [{m}]}}"#));
        let p = moves(r#"{"objects": [{"enters": "grow", "leaves": "just hide"}]}, {"transform": {"leaves": "Shrink"}}, {"objects": [{"enters": "Just show"}]}"#).unwrap().project;
        let eyes = |n| [0, 1, 2].map(|i| p.eye(n, Some(i)));
        assert_eq!((eyes(0), eyes(1)), ([true, true, false], [true, false, true]));
        assert!(!p.eye(1, None) && p.step_of(1, 0).enters == Some(Passage::GROW));
        assert!(moves(r#"{"transform": {"enters": "explode"}}"#).unwrap_err().contains("Just show, Grow"));
        let p = moves(r#"{"seconds": 4, "transform": {"enters": ["Fade", "fly"]}, "objects": [{"enters": {"does": "gather", "dust": "swirl", "seconds": 1, "easing": "bounce"}, "leaves": {"fly": "Above", "turn": 90}}]}"#).unwrap().project;
        let (main, one) = (p.step_of(0, 0).enters.unwrap(), p.step_of(1, 0));
        assert!(main.fade && main.fly == Side::Left && main.part == 1.0 && !main.grow);
        let (comes, goes) = (one.enters.unwrap(), one.leaves.unwrap());
        assert_eq!((comes.dust.unwrap().way, comes.part, comes.easing), (ScatterWay::Swirl, 0.25, Some(Easing::Bounce)));
        assert_eq!((goes.fly, goes.turn, goes.fade), (Side::Above, 90.0, false));
        assert!(moves(r#"{"transform": {"enters": {"does": "Fade", "speed": 3}}}"#).unwrap_err().contains("does, seconds"));
    }

    #[test]
    fn shortcuts_reach_the_full_format() {
        let p = cook(
            r##"{
            "about": "a test", "shape": {"type": "sphere", "size": [3, 2, 1], "faces": 80}, "pattern": "nautilus",
            "transform": {"copies": 20, "rotate": [0, 5, 30]}, "material": "gold", "palette": ["#ff0000", "#00ff00", "#0000ff"],
            "background": ["#101010", "#203040"], "loop": true,
            "objects": [{"shape": "Turret", "sides": "everywhere", "side_count": 9, "stand": true, "size": 0.2, "palette": "Ice"},
                        {"parent": null, "position": [5, 0, 0], "shape": {"type": "Cube", "warp": "Twist"}, "pattern": "Snake"}],
            "moves": [{"seconds": 3, "easing": "smooth", "camera": {"orbit": 180, "travel": [1, 2, 3]}, "transform": {"scale": 1.1}, "objects": [{"rotate": [0, 0, 9]}]}]
        }"##,
        )
        .unwrap()
        .project;
        assert_eq!((p.shape.kind, p.shape.size_x, p.shape.size_z), (ShapeKind::Sphere, 3.0, 1.0));
        // The pattern's own values stay where nothing overrides them.
        assert_eq!((p.transform.iterations, p.transform.rotate_y, p.transform.add_x), (20.0, 5.0, 1.6));
        assert_eq!((p.material.preset.as_str(), p.material.gradient_mid), ("Gold", [0, 255, 0]));
        assert!(p.view.background_gradient && p.view.background_top == [32, 48, 64] && p.animation.seamless_loop);
        assert!(p.objects[0].own_colors && p.objects[0].turn == [0.0, 90.0, 0.0] && p.objects[0].distance > 1.0);
        assert_eq!((p.objects[1].parent, p.objects[1].shape.rule, p.objects[1].transform.warp), (None, IterationRule::Alternate, 1.0));
        let k = &p.keyframes.items[0];
        assert_eq!((k.duration, k.easing, k.config.camera_motion.yaw_turns, k.config.camera_motion.pan_z), (3.0, Easing::Sine, 0.5, 3.0));
        assert_eq!((k.config.transform.scale_y, k.config.objects[0].rotate_z, k.config.objects.len()), (1.1, 9.0, 2));
        assert_eq!(Project::from_json(&p.to_json()).unwrap(), p);
    }

    #[test]
    fn mistakes_are_all_reported_at_once() {
        let e = cook(r#"{"shape": {"type": "Sphear", "colour": 1}, "objects": [{"parent": 0, "size": "big"}], "moves": [{"camera": {"spin": 2}}], "palette": 5}"#).unwrap_err();
        for part in ["shape.type: there is no \"Sphear\"", "Sphere", "shape.colour", "objects[0].size: needs a number", "moves[0].config.camera_motion.spin", "palette:", "orbit, tilt"] {
            assert!(e.contains(part), "{part} missing from:\n{e}");
        }
        assert!(cook(r#"{"objects": [{"parent": 1}]}"#).unwrap_err().contains("earlier one"));
        let w = cook(r#"{"shape": {"faces": 999999}, "transform": {"warp": 1, "copies": 5}}"#).unwrap().warnings;
        assert_eq!(w.len(), 3, "{w:?}");
    }

    #[test]
    fn scenes_can_be_the_starting_point() {
        let p = cook(r#"{"scene": "DNA", "transform": {"copies": 10}}"#).unwrap().project;
        assert_eq!((p.shape.fold_count, p.transform.iterations, p.transform.add_x), (2, 10.0, 0.72));
        // A tall picture needs the camera further back.
        let at = |size| cook_for(r#"{"shape": "Torus"}"#, Some(size)).unwrap().project.camera.distance;
        assert!(at((1080, 1920)) > at((1920, 1080)) * 1.2);
        // A whole project is also a recipe.
        let whole = crate::presets::starter("Flower Worlds").unwrap();
        assert_eq!(cook(&whole.to_json()).unwrap().project, whole);
    }

    #[test]
    fn words_in_recipes() {
        let c = cook(r#"{"shape": {"text": "2026", "size": 5}, "moves": [{"transform": {"says": "2027"}}, {"transform": {"becomes": "star"}}], "objects": [{"shape": {"type": "gem", "structure": "writing", "text": {"says": "Hi", "align": "left"}}}]}"#).unwrap();
        let p = c.project;
        assert_eq!((p.shape.kind, p.shape.text.says.as_str(), p.camera.azimuth), (ShapeKind::Text, "2026", -72.0));
        let forms: Vec<_> = p.forms_of(0).iter().map(|s| (s.kind, s.says.text())).collect();
        assert_eq!(forms, [(ShapeKind::Text, "2026"), (ShapeKind::Text, "2027"), (ShapeKind::Star, "2027")]);
        let o = &p.objects[0].shape;
        assert_eq!((o.kind, o.structure, o.text.align), (ShapeKind::Gem, StructureKind::Writing, LineUp::Left));
        // Saved and opened again, it says the same.
        let again: Project = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert!(again == p);
        assert!(cook(r#"{"transform": {"says": "x"}}"#).unwrap_err().contains("a move"));
        assert!(cook(r#"{"moves": [{"transform": {"says": "x"}}]}"#).unwrap().warnings.iter().any(|w| w.contains("no text")));
        assert!(cook(r#"{"shape": {"text": {"says": "x", "font": "No Such Font"}}}"#).unwrap().warnings.iter().any(|w| w.contains("No Such Font")));
    }
}
