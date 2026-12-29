//! Recipes: short scene descriptions, easy to write by hand or by an assistant.
//!
//! A recipe is a project file with shortcuts. Every key of the project format
//! works, and a few simpler ones stand for several keys at once. Unlike project
//! files, recipes are checked strictly, so a misspelt key is an error rather
//! than a setting that quietly does nothing.

use crate::presets;
use crate::project::*;
use serde_json::{Map, Value, json};

/// Everything that takes a name, by the key it is used under.
pub fn names() -> Vec<(&'static str, Vec<&'static str>)> {
    macro_rules! labels {
        ($t:ty) => { <$t>::ALL.iter().map(|v| v.label()).collect() };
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
    ]
}

#[derive(Debug)]
pub struct Cooked {
    pub project: Project,
    /// Things that were accepted but probably not meant.
    pub warnings: Vec<String>,
}

#[derive(Default)]
struct Notes {
    errors: Vec<String>,
    warnings: Vec<String>,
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

/// Turn a recipe into a finished project, or list everything wrong with it.
pub fn cook(text: &str) -> Result<Cooked, String> {
    cook_for(text, None)
}

/// The same for a picture of the given size, which the framing then suits.
pub fn cook_for(text: &str, picture: Option<(u32, u32)>) -> Result<Cooked, String> {
    let recipe: Value = serde_json::from_str(text).map_err(|e| format!("not valid JSON: {e}"))?;
    let Value::Object(mut recipe) = recipe else { return Err("a recipe is a JSON object: { ... }".into()) };
    let mut notes = Notes::default();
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
    // The moves in which each object grows in and shrinks away.
    let mut stays: Vec<[Option<Value>; 2]> = vec![];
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
                        stays.push(["arrives", "leaves"].map(|k| o.as_object_mut().and_then(|o| o.remove(k)).filter(|v| !v.is_null())));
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
    let mut patch = Value::Object(patch);
    colors(&mut patch);
    let mut full = serde_json::to_value(&base).expect("project serialises");
    lay_over(&mut notes, "", &mut full, &mut patch);
    if !notes.errors.is_empty() {
        return Err(notes.errors.join("\n"));
    }
    let mut project: Project = serde_json::from_value(full).map_err(|e| e.to_string())?;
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
                notes.error(&format!("objects[{i}].{}", ["arrives", "leaves"][k]), format!("needs the number of a move, 1 to {moves}"));
            }
            n.map(|n| n as usize - 1)
        };
        let (arrives, leaves) = (which(0), which(1));
        if arrives.zip(leaves).is_some_and(|(a, l)| l <= a) {
            notes.error(&format!("objects[{i}].leaves"), "must be a later move than arrives");
        }
        if (arrives.is_some() || leaves.is_some()) && notes.errors.is_empty() {
            project.set_stay(i + 1, arrives, leaves);
        }
    }
    if !notes.errors.is_empty() {
        return Err(notes.errors.join("\n"));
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
    limited(&mut notes, "", &patch, &serde_json::to_value(&project).expect("project serialises"));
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
    Ok(Cooked { project, warnings: notes.warnings })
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

fn shape(mut v: Value) -> Value {
    if v.is_string() {
        v = json!({ "type": v });
    }
    if let Some(o) = v.as_object_mut() {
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
                let Some(slot) = f.get_mut(k) else {
                    let last = at.rsplit('.').next().unwrap_or("");
                    let shortcuts: &[&str] = match last {
                        "" => &["about", "scene", "pattern", "palette", "background", "moves", "loop"],
                        "shape" => &["size"],
                        "transform" => &["copies", "scale", "rotate", "move"],
                        "camera" => &["look_at", "fit"],
                        "camera_motion" => &["orbit", "tilt", "zoom", "travel", "lens"],
                        l if l.starts_with("objects[") => &["pattern", "palette", "stand", "arrives", "leaves"],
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
        // "parent": null stands alone, a number grows on that object.
        (f, p) if at.ends_with(".parent") => {
            if p.is_null() || p.is_u64() { *f = p.clone() } else { notes.error(at, "needs 0 for the main form, 1 for the first object, or null to stand alone") }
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
            for (k, v) in a.iter().filter(|(k, _)| !matches!(k.as_str(), "distance" | "turn")) {
                if let Some(g) = g.get(k) {
                    limited(notes, &if at.is_empty() { k.clone() } else { format!("{at}.{k}") }, v, g);
                }
            }
        }
        (Value::Array(a), Value::Array(g)) => a.iter().zip(g).enumerate().for_each(|(i, (a, g))| limited(notes, &format!("{at}[{i}]"), a, g)),
        (Value::Number(a), Value::Number(g)) => {
            let (a, g) = (a.as_f64().unwrap_or(0.0), g.as_f64().unwrap_or(0.0));
            if (a - g).abs() > 1e-3 * a.abs().max(1.0) {
                notes.warnings.push(format!("{at}: {a} is out of range and became {g}"));
            }
        }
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
    if p.hide_main && p.objects.iter().all(|o| !o.visible) {
        notes.warnings.push("nothing is visible: hide_main is on and there is no visible object".into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn objects_arrive_and_leave_with_moves() {
        let recipe = |stay: &str| format!(r#"{{"objects": [{{"shape": "Cone"{stay}}}], "moves": [{{}}, {{}}, {{}}]}}"#);
        let p = cook(&recipe(r#", "arrives": 2, "leaves": 3"#)).unwrap().project;
        assert_eq!(p.stay_of(1), (Some(1), Some(2)));
        assert_eq!(cook(&recipe("")).unwrap().project.stay_of(1), (None, None));
        assert!(cook(&recipe(r#", "arrives": 4"#)).unwrap_err().contains("objects[0].arrives: needs the number of a move, 1 to 3"));
        assert!(cook(&recipe(r#", "arrives": 2, "leaves": 2"#)).unwrap_err().contains("later move"));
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
}
