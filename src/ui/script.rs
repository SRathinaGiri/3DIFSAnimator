//! Debug builds only: replays input from the file named in `IFS_UI_SCRIPT` and
//! saves window captures, so the interface can be checked automatically.
//!
//! Commands: `click X Y`, `move X Y`, `drag X0 Y0 X1 Y1`, `scroll X Y AMOUNT`,
//! `pinch X Y FACTOR` (a touchpad pinch as Windows sends it),
//! `key NAME`, `text WORDS`, `wait FRAMES`, `shot FILE`,
//! `close` (as the window's own button does), `quit` (without questions).

use eframe::egui::*;
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

enum Step {
    Events(Vec<Event>),
    Shot(String),
    Ctrl(bool),
    Close,
    Crash,
    Lose,
    Hang,
    Quit,
}

#[derive(Default)]
pub struct Script {
    steps: VecDeque<Step>,
    saving: Arc<AtomicBool>,
    active: bool,
    ctrl: bool,
}

impl Script {
    pub fn from_env() -> Self {
        let Some(text) = std::env::var_os("IFS_UI_SCRIPT").and_then(|p| std::fs::read_to_string(p).ok()) else {
            return Self::default();
        };
        let mut steps = VecDeque::new();
        let button = |pos, pressed| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE };
        for line in text.lines() {
            let w: Vec<&str> = line.split_whitespace().collect();
            let n = |i: usize| w.get(i).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
            let mut push = |e: Vec<Event>| steps.push_back(Step::Events(e));
            match w.first().copied() {
                Some("click") => {
                    let p = pos2(n(1), n(2));
                    push(vec![Event::PointerMoved(p)]);
                    push(vec![button(p, true)]);
                    push(vec![button(p, false)]);
                }
                Some("move") => push(vec![Event::PointerMoved(pos2(n(1), n(2)))]),
                Some("drag") => {
                    let (a, b) = (pos2(n(1), n(2)), pos2(n(3), n(4)));
                    push(vec![Event::PointerMoved(a)]);
                    push(vec![button(a, true)]);
                    for i in 1..=12 {
                        push(vec![Event::PointerMoved(a + (b - a) * (i as f32 / 12.0))]);
                    }
                    push(vec![button(b, false)]);
                }
                // A drag through any number of places.
                Some("draw") => {
                    let at: Vec<Pos2> = (1..w.len() - 1).step_by(2).map(|i| pos2(n(i), n(i + 1))).collect();
                    push(vec![Event::PointerMoved(at[0])]);
                    push(vec![button(at[0], true)]);
                    at.iter().for_each(|p| push(vec![Event::PointerMoved(*p)]));
                    push(vec![button(at[at.len() - 1], false)]);
                }
                Some("scroll") => {
                    push(vec![Event::PointerMoved(pos2(n(1), n(2)))]);
                    push(vec![Event::MouseWheel { unit: MouseWheelUnit::Point, delta: vec2(0.0, n(3)), phase: TouchPhase::Move, source: MouseWheelSource::Wheel, modifiers: Modifiers::NONE }]);
                }
                Some("pinch") => {
                    push(vec![Event::PointerMoved(pos2(n(1), n(2)))]);
                    // Ten small Ctrl+wheel steps; egui turns 200 points into a factor of e.
                    for _ in 0..10 {
                        push(vec![Event::MouseWheel { unit: MouseWheelUnit::Point, delta: vec2(0.0, n(3).ln() * 20.0), phase: TouchPhase::Move, source: MouseWheelSource::Wheel, modifiers: Modifiers::CTRL | Modifiers::COMMAND }]);
                    }
                }
                Some("key") => {
                    let mut modifiers = Modifiers::NONE;
                    let name = w[1].strip_prefix("Ctrl+").inspect(|_| modifiers = Modifiers::COMMAND | Modifiers::CTRL).unwrap_or(w[1]);
                    if let Some(key) = Key::from_name(name) {
                        for pressed in [true, false] {
                            push(vec![Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }]);
                        }
                    }
                }
                Some("text") => push(vec![Event::Text(w[1..].join(" "))]),
                Some("wait") => (0..n(1) as u32).for_each(|_| push(vec![])),
                Some("shot") => steps.push_back(Step::Shot(w[1..].join(" "))),
                // Held down until `ctrl up`.
                Some("ctrl") => steps.push_back(Step::Ctrl(w.get(1) != Some(&"up"))),
                Some("close") => steps.push_back(Step::Close),
                Some("quit") => steps.push_back(Step::Quit),
                // As if the graphics card were reset, or the program hung.
                Some("lose") => steps.push_back(Step::Lose),
                Some("hang") => steps.push_back(Step::Hang),
                // Like a graphics driver does.
                Some("crash") => steps.push_back(Step::Crash),
                _ => {}
            }
        }
        Self { steps, saving: Arc::default(), active: true, ctrl: false }
    }

    pub fn feed(&mut self, input: &mut RawInput) {
        if !self.active {
            return;
        }
        // The real mouse must not disturb a scripted run.
        input.events.clear();
        input.focused = true;
        if !self.saving.load(SeqCst)
            && let Some(Step::Events(_)) = self.steps.front()
            && let Some(Step::Events(e)) = self.steps.pop_front()
        {
            let modifiers = e.iter().find_map(|e| if let Event::Key { modifiers, .. } | Event::MouseWheel { modifiers, .. } = e { Some(*modifiers) } else { None });
            input.events.push(Event::ModifiersChanged(modifiers.unwrap_or(if self.ctrl { Modifiers::CTRL | Modifiers::COMMAND } else { Modifiers::NONE })));
            input.events.extend(e);
        }
    }

    /// True when the script asks to quit.
    pub fn after_frame(&mut self, ctx: &Context, device: &eframe::wgpu::Device) -> bool {
        if !self.active {
            return false;
        }
        ctx.request_repaint();
        if self.saving.load(SeqCst) {
            return false;
        }
        match self.steps.front() {
            Some(Step::Shot(name)) => {
                let (name, saving) = (name.clone(), self.saving.clone());
                saving.store(true, SeqCst);
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(ScreenshotCallback::new(move |image| {
                    let rgba = image.pixels().iter().flat_map(|c| c.to_array()).collect();
                    let picture = crate::render::Image { width: image.resolution()[0] as u32, height: image.resolution()[1] as u32, rgba };
                    if let Err(e) = crate::export::write_png(std::path::Path::new(&name), &picture) {
                        eprintln!("{e}");
                    }
                    saving.store(false, SeqCst);
                })));
                self.steps.pop_front();
            }
            Some(Step::Ctrl(down)) => {
                self.ctrl = *down;
                self.steps.pop_front();
            }
            Some(Step::Close) => {
                ctx.send_viewport_cmd(ViewportCommand::Close);
                self.steps.pop_front();
            }
            Some(Step::Crash) => crate::graphics::crash(),
            Some(Step::Lose) => {
                crate::graphics::lose(device);
                self.steps.pop_front();
            }
            Some(Step::Hang) => std::thread::sleep(std::time::Duration::from_secs(600)),
            Some(Step::Quit) => {
                self.steps.pop_front();
                return true;
            }
            _ => {}
        }
        false
    }
}
