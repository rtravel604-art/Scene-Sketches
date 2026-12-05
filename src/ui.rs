//! A small immediate-mode interface toolkit: input, theme, text, widgets and icons.

use crate::platform::PenSample;
use macroquad::prelude::*;
use std::collections::HashMap;
use std::path::PathBuf;

// ---------------------------------------------------------------- theme
pub const C_WINDOW: Color = Color::new(0.255, 0.255, 0.255, 1.0);
pub const C_PANEL: Color = Color::new(0.278, 0.278, 0.278, 1.0);
pub const C_BAR: Color = Color::new(0.235, 0.235, 0.235, 1.0);
pub const C_HEADER: Color = Color::new(0.215, 0.215, 0.215, 1.0);
pub const C_BORDER: Color = Color::new(0.14, 0.14, 0.14, 1.0);
pub const C_FIELD: Color = Color::new(0.17, 0.17, 0.17, 1.0);
pub const C_TEXTAREA: Color = Color::new(0.10, 0.10, 0.10, 1.0);
pub const C_TEXT: Color = Color::new(0.86, 0.86, 0.86, 1.0);
pub const C_DIM: Color = Color::new(0.60, 0.60, 0.60, 1.0);
pub const C_HOVER: Color = Color::new(0.36, 0.36, 0.36, 1.0);
pub const C_ACCENT: Color = Color::new(0.20, 0.55, 0.62, 1.0);
pub const C_ACCENT_HI: Color = Color::new(0.30, 0.68, 0.76, 1.0);
pub const C_BLUE: Color = Color::new(0.27, 0.58, 0.93, 1.0);
pub const C_RED: Color = Color::new(0.80, 0.20, 0.17, 1.0);
pub const C_STAGE: Color = Color::new(0.93, 0.93, 0.93, 1.0);
pub const C_YELLOW: Color = Color::new(0.98, 0.82, 0.25, 1.0);
/// Icons of buttons that can't be used right now (colourful icons get a dark veil too).
pub const C_DISABLED: Color = Color::new(0.45, 0.45, 0.45, 1.0);

pub fn hid(s: &str) -> u64 {
    let mut h: u64 = 1469598103934665603;
    for b in s.bytes() {
        h = (h ^ b as u64).wrapping_mul(1099511628211);
    }
    h | 1
}

// ---------------------------------------------------------------- input
#[derive(Default, Clone)]
pub struct Input {
    pub mouse: Vec2,
    pub down: [bool; 3],
    pub pressed: [bool; 3],
    pub released: [bool; 3],
    pub double: bool,
    pub wheel: Vec2,
    pub keys: Vec<KeyCode>,
    pub held: Vec<KeyCode>,
    pub chars: Vec<char>,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub samples: Vec<PenSample>,
    pub pressure: f32,
    pub pen: bool,
    pub time: f64,
    pub dt: f32,
    pub files: Vec<PathBuf>,
}

impl Input {
    pub fn key(&self, k: KeyCode) -> bool {
        self.keys.contains(&k)
    }
    pub fn holding(&self, k: KeyCode) -> bool {
        self.held.contains(&k)
    }
}

pub struct InputGather {
    last_click: (f64, Vec2),
    repeat: HashMap<KeyCode, f64>,
}

impl InputGather {
    pub fn new() -> Self {
        InputGather { last_click: (-10.0, Vec2::ZERO), repeat: HashMap::new() }
    }
    pub fn gather(&mut self) -> Input {
        let (mx, my) = mouse_position();
        let t = get_time();
        let mut i = Input { mouse: vec2(mx, my), time: t, dt: get_frame_time(), pressure: 1.0, ..Default::default() };
        for (k, b) in [MouseButton::Left, MouseButton::Right, MouseButton::Middle].iter().enumerate() {
            i.down[k] = is_mouse_button_down(*b);
            i.pressed[k] = is_mouse_button_pressed(*b);
            i.released[k] = is_mouse_button_released(*b);
        }
        if i.pressed[0] {
            if t - self.last_click.0 < 0.35 && self.last_click.1.distance(i.mouse) < 5.0 {
                i.double = true;
                self.last_click.0 = -10.0;
            } else {
                self.last_click = (t, i.mouse);
            }
        }
        let (wx, wy) = mouse_wheel();
        let norm = |v: f32| if v.abs() > 10.0 { v / 120.0 } else { v };
        i.wheel = vec2(norm(wx), norm(wy));
        let pressed = get_keys_pressed();
        i.keys = pressed.iter().copied().collect();
        i.held = get_keys_down().iter().copied().collect();
        // key repeat for editing keys
        for k in [KeyCode::Backspace, KeyCode::Delete, KeyCode::Left, KeyCode::Right, KeyCode::Up, KeyCode::Down, KeyCode::Comma, KeyCode::Period] {
            if is_key_pressed(k) {
                self.repeat.insert(k, t + 0.42);
            } else if is_key_down(k) {
                if let Some(next) = self.repeat.get_mut(&k) {
                    if t >= *next {
                        i.keys.push(k);
                        *next = t + 0.035;
                    }
                }
            } else {
                self.repeat.remove(&k);
            }
        }
        while let Some(c) = get_char_pressed() {
            if !c.is_control() {
                i.chars.push(c);
            }
        }
        i.ctrl = is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl);
        i.shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
        i.alt = is_key_down(KeyCode::LeftAlt) || is_key_down(KeyCode::RightAlt);
        if i.ctrl || i.alt {
            i.chars.clear();
        }
        i.samples = crate::platform::take_samples(screen_width(), screen_height());
        i.pressure = crate::platform::current_pressure();
        i.pen = crate::platform::pen_active();
        i.files = get_dropped_files().into_iter().filter_map(|f| f.path).collect();
        i
    }
}

// ---------------------------------------------------------------- ui state
pub struct Ui {
    pub inp: Input,
    pub font: Option<Font>,
    pub bold: Option<Font>,
    pub active: u64,
    pub focus: u64,
    pub cursor: usize,
    pub overlay_prev: Vec<Rect>,
    pub overlay: Vec<Rect>,
    pub in_overlay: bool,
    pub tooltip: Option<(String, Vec2)>,
    hover_id: u64,
    hover_since: f64,
    pub hover_this: u64,
    pub scroll: HashMap<u64, f32>,
    pub rects: HashMap<String, Rect>,
    pub drawn: std::collections::HashSet<&'static str>,
    pub focus_started: bool,
    pub focus_lost: bool,
    pub drag_origin: Vec2,
    pub drag_value: f32,
    char_w: HashMap<(char, u16), f32>,
    pub want_cursor: miniquad::CursorIcon,
    pub edit_buf: String,
    /// tooltips on/off (Preferences > Interface)
    pub tooltips: bool,
}

impl Ui {
    pub fn new() -> Ui {
        let load = |paths: &[&str]| -> Option<Font> {
            for p in paths {
                if let Ok(b) = std::fs::read(p) {
                    if let Ok(f) = load_ttf_font_from_bytes(&b) {
                        return Some(f);
                    }
                }
            }
            None
        };
        let font = load(&["C:/Windows/Fonts/segoeui.ttf", "/System/Library/Fonts/SFNS.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"]);
        let bold = load(&["C:/Windows/Fonts/segoeuib.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"]).or_else(|| font.clone());
        Ui {
            inp: Input::default(),
            font,
            bold,
            active: 0,
            focus: 0,
            cursor: 0,
            overlay_prev: vec![],
            overlay: vec![],
            in_overlay: false,
            tooltip: None,
            hover_id: 0,
            hover_since: 0.0,
            hover_this: 0,
            scroll: HashMap::new(),
            rects: HashMap::new(),
            drawn: Default::default(),
            focus_started: false,
            focus_lost: false,
            drag_origin: Vec2::ZERO,
            drag_value: 0.0,
            char_w: HashMap::new(),
            want_cursor: miniquad::CursorIcon::Default,
            edit_buf: String::new(),
            tooltips: true,
        }
    }

    pub fn begin(&mut self, inp: Input) {
        self.inp = inp;
        self.overlay_prev = std::mem::take(&mut self.overlay);
        self.tooltip = None;
        self.hover_this = 0;
        self.drawn.clear();
        self.focus_started = false;
        self.focus_lost = false;
        self.want_cursor = miniquad::CursorIcon::Default;
        if !self.inp.down[0] && !self.inp.released[0] {
            self.active = 0;
        }
    }

    pub fn end(&mut self) {
        if self.hover_this != self.hover_id {
            self.hover_id = self.hover_this;
            self.hover_since = self.inp.time;
        }
        if self.inp.released[0] {
            self.active = 0;
        }
        miniquad::window::set_mouse_cursor(self.want_cursor);
    }

    /// Is the mouse over `r` and not covered by a menu or dialog?
    pub fn over(&self, r: Rect) -> bool {
        if !r.contains(self.inp.mouse) {
            return false;
        }
        if !self.in_overlay && self.overlay_prev.iter().any(|o| o.contains(self.inp.mouse)) {
            return false;
        }
        true
    }
    pub fn free(&self) -> bool {
        self.active == 0
    }
    pub fn hover(&mut self, id: u64, r: Rect) -> bool {
        let h = self.over(r) && (self.active == 0 || self.active == id);
        if h {
            self.hover_this = id;
        }
        h
    }
    pub fn clicked(&mut self, id: u64, r: Rect) -> bool {
        if self.hover(id, r) && self.inp.pressed[0] {
            self.active = id;
            self.inp.pressed[0] = false;
            return true;
        }
        false
    }
    pub fn tip(&mut self, id: u64, text: &str) {
        if !self.tooltips {
            return;
        }
        if self.hover_id == id && self.hover_this == id && self.inp.time - self.hover_since > 0.55 && self.active == 0 {
            self.tooltip = Some((text.to_string(), self.inp.mouse + vec2(12.0, 18.0)));
        }
    }

    // ------------------------------------------------------------ text
    pub fn text(&self, s: &str, x: f32, baseline: f32, size: f32, color: Color) {
        draw_text_ex(s, x.round(), baseline.round(), TextParams { font: self.font.as_ref(), font_size: size as u16, color, ..Default::default() });
    }
    pub fn text_bold(&self, s: &str, x: f32, baseline: f32, size: f32, color: Color) {
        draw_text_ex(s, x.round(), baseline.round(), TextParams { font: self.bold.as_ref(), font_size: size as u16, color, ..Default::default() });
    }
    /// Vertical text reading top-to-bottom (rotated 90° clockwise).
    pub fn text_vertical(&self, s: &str, x: f32, y: f32, size: f32, color: Color) {
        draw_text_ex(s, x.round(), y.round(), TextParams { font: self.font.as_ref(), font_size: size as u16, rotation: std::f32::consts::FRAC_PI_2, color, ..Default::default() });
    }
    pub fn measure(&mut self, s: &str, size: f32) -> f32 {
        let mut w = 0.0;
        for c in s.chars() {
            w += self.cw(c, size);
        }
        w
    }
    pub fn cw(&mut self, c: char, size: f32) -> f32 {
        let key = (c, size as u16);
        if let Some(w) = self.char_w.get(&key) {
            return *w;
        }
        let w = measure_text(&c.to_string(), self.font.as_ref(), size as u16, 1.0).width;
        let w = if c == ' ' { w.max(size * 0.28) } else { w };
        self.char_w.insert(key, w);
        w
    }
    pub fn fit(&mut self, s: &str, size: f32, max_w: f32) -> String {
        if self.measure(s, size) <= max_w {
            return s.to_string();
        }
        let mut out = String::new();
        let mut w = self.cw('…', size);
        for c in s.chars() {
            let cw = self.cw(c, size);
            if w + cw > max_w {
                break;
            }
            w += cw;
            out.push(c);
        }
        out.push('…');
        out
    }
    pub fn label(&mut self, s: &str, r: Rect, size: f32, color: Color) {
        let t = self.fit(s, size, r.w);
        self.text(&t, r.x, r.y + r.h / 2.0 + size * 0.36, size, color);
    }
    pub fn label_center(&mut self, s: &str, r: Rect, size: f32, color: Color) {
        let t = self.fit(s, size, r.w);
        let w = self.measure(&t, size);
        self.text(&t, r.x + (r.w - w) / 2.0, r.y + r.h / 2.0 + size * 0.36, size, color);
    }

    pub fn clip(&self, r: Option<Rect>) {
        let gl = unsafe { get_internal_gl() };
        gl.quad_gl.scissor(r.map(|r| (r.x.floor() as i32, r.y.floor() as i32, r.w.ceil().max(0.0) as i32, r.h.ceil().max(0.0) as i32)));
    }

    // ------------------------------------------------------------ widgets
    pub fn button(&mut self, key: &str, r: Rect, label: &str, on: bool) -> bool {
        let id = hid(key);
        let hov = self.hover(id, r);
        let bg = if on { C_ACCENT } else if hov { C_HOVER } else { Color::new(0.33, 0.33, 0.33, 1.0) };
        draw_rectangle(r.x, r.y, r.w, r.h, bg);
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, C_BORDER);
        self.label_center(label, r, 13.0, C_TEXT);
        self.rects.insert(key.to_string(), r);
        self.clicked(id, r)
    }

    pub fn icon_button(&mut self, key: &str, r: Rect, icon: Icon, tip: &str, on: bool) -> bool {
        self.icon_button_col(key, r, icon, tip, on, C_TEXT)
    }

    pub fn icon_button_col(&mut self, key: &str, r: Rect, icon: Icon, tip: &str, on: bool, col: Color) -> bool {
        let id = hid(key);
        let hov = self.hover(id, r);
        if on {
            draw_rectangle(r.x, r.y, r.w, r.h, C_ACCENT);
        } else if hov {
            draw_rectangle(r.x, r.y, r.w, r.h, C_HOVER);
        }
        draw_icon(icon, r, if on { WHITE } else { col });
        if !on && col == C_DISABLED {
            // icons drawn in their own colours (gradient, colour pot...) dim too
            draw_rectangle(r.x, r.y, r.w, r.h, Color::new(0.16, 0.16, 0.16, 0.6));
        }
        self.rects.insert(key.to_string(), r);
        self.tip(id, tip);
        self.clicked(id, r)
    }

    pub fn checkbox(&mut self, key: &str, r: Rect, label: &str, v: &mut bool) -> bool {
        let id = hid(key);
        let hov = self.hover(id, r);
        let b = Rect::new(r.x, r.y + (r.h - 13.0) / 2.0, 13.0, 13.0);
        draw_rectangle(b.x, b.y, b.w, b.h, if hov { C_HOVER } else { C_FIELD });
        draw_rectangle_lines(b.x, b.y, b.w, b.h, 1.0, C_BORDER);
        if *v {
            draw_line(b.x + 3.0, b.y + 7.0, b.x + 5.5, b.y + 10.0, 2.0, C_ACCENT_HI);
            draw_line(b.x + 5.5, b.y + 10.0, b.x + 10.5, b.y + 3.0, 2.0, C_ACCENT_HI);
        }
        self.label(label, Rect::new(r.x + 18.0, r.y, r.w - 18.0, r.h), 13.0, C_TEXT);
        self.rects.insert(key.to_string(), r);
        if self.clicked(id, r) {
            *v = !*v;
            return true;
        }
        false
    }

    /// Horizontal slider; returns true while changing.
    pub fn slider(&mut self, key: &str, r: Rect, v: &mut f32, min: f32, max: f32) -> bool {
        let id = hid(key);
        let hov = self.hover(id, r);
        draw_rectangle(r.x, r.y + r.h / 2.0 - 2.0, r.w, 4.0, C_FIELD);
        let t = ((*v - min) / (max - min)).clamp(0.0, 1.0);
        draw_rectangle(r.x, r.y + r.h / 2.0 - 2.0, r.w * t, 4.0, C_ACCENT);
        let kx = r.x + r.w * t;
        draw_circle(kx, r.y + r.h / 2.0, 6.0, if hov || self.active == id { WHITE } else { C_TEXT });
        self.rects.insert(key.to_string(), r);
        if self.clicked(id, r) {}
        if self.active == id && self.inp.down[0] {
            let nt = ((self.inp.mouse.x - r.x) / r.w).clamp(0.0, 1.0);
            let nv = min + nt * (max - min);
            if (nv - *v).abs() > f32::EPSILON {
                *v = nv;
                return true;
            }
        }
        if hov && self.inp.wheel.y != 0.0 && self.active == 0 {
            *v = (*v + self.inp.wheel.y.signum() * (max - min) / 50.0).clamp(min, max);
            return true;
        }
        false
    }

    /// Numeric field like a spin box: drag sideways, scroll, or click to type.
    #[allow(clippy::too_many_arguments)]
    pub fn number(&mut self, key: &str, r: Rect, v: &mut f32, min: f32, max: f32, step: f32, decimals: usize) -> bool {
        let id = hid(key);
        let hov = self.hover(id, r);
        self.rects.insert(key.to_string(), r);
        if self.focus == id {
            let mut s = std::mem::take(&mut self.edit_buf);
            let (_, done) = self.edit_line(id, r, &mut s);
            self.edit_buf = s;
            if done {
                if let Ok(n) = self.edit_buf.trim().trim_end_matches('%').parse::<f32>() {
                    *v = n.clamp(min, max);
                    return true;
                }
            }
            return false;
        }
        draw_rectangle(r.x, r.y, r.w, r.h, if hov { Color::new(0.21, 0.21, 0.21, 1.0) } else { C_FIELD });
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, C_BORDER);
        let txt = format!("{:.*}", decimals, v);
        self.label(&txt, Rect::new(r.x + 5.0, r.y, r.w - 16.0, r.h), 13.0, C_TEXT);
        // tiny up/down arrows
        let ax = r.x + r.w - 9.0;
        let cy = r.y + r.h / 2.0;
        draw_triangle(vec2(ax - 3.0, cy - 2.0), vec2(ax + 3.0, cy - 2.0), vec2(ax, cy - 6.0), C_DIM);
        draw_triangle(vec2(ax - 3.0, cy + 2.0), vec2(ax + 3.0, cy + 2.0), vec2(ax, cy + 6.0), C_DIM);
        if hov {
            self.want_cursor = miniquad::CursorIcon::EWResize;
        }
        let mut changed = false;
        if self.clicked(id, r) {
            self.drag_origin = self.inp.mouse;
            self.drag_value = *v;
        }
        if self.active == id {
            if self.inp.down[0] {
                let dx = self.inp.mouse.x - self.drag_origin.x;
                if dx.abs() > 3.0 {
                    let nv = (self.drag_value + (dx / 4.0).round() * step).clamp(min, max);
                    if nv != *v {
                        *v = nv;
                        changed = true;
                    }
                }
            }
            if self.inp.released[0] && (self.inp.mouse - self.drag_origin).length() <= 3.0 {
                // plain click: arrows step, body edits
                if self.inp.mouse.x > r.x + r.w - 16.0 {
                    let d = if self.inp.mouse.y < cy { step } else { -step };
                    *v = (*v + d).clamp(min, max);
                    changed = true;
                } else {
                    self.focus = id;
                    self.focus_started = true;
                    self.edit_buf = txt;
                    self.cursor = self.edit_buf.len();
                }
            }
        }
        if hov && self.inp.wheel.y != 0.0 && self.active == 0 {
            *v = (*v + self.inp.wheel.y.signum() * step).clamp(min, max);
            changed = true;
        }
        changed
    }

    /// One-line text field. Returns (changed, committed).
    pub fn edit_line(&mut self, id: u64, r: Rect, s: &mut String) -> (bool, bool) {
        let hov = self.hover(id, r);
        let focused = self.focus == id;
        draw_rectangle(r.x, r.y, r.w, r.h, C_FIELD);
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, if focused { C_ACCENT_HI } else { C_BORDER });
        if hov {
            self.want_cursor = miniquad::CursorIcon::Text;
        }
        if !focused {
            if self.clicked(id, r) {
                self.focus = id;
                self.focus_started = true;
                self.cursor = s.len();
            }
            let t = self.fit(s, 13.0, r.w - 8.0);
            self.text(&t, r.x + 4.0, r.y + r.h / 2.0 + 4.7, 13.0, C_TEXT);
            return (false, false);
        }
        let (changed, mut done) = self.handle_typing(s, false);
        if self.inp.pressed[0] && !r.contains(self.inp.mouse) {
            done = true;
        }
        if self.clicked(id, r) {
            self.cursor = self.cursor_from_x(s, self.inp.mouse.x - r.x - 4.0, 13.0);
        }
        // draw with scroll so the cursor stays visible
        let before = s[..self.cursor.min(s.len())].to_string();
        let cx = self.measure(&before, 13.0);
        let off = (cx - (r.w - 10.0)).max(0.0);
        self.clip(Some(r));
        self.text(s, r.x + 4.0 - off, r.y + r.h / 2.0 + 4.7, 13.0, C_TEXT);
        if (self.inp.time * 2.0) as i64 % 2 == 0 {
            draw_line(r.x + 4.0 + cx - off, r.y + 3.0, r.x + 4.0 + cx - off, r.y + r.h - 3.0, 1.0, WHITE);
        }
        self.clip(None);
        if done {
            self.focus = 0;
            self.focus_lost = true;
        }
        (changed, done)
    }

    pub fn text_line(&mut self, key: &str, r: Rect, s: &mut String) -> (bool, bool) {
        self.rects.insert(key.to_string(), r);
        self.edit_line(hid(key), r, s)
    }

    fn cursor_from_x(&mut self, s: &str, x: f32, size: f32) -> usize {
        let mut w = 0.0;
        for (i, c) in s.char_indices() {
            let cw = self.cw(c, size);
            if w + cw / 2.0 >= x {
                return i;
            }
            w += cw;
        }
        s.len()
    }

    fn prev_char(s: &str, i: usize) -> usize {
        s[..i].char_indices().last().map(|(j, _)| j).unwrap_or(0)
    }
    fn next_char(s: &str, i: usize) -> usize {
        s[i..].chars().next().map(|c| i + c.len_utf8()).unwrap_or(s.len())
    }

    /// Shared typing logic. Returns (changed, finished).
    fn handle_typing(&mut self, s: &mut String, multiline: bool) -> (bool, bool) {
        let mut changed = false;
        let mut done = false;
        self.cursor = self.cursor.min(s.len());
        while !s.is_char_boundary(self.cursor) {
            self.cursor -= 1;
        }
        for c in self.inp.chars.clone() {
            s.insert(self.cursor, c);
            self.cursor += c.len_utf8();
            changed = true;
        }
        let keys = self.inp.keys.clone();
        for k in keys {
            match k {
                KeyCode::Backspace if self.cursor > 0 => {
                    let p = Self::prev_char(s, self.cursor);
                    s.replace_range(p..self.cursor, "");
                    self.cursor = p;
                    changed = true;
                }
                KeyCode::Delete if self.cursor < s.len() => {
                    let n = Self::next_char(s, self.cursor);
                    s.replace_range(self.cursor..n, "");
                    changed = true;
                }
                KeyCode::Left => self.cursor = Self::prev_char(s, self.cursor),
                KeyCode::Right => self.cursor = Self::next_char(s, self.cursor),
                KeyCode::Home => {
                    self.cursor = if multiline { s[..self.cursor].rfind('\n').map(|i| i + 1).unwrap_or(0) } else { 0 }
                }
                KeyCode::End => {
                    self.cursor = if multiline { s[self.cursor..].find('\n').map(|i| i + self.cursor).unwrap_or(s.len()) } else { s.len() }
                }
                KeyCode::Enter | KeyCode::KpEnter => {
                    if multiline && !self.inp.ctrl {
                        s.insert(self.cursor, '\n');
                        self.cursor += 1;
                        changed = true;
                    } else {
                        done = true;
                    }
                }
                KeyCode::Escape | KeyCode::Tab => done = true,
                KeyCode::V if self.inp.ctrl => {
                    if let Some(t) = miniquad::window::clipboard_get() {
                        let t: String = t.chars().filter(|c| multiline || *c != '\n').filter(|c| *c != '\r').collect();
                        s.insert_str(self.cursor, &t);
                        self.cursor += t.len();
                        changed = true;
                    }
                }
                KeyCode::C if self.inp.ctrl => miniquad::window::clipboard_set(s),
                _ => {}
            }
        }
        (changed, done)
    }

    /// Wrap text to a width: list of (start, end) byte ranges.
    pub fn wrap_lines(&mut self, s: &str, width: f32, size: f32) -> Vec<(usize, usize)> {
        let mut lines = vec![];
        let mut start = 0;
        let mut w = 0.0;
        let mut last_space: Option<usize> = None;
        let mut i = 0;
        let chars: Vec<(usize, char)> = s.char_indices().collect();
        while i < chars.len() {
            let (bi, c) = chars[i];
            if c == '\n' {
                lines.push((start, bi));
                start = bi + 1;
                w = 0.0;
                last_space = None;
                i += 1;
                continue;
            }
            let cw = self.cw(c, size);
            if w + cw > width && bi > start {
                if let Some(sp) = last_space {
                    lines.push((start, sp));
                    start = sp + 1;
                    // restart measuring from start
                    w = 0.0;
                    last_space = None;
                    i = chars.iter().position(|(b, _)| *b == start).unwrap_or(chars.len());
                    continue;
                } else {
                    lines.push((start, bi));
                    start = bi;
                    w = 0.0;
                }
            }
            if c == ' ' {
                last_space = Some(bi);
            }
            w += cw;
            i += 1;
        }
        lines.push((start, s.len()));
        lines
    }

    /// Multi-line text area with wrapping and scrolling. Returns true when changed.
    pub fn text_area(&mut self, key: &str, r: Rect, s: &mut String, placeholder: &str, highlight: &str) -> bool {
        let id = hid(key);
        self.rects.insert(key.to_string(), r);
        let hov = self.hover(id, r);
        let focused = self.focus == id;
        draw_rectangle(r.x, r.y, r.w, r.h, C_TEXTAREA);
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 1.0, if focused { C_ACCENT_HI } else { C_BORDER });
        if hov {
            self.want_cursor = miniquad::CursorIcon::Text;
        }
        let size = 13.0;
        let lh = 17.0;
        let inner_w = r.w - 12.0;
        let mut changed = false;
        if focused {
            let (c, done) = self.handle_typing(s, true);
            changed = c;
            let lines = self.wrap_lines(s, inner_w, size);
            // up/down
            for k in self.inp.keys.clone() {
                if k == KeyCode::Up || k == KeyCode::Down {
                    let (li, col_x) = self.cursor_line(s, &lines, size);
                    let nl = if k == KeyCode::Up { li.saturating_sub(1) } else { (li + 1).min(lines.len() - 1) };
                    let (a, b) = lines[nl];
                    let cur = self.cursor_from_x(&s[a..b], col_x, size);
                    self.cursor = a + cur;
                }
            }
            if done || (self.inp.pressed[0] && !r.contains(self.inp.mouse)) {
                self.focus = 0;
                self.focus_lost = true;
            }
        } else if self.clicked(id, r) {
            self.focus = id;
            self.focus_started = true;
            self.cursor = s.len();
        }
        let lines = self.wrap_lines(s, inner_w, size);
        let content_h = lines.len() as f32 * lh + 8.0;
        let mut scroll = *self.scroll.get(&id).unwrap_or(&0.0);
        if hov && self.inp.wheel.y != 0.0 {
            scroll -= self.inp.wheel.y * lh * 2.0;
        }
        if self.focus == id {
            if self.inp.pressed[0] && r.contains(self.inp.mouse) && focused {
                // place cursor at click
                let ly = ((self.inp.mouse.y - r.y - 4.0 + scroll) / lh).floor().max(0.0) as usize;
                let li = ly.min(lines.len() - 1);
                let (a, b) = lines[li];
                self.cursor = a + self.cursor_from_x(&s[a..b], self.inp.mouse.x - r.x - 6.0, size);
            }
            let (li, _) = self.cursor_line(s, &lines, size);
            let cy = li as f32 * lh;
            if cy - scroll < 0.0 {
                scroll = cy;
            }
            if cy + lh - scroll > r.h - 8.0 {
                scroll = cy + lh - (r.h - 8.0);
            }
        }
        scroll = scroll.clamp(0.0, (content_h - r.h).max(0.0));
        self.scroll.insert(id, scroll);
        self.clip(Some(Rect::new(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0)));
        if s.is_empty() && self.focus != id {
            self.text(placeholder, r.x + 6.0, r.y + 4.0 + size, size, Color::new(0.4, 0.4, 0.4, 1.0));
        }
        let hl = highlight.to_lowercase();
        for (i, (a, b)) in lines.iter().enumerate() {
            let y = r.y + 4.0 + i as f32 * lh - scroll;
            if y + lh < r.y || y > r.y + r.h {
                continue;
            }
            let line = &s[*a..*b];
            if !hl.is_empty() {
                let low = line.to_lowercase();
                if low.len() == line.len() {
                    let mut from = 0;
                    while let Some(pos) = low[from..].find(&hl) {
                        let st = from + pos;
                        let x0 = self.measure(&line[..st], size);
                        let x1 = self.measure(&line[..st + hl.len()], size);
                        draw_rectangle(r.x + 6.0 + x0, y, x1 - x0, lh - 1.0, Color::new(0.75, 0.6, 0.1, 0.7));
                        from = st + hl.len().max(1);
                    }
                }
            }
            self.text(line, r.x + 6.0, y + size, size, C_TEXT);
        }
        if self.focus == id && (self.inp.time * 2.0) as i64 % 2 == 0 {
            let (li, cx) = self.cursor_line(s, &lines, size);
            let y = r.y + 4.0 + li as f32 * lh - scroll;
            draw_line(r.x + 6.0 + cx, y + 1.0, r.x + 6.0 + cx, y + lh - 1.0, 1.0, WHITE);
        }
        self.clip(None);
        if content_h > r.h {
            let th = (r.h / content_h * r.h).max(16.0);
            let ty = r.y + scroll / (content_h - r.h) * (r.h - th);
            draw_rectangle(r.x + r.w - 4.0, ty, 3.0, th, C_HOVER);
        }
        changed
    }

    fn cursor_line(&mut self, s: &str, lines: &[(usize, usize)], size: f32) -> (usize, f32) {
        let mut li = lines.len() - 1;
        for (i, (a, b)) in lines.iter().enumerate() {
            if self.cursor >= *a && self.cursor <= *b {
                li = i;
                // prefer the next line when the cursor sits right after a wrap
                if self.cursor == *b && i + 1 < lines.len() && lines[i + 1].0 == *b {
                    continue;
                }
                break;
            }
        }
        let (a, _) = lines[li];
        let x = self.measure(&s[a..self.cursor.max(a)], size);
        (li, x)
    }

    pub fn draw_tooltip(&mut self) {
        if let Some((t, p)) = self.tooltip.clone() {
            let w = self.measure(&t, 12.0) + 12.0;
            let x = p.x.min(screen_width() - w - 4.0);
            let y = p.y.min(screen_height() - 26.0);
            draw_rectangle(x, y, w, 20.0, Color::new(0.1, 0.1, 0.1, 0.95));
            draw_rectangle_lines(x, y, w, 20.0, 1.0, C_HOVER);
            self.text(&t, x + 6.0, y + 14.0, 12.0, C_TEXT);
        }
    }
}

// ---------------------------------------------------------------- icons
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    WsTimeline,
    WsHorizontal,
    WsVertical,
    WsPitch,
    Cube,
    Camera,
    CamBegin,
    CamCurrent,
    CamEnd,
    CamCopy,
    CamPaste,
    Gradient,
    PaintUnpainted,
    Unpaint,
    CloseGap,
    Colour,
    Select,
    Contour,
    Cutter,
    SelectColour,
    LayerTransform,
    Brush,
    Stencil,
    Stamp,
    Pencil,
    Text,
    Eraser,
    Paint,
    Line,
    Rect,
    Ellipse,
    Polyline,
    Dropper,
    Hand,
    Zoom,
    RotateView,
    New,
    Open,
    Save,
    SaveAs,
    Cut,
    Copy,
    Paste,
    Delete,
    Undo,
    Redo,
    NewPanel,
    DupPanel,
    DelPanel,
    NewScene,
    SplitScene,
    Onion,
    LightTable,
    // Stage view bar
    ThumbMode,
    FieldGrid,
    ActionSafe,
    TitleSafe,
    Safe43,
    Area43,
    CamMask,
    PropGrid,
    Guides,
    Overlays,
    CamLabel,
    CamPath,
    ResetView,
    ResetRot,
    LookAt,
    Pov,
    // Layers panel
    LayersFold,
    Lock,
    Unlock,
    LayerLock(bool),
    Animate,
    VectorLayerAdd,
    BitmapAdd,
    /// Spread Layer Motion: one layer carried across a row of panels
    SpreadMotion,
    /// a bin (Delete Layers)
    Trash,
    // Timeline bar
    Snap,
    Overwrite,
    AnimaticMode,
    TimelineMenu,
    OnionPrev,
    OnionNext,
    OnionLayer,
    FlipForward,
    OnionExpand,
    BgLayer,
    ZoomIn,
    ZoomOut,
    Fit,
    First,
    Prev,
    Play,
    Pause,
    Stop,
    Next,
    Last,
    Loop,
    Sound,
    Pdf,
    Movie,
    LayerAdd,
    GroupAdd,
    LayerDel,
    Up,
    Down,
    Eye,
    EyeOff,
    Folder,
    Link,
    Mute,
    Plus,
    Minus,
    Search,
    Safe,
    GuideShow,
    GuideLock,
    GuideClear,
    GuideNewH,
    GuideNewV,
    Grid,
    Merge,
    NewSeq,
    SmartAdd,
    NewTrans,
    DelTrans,
    SelFirst,
    PlaySel,
    Logo,
}

fn poly_line(pts: &[(f32, f32)], o: Vec2, s: f32, th: f32, c: Color, closed: bool) {
    let n = pts.len();
    for i in 0..n {
        if i + 1 == n && !closed {
            break;
        }
        let a = pts[i];
        let b = pts[(i + 1) % n];
        draw_line(o.x + a.0 * s, o.y + a.1 * s, o.x + b.0 * s, o.y + b.1 * s, th, c);
    }
}

/// Draw an icon designed on a 16x16 grid, centred in `r`.
pub fn draw_icon(icon: Icon, r: Rect, c: Color) {
    let size = r.w.min(r.h) * 0.62;
    let s = size / 16.0;
    let o = vec2(r.x + (r.w - size) / 2.0, r.y + (r.h - size) / 2.0);
    let p = |x: f32, y: f32| vec2(o.x + x * s, o.y + y * s);
    let l = |a: (f32, f32), b: (f32, f32), t: f32| draw_line(o.x + a.0 * s, o.y + a.1 * s, o.x + b.0 * s, o.y + b.1 * s, t * s.max(0.8), c);
    let rect = |x: f32, y: f32, w: f32, h: f32| draw_rectangle_lines(o.x + x * s, o.y + y * s, w * s, h * s, 1.4 * s.max(0.8), c);
    let fill = |x: f32, y: f32, w: f32, h: f32, col: Color| draw_rectangle(o.x + x * s, o.y + y * s, w * s, h * s, col);
    let tri = |a: (f32, f32), b: (f32, f32), d: (f32, f32), col: Color| draw_triangle(p(a.0, a.1), p(b.0, b.1), p(d.0, d.1), col);
    let circ = |x: f32, y: f32, rr: f32| draw_circle_lines(o.x + x * s, o.y + y * s, rr * s, 1.4 * s.max(0.8), c);
    let dot = |x: f32, y: f32, rr: f32, col: Color| draw_circle(o.x + x * s, o.y + y * s, rr * s, col);
    match icon {
        Icon::Select => {
            tri((3.0, 1.0), (3.0, 14.0), (12.0, 9.0), c);
            l((7.0, 10.0), (10.0, 15.0), 2.0);
        }
        Icon::WsTimeline => {
            rect(1.0, 2.0, 14.0, 6.0);
            fill(1.0, 10.0, 5.0, 4.0, c);
            fill(7.0, 10.0, 3.0, 4.0, c);
            fill(11.0, 10.0, 4.0, 4.0, c);
        }
        Icon::WsHorizontal => {
            for i in 0..3 {
                rect(1.0 + i as f32 * 5.0, 3.0, 4.0, 3.5);
                fill(1.0 + i as f32 * 5.0, 9.0, 4.0, 1.0, c);
                fill(1.0 + i as f32 * 5.0, 12.0, 4.0, 1.0, c);
            }
        }
        Icon::WsVertical => {
            for i in 0..2 {
                rect(1.0, 1.5 + i as f32 * 7.5, 6.0, 5.0);
                fill(9.0, 2.5 + i as f32 * 7.5, 6.0, 1.0, c);
                fill(9.0, 5.0 + i as f32 * 7.5, 5.0, 1.0, c);
            }
        }
        Icon::WsPitch => {
            rect(1.0, 2.0, 14.0, 9.0);
            tri((6.0, 4.5), (6.0, 8.5), (10.0, 6.5), c);
            l((8.0, 11.0), (5.0, 15.0), 1.2);
            l((8.0, 11.0), (11.0, 15.0), 1.2);
        }
        Icon::Cube => {
            poly_line(&[(2.0, 5.0), (8.0, 2.0), (14.0, 5.0), (14.0, 12.0), (8.0, 15.0), (2.0, 12.0)], o, s, 1.2, c, true);
            l((2.0, 5.0), (8.0, 8.0), 1.2);
            l((14.0, 5.0), (8.0, 8.0), 1.2);
            l((8.0, 8.0), (8.0, 15.0), 1.2);
        }
        Icon::Camera => {
            rect(1.0, 5.0, 10.0, 8.0);
            tri((11.0, 9.0), (15.0, 5.5), (15.0, 12.5), c);
            dot(4.0, 3.5, 2.0, c);
            dot(8.5, 3.5, 2.0, c);
        }
        Icon::CamBegin | Icon::CamCurrent | Icon::CamEnd => {
            // a panel bar with a keyframe diamond at its start, playhead or end
            rect(1.0, 9.0, 14.0, 5.0);
            let kx = match icon {
                Icon::CamBegin => 2.5,
                Icon::CamCurrent => 8.0,
                _ => 13.5,
            };
            if icon == Icon::CamCurrent {
                l((8.0, 1.0), (8.0, 15.0), 1.0);
            }
            let d = 3.2;
            tri((kx, 6.0 - d), (kx + d, 6.0), (kx - d, 6.0), C_YELLOW);
            tri((kx, 6.0 + d), (kx + d, 6.0), (kx - d, 6.0), C_YELLOW);
        }
        Icon::CamCopy | Icon::CamPaste => {
            rect(1.0, 3.0, 8.0, 6.0);
            tri((9.0, 6.0), (12.0, 3.5), (12.0, 8.5), c);
            if icon == Icon::CamCopy {
                rect(6.0, 9.0, 8.0, 6.0);
            } else {
                rect(5.0, 10.0, 10.0, 5.0);
                l((10.0, 10.0), (10.0, 15.0), 1.0);
            }
        }
        Icon::Gradient => {
            for i in 0..12 {
                let t = i as f32 / 11.0;
                fill(2.0 + i as f32, 3.0, 1.1, 10.0, Color::new(0.15 + 0.8 * t, 0.35 + 0.4 * t, 0.9 - 0.5 * t, 1.0));
            }
            rect(2.0, 3.0, 12.0, 10.0);
            dot(3.0, 8.0, 1.6, WHITE);
            dot(13.0, 8.0, 1.6, WHITE);
        }
        Icon::PaintUnpainted | Icon::Unpaint => {
            poly_line(&[(3.0, 7.0), (8.0, 2.0), (13.0, 7.0), (8.0, 12.0)], o, s, 1.4, c, true);
            if icon == Icon::PaintUnpainted {
                draw_circle_lines(o.x + 13.5 * s, o.y + 12.5 * s, 2.2 * s, 1.2 * s, Color::new(0.3, 0.6, 0.95, 1.0));
                l((11.0, 15.0), (16.0, 10.0), 1.0);
            } else {
                l((10.5, 10.0), (15.5, 15.0), 1.6);
                l((15.5, 10.0), (10.5, 15.0), 1.6);
            }
        }
        Icon::CloseGap => {
            draw_arc(o.x + 8.0 * s, o.y + 9.0 * s, 16, 5.5 * s, 210.0, 1.6 * s, 300.0, c);
            for k in 0..3 {
                let x = 4.0 + k as f32 * 3.0;
                l((x, 4.0), (x + 1.5, 4.0), 1.2);
            }
        }
        Icon::Colour => {
            dot(6.0, 6.0, 3.6, Color::new(0.9, 0.3, 0.3, 1.0));
            dot(10.5, 6.5, 3.6, Color::new(0.3, 0.7, 0.35, 1.0));
            dot(8.0, 10.5, 3.6, Color::new(0.3, 0.5, 0.95, 1.0));
        }
        Icon::Contour => {
            // a curve with two points and a handle
            let mut prev = (2.0f32, 13.0f32);
            for k in 1..=12 {
                let t = k as f32 / 12.0;
                let u = 1.0 - t;
                let x = u * u * u * 2.0 + 3.0 * u * u * t * 4.0 + 3.0 * u * t * t * 12.0 + t * t * t * 14.0;
                let y = u * u * u * 13.0 + 3.0 * u * u * t * 2.0 + 3.0 * u * t * t * 2.0 + t * t * t * 12.0;
                l(prev, (x, y), 1.3);
                prev = (x, y);
            }
            fill(0.5, 11.5, 3.0, 3.0, c);
            fill(12.5, 10.5, 3.0, 3.0, c);
            l((4.0, 2.0), (12.0, 2.0), 0.9);
            dot(4.0, 2.0, 1.4, C_ACCENT_HI);
            dot(12.0, 2.0, 1.4, C_ACCENT_HI);
        }
        Icon::Cutter => {
            poly_line(&[(2.0, 4.0), (6.0, 1.0), (13.0, 3.0), (14.0, 9.0), (9.0, 13.0), (3.0, 11.0)], o, s, 1.2, c, true);
            dot(3.0, 14.0, 1.6, c);
            l((3.0, 14.0), (3.0, 11.0), 1.0);
        }
        Icon::SelectColour => {
            tri((2.0, 1.0), (2.0, 11.0), (9.0, 7.0), c);
            dot(12.0, 12.0, 3.5, Color::new(0.95, 0.4, 0.3, 1.0));
        }
        Icon::LayerTransform => {
            rect(3.0, 3.0, 10.0, 10.0);
            for (x, y) in [(3.0, 3.0), (13.0, 3.0), (3.0, 13.0), (13.0, 13.0)] {
                fill(x - 1.5, y - 1.5, 3.0, 3.0, c);
            }
        }
        Icon::Brush => {
            l((13.0, 2.0), (7.0, 9.0), 2.2);
            tri((7.0, 8.0), (4.0, 10.0), (8.5, 10.5), c);
            dot(4.0, 12.5, 2.6, Color::new(0.95, 0.45, 0.35, 1.0));
        }
        Icon::Stencil => {
            rect(2.0, 6.0, 9.0, 8.0);
            l((14.0, 1.0), (8.0, 8.0), 2.2);
            dot(7.0, 10.0, 2.2, C_ACCENT_HI);
        }
        Icon::Stamp => {
            fill(6.0, 2.0, 4.0, 6.0, c);
            fill(3.0, 8.0, 10.0, 3.0, c);
            fill(2.0, 13.0, 12.0, 1.5, c);
        }
        Icon::Pencil => {
            l((13.0, 2.0), (4.0, 11.0), 3.0);
            tri((4.0, 11.0), (2.5, 13.5), (5.5, 12.5), Color::new(0.95, 0.8, 0.4, 1.0));
        }
        Icon::Text => {
            l((3.0, 3.0), (13.0, 3.0), 2.2);
            l((8.0, 3.0), (8.0, 14.0), 2.2);
        }
        Icon::Eraser => {
            let pts = [(2.0, 10.0), (8.0, 4.0), (13.0, 9.0), (7.0, 15.0)];
            draw_triangle(p(pts[0].0, pts[0].1), p(pts[1].0, pts[1].1), p(pts[2].0, pts[2].1), Color::new(0.95, 0.55, 0.65, 1.0));
            draw_triangle(p(pts[0].0, pts[0].1), p(pts[2].0, pts[2].1), p(pts[3].0, pts[3].1), Color::new(0.95, 0.55, 0.65, 1.0));
            poly_line(&pts, o, s, 1.2, c, true);
        }
        Icon::Paint => {
            poly_line(&[(3.0, 7.0), (8.0, 2.0), (13.0, 7.0), (8.0, 12.0)], o, s, 1.4, c, true);
            dot(13.5, 12.5, 2.0, Color::new(0.3, 0.6, 0.95, 1.0));
        }
        Icon::Line => l((2.0, 14.0), (14.0, 2.0), 1.6),
        Icon::Rect => rect(2.0, 4.0, 12.0, 9.0),
        Icon::Ellipse => {
            draw_ellipse_lines(o.x + 8.0 * s, o.y + 8.0 * s, 6.5 * s, 5.0 * s, 0.0, 1.4 * s.max(0.8), c);
        }
        Icon::Polyline => poly_line(&[(1.0, 13.0), (5.0, 4.0), (10.0, 11.0), (15.0, 3.0)], o, s, 1.4, c, false),
        Icon::Dropper => {
            l((12.0, 4.0), (4.0, 12.0), 2.0);
            dot(12.5, 3.5, 2.5, c);
            dot(3.0, 13.0, 1.4, c);
        }
        Icon::Hand => {
            for (i, h) in [8.0, 10.0, 10.0, 8.0].iter().enumerate() {
                let x = 4.0 + i as f32 * 2.6;
                l((x, 10.0), (x, 10.0 - h * 0.8), 1.8);
            }
            fill(3.0, 9.0, 10.0, 5.5, c);
        }
        Icon::Zoom | Icon::Search => {
            circ(6.5, 6.5, 4.5);
            l((10.0, 10.0), (14.5, 14.5), 2.2);
        }
        Icon::RotateView => {
            draw_arc(o.x + 8.0 * s, o.y + 8.0 * s, 12, 5.5 * s, 200.0, 1.5 * s, 270.0, c);
            tri((12.0, 1.0), (15.0, 6.0), (10.0, 6.0), c);
        }
        Icon::New => {
            poly_line(&[(3.0, 1.0), (10.0, 1.0), (13.0, 4.0), (13.0, 15.0), (3.0, 15.0)], o, s, 1.3, c, true);
        }
        Icon::Open => {
            poly_line(&[(1.0, 3.0), (6.0, 3.0), (7.5, 5.0), (14.0, 5.0), (14.0, 13.0), (1.0, 13.0)], o, s, 1.3, c, true);
        }
        Icon::Save | Icon::SaveAs => {
            rect(2.0, 2.0, 12.0, 12.0);
            fill(5.0, 2.0, 6.0, 4.0, c);
            rect(4.5, 9.0, 7.0, 5.0);
            if icon == Icon::SaveAs {
                dot(13.5, 13.5, 2.5, C_YELLOW);
            }
        }
        Icon::Cut => {
            circ(4.0, 12.0, 2.2);
            circ(12.0, 12.0, 2.2);
            l((5.5, 10.0), (11.0, 2.0), 1.3);
            l((10.5, 10.0), (5.0, 2.0), 1.3);
        }
        Icon::Copy => {
            rect(2.0, 2.0, 8.0, 9.0);
            rect(6.0, 5.0, 8.0, 9.0);
        }
        Icon::Paste => {
            rect(3.0, 3.0, 10.0, 12.0);
            fill(6.0, 1.5, 4.0, 3.0, c);
        }
        Icon::Delete | Icon::DelPanel | Icon::LayerDel => {
            l((3.0, 3.0), (13.0, 13.0), 2.0);
            l((13.0, 3.0), (3.0, 13.0), 2.0);
        }
        Icon::Undo | Icon::Redo => {
            let flip = if icon == Icon::Redo { -1.0 } else { 1.0 };
            let fx = |x: f32| if flip < 0.0 { 16.0 - x } else { x };
            draw_arc(o.x + 9.0 * s * if flip < 0.0 { 7.0 / 9.0 } else { 1.0 }, o.y + 9.0 * s, 10, 5.0 * s, if flip > 0.0 { 180.0 } else { 270.0 }, 1.5 * s, 180.0, c);
            tri((fx(1.0), 9.0), (fx(7.0), 9.0), (fx(4.0), 5.0), c);
        }
        Icon::NewPanel => {
            rect(1.0, 3.0, 11.0, 9.0);
            l((13.0, 9.0), (13.0, 15.0), 1.6);
            l((10.0, 12.0), (16.0, 12.0), 1.6);
        }
        Icon::DupPanel => {
            rect(1.0, 1.0, 10.0, 8.0);
            rect(5.0, 6.0, 10.0, 8.0);
        }
        Icon::NewScene => {
            rect(1.0, 4.0, 6.0, 8.0);
            rect(8.0, 4.0, 6.0, 8.0);
            fill(0.0, 13.5, 15.0, 1.5, C_YELLOW);
        }
        Icon::SplitScene => {
            rect(1.0, 4.0, 5.0, 8.0);
            rect(10.0, 4.0, 5.0, 8.0);
            l((8.0, 1.0), (8.0, 15.0), 1.2);
        }
        Icon::Onion => {
            // stacked sheets: the panel before (red) and after (green)
            let t = 1.4 * s.max(0.8);
            draw_rectangle_lines(o.x + 1.0 * s, o.y + 1.0 * s, 9.0 * s, 9.0 * s, t, Color::new(0.9, 0.35, 0.35, 1.0));
            fill(3.5, 3.5, 9.0, 9.0, c);
            draw_rectangle_lines(o.x + 6.0 * s, o.y + 6.0 * s, 9.0 * s, 9.0 * s, t, Color::new(0.35, 0.8, 0.4, 1.0));
        }
        Icon::OnionPrev | Icon::OnionNext => {
            // a sheet with an arrow pointing back (red) or forward (green)
            let prev = icon == Icon::OnionPrev;
            let col = if prev { Color::new(0.9, 0.4, 0.4, 1.0) } else { Color::new(0.4, 0.85, 0.45, 1.0) };
            let t = 1.4 * s.max(0.8);
            draw_rectangle_lines(o.x + if prev { 6.0 } else { 1.0 } * s, o.y + 2.0 * s, 9.0 * s, 11.0 * s, t, col);
            if prev {
                tri((5.0, 4.0), (5.0, 11.0), (0.5, 7.5), c);
            } else {
                tri((11.0, 4.0), (11.0, 11.0), (15.5, 7.5), c);
            }
        }
        Icon::OnionLayer => {
            // layer stack with the selected layer lit
            rect(2.0, 2.0, 12.0, 3.0);
            fill(2.0, 6.5, 12.0, 3.0, Color::new(0.45, 0.85, 0.95, 1.0));
            rect(2.0, 11.0, 12.0, 3.0);
        }
        Icon::FlipForward => {
            rect(1.0, 3.0, 8.0, 10.0);
            tri((9.5, 4.0), (9.5, 12.0), (15.0, 8.0), c);
        }
        Icon::OnionExpand => {
            for i in 0..3 {
                rect(0.5 + i as f32 * 2.3, 5.0, 1.8, 6.0);
                rect(9.2 + i as f32 * 2.3, 5.0, 1.8, 6.0);
            }
            fill(7.2, 3.0, 1.6, 10.0, c);
        }
        Icon::BgLayer => {
            // a little landscape: background layer
            rect(1.0, 3.0, 14.0, 10.0);
            tri((2.0, 12.0), (7.0, 6.0), (11.0, 12.0), c);
            dot(11.5, 6.0, 1.6, c);
        }
        Icon::ThumbMode => {
            fill(1.0, 2.0, 6.0, 5.0, c);
            fill(9.0, 2.0, 6.0, 5.0, c);
            fill(1.0, 9.0, 6.0, 5.0, c);
            rect(9.0, 9.0, 6.0, 5.0);
        }
        Icon::FieldGrid => {
            rect(1.0, 1.0, 14.0, 14.0);
            for k in [5.6f32, 10.3] {
                l((k, 1.0), (k, 15.0), 0.8);
                l((1.0, k), (15.0, k), 0.8);
            }
        }
        Icon::ActionSafe | Icon::TitleSafe => {
            rect(0.5, 2.0, 15.0, 12.0);
            let d = if icon == Icon::ActionSafe { 2.0 } else { 4.0 };
            rect(0.5 + d, 2.0 + d * 0.8, 15.0 - 2.0 * d, 12.0 - 1.6 * d);
        }
        Icon::Safe43 | Icon::Area43 => {
            rect(0.5, 2.0, 15.0, 12.0);
            l((3.5, 2.0), (3.5, 14.0), 1.2);
            l((12.5, 2.0), (12.5, 14.0), 1.2);
            if icon == Icon::Safe43 {
                rect(5.0, 4.5, 6.0, 7.0);
            }
        }
        Icon::CamMask => {
            fill(0.5, 2.0, 15.0, 12.0, Color::new(c.r, c.g, c.b, 0.5));
            fill(4.0, 5.0, 8.0, 6.0, Color::new(0.2, 0.2, 0.2, 1.0));
            rect(4.0, 5.0, 8.0, 6.0);
        }
        Icon::PropGrid => {
            rect(0.5, 2.0, 15.0, 12.0);
            l((5.5, 2.0), (5.5, 14.0), 0.8);
            l((10.5, 2.0), (10.5, 14.0), 0.8);
            l((0.5, 6.0), (15.5, 6.0), 0.8);
            l((0.5, 10.0), (15.5, 10.0), 0.8);
        }
        Icon::Guides => {
            l((1.0, 14.0), (15.0, 2.0), 1.2);
            l((1.0, 8.0), (15.0, 8.0), 0.8);
        }
        Icon::Overlays => {
            rect(1.0, 4.0, 10.0, 10.0);
            rect(5.0, 1.0, 10.0, 10.0);
        }
        Icon::CamLabel => {
            rect(0.5, 4.0, 15.0, 10.0);
            fill(2.0, 1.0, 7.0, 2.0, c);
        }
        Icon::CamPath => {
            l((1.5, 13.0), (6.0, 6.0), 1.2);
            l((6.0, 6.0), (10.0, 9.0), 1.2);
            l((10.0, 9.0), (14.5, 3.0), 1.2);
            dot(1.5, 13.0, 1.8, c);
            dot(14.5, 3.0, 1.8, c);
        }
        Icon::ResetView => {
            rect(2.0, 3.0, 12.0, 10.0);
            l((8.0, 5.0), (8.0, 11.0), 1.0);
            l((5.0, 8.0), (11.0, 8.0), 1.0);
        }
        Icon::ResetRot => {
            circ(8.0, 8.5, 5.5);
            tri((10.0, 0.5), (14.5, 3.5), (10.0, 5.5), c);
        }
        Icon::LookAt => {
            circ(8.0, 8.0, 5.0);
            dot(8.0, 8.0, 1.8, c);
            l((8.0, 0.5), (8.0, 3.0), 1.2);
            l((8.0, 13.0), (8.0, 15.5), 1.2);
            l((0.5, 8.0), (3.0, 8.0), 1.2);
            l((13.0, 8.0), (15.5, 8.0), 1.2);
        }
        Icon::Pov => {
            l((8.0, 8.0), (8.0, 1.0), 1.2);
            l((8.0, 8.0), (15.0, 12.0), 1.2);
            l((8.0, 8.0), (1.0, 12.0), 1.2);
            dot(8.0, 8.0, 1.6, c);
        }
        Icon::LayersFold => {
            tri((2.0, 3.0), (2.0, 13.0), (7.5, 8.0), c);
            tri((8.5, 3.0), (8.5, 13.0), (14.0, 8.0), c);
        }
        Icon::LayerLock(locked) => {
            // document sheet with yellow padlock at bottom-right corner
            fill(1.5, 1.5, 9.0, 11.0, Color::new(0.84, 0.86, 0.90, 1.0));
            l((1.5, 1.5), (10.5, 1.5), 1.0);
            l((1.5, 1.5), (1.5, 12.5), 1.0);
            let lc = Color::new(0.92, 0.76, 0.22, 1.0);
            fill(7.5, 8.0, 7.0, 6.5, lc);
            let lift = if locked { 0.0 } else { 1.8 };
            draw_line(o.x + 9.0 * s, o.y + (8.0 - lift) * s, o.x + 9.0 * s, o.y + (5.5 - lift) * s, 1.4 * s, lc);
            draw_line(o.x + 13.0 * s, o.y + 8.0 * s, o.x + 13.0 * s, o.y + (5.5 - lift) * s, 1.4 * s, lc);
            draw_line(o.x + 9.0 * s, o.y + (5.5 - lift) * s, o.x + 13.0 * s, o.y + (5.5 - lift) * s, 1.4 * s, lc);
        }
        Icon::Lock | Icon::Unlock => {
            rect(3.0, 7.0, 10.0, 8.0);
            let lift = if icon == Icon::Unlock { 2.5 } else { 0.0 };
            l((5.0, 7.0 - lift), (5.0, 4.0 - lift), 1.4);
            l((11.0, 7.0), (11.0, 4.0 - lift), 1.4);
            l((5.0, 4.0 - lift), (11.0, 4.0 - lift), 1.4);
        }
        Icon::Animate => {
            // a little running figure
            dot(9.0, 2.5, 1.8, c);
            l((8.5, 4.5), (7.0, 9.5), 1.4);
            l((7.0, 9.5), (4.0, 14.5), 1.4);
            l((7.0, 9.5), (10.5, 14.5), 1.4);
            l((8.0, 6.0), (4.0, 7.5), 1.2);
            l((8.0, 6.0), (12.0, 7.0), 1.2);
        }
        Icon::VectorLayerAdd => {
            // white vector layer sheet + shapes + blue '+' circle badge
            fill(1.5, 1.5, 10.0, 11.0, Color::new(0.88, 0.90, 0.92, 1.0));
            dot(5.0, 5.2, 2.0, Color::new(0.88, 0.30, 0.28, 1.0));
            tri((5.5, 10.5), (9.5, 5.0), (10.5, 10.5), Color::new(0.92, 0.72, 0.20, 1.0));
            dot(12.0, 11.8, 3.4, Color::new(0.24, 0.68, 0.88, 1.0));
            draw_line(o.x + 12.0 * s, o.y + 9.8 * s, o.x + 12.0 * s, o.y + 13.8 * s, 1.4 * s, WHITE);
            draw_line(o.x + 10.0 * s, o.y + 11.8 * s, o.x + 14.0 * s, o.y + 11.8 * s, 1.4 * s, WHITE);
        }
        Icon::BitmapAdd => {
            // white bitmap landscape sheet + blue '+' circle badge
            fill(1.5, 1.5, 10.0, 11.0, Color::new(0.84, 0.90, 0.96, 1.0));
            tri((2.0, 11.5), (5.5, 6.0), (9.5, 11.5), Color::new(0.32, 0.68, 0.38, 1.0));
            dot(8.5, 4.2, 1.3, Color::new(0.92, 0.78, 0.25, 1.0));
            dot(12.0, 11.8, 3.4, Color::new(0.24, 0.68, 0.88, 1.0));
            draw_line(o.x + 12.0 * s, o.y + 9.8 * s, o.x + 12.0 * s, o.y + 13.8 * s, 1.4 * s, WHITE);
            draw_line(o.x + 10.0 * s, o.y + 11.8 * s, o.x + 14.0 * s, o.y + 11.8 * s, 1.4 * s, WHITE);
        }
        Icon::Trash => {
            l((2.5, 4.0), (13.5, 4.0), 1.4);
            l((6.0, 4.0), (6.5, 2.0), 1.2);
            l((6.5, 2.0), (9.5, 2.0), 1.2);
            l((9.5, 2.0), (10.0, 4.0), 1.2);
            l((4.0, 5.5), (5.0, 14.5), 1.3);
            l((12.0, 5.5), (11.0, 14.5), 1.3);
            l((5.0, 14.5), (11.0, 14.5), 1.3);
            l((6.8, 7.0), (7.0, 12.5), 1.0);
            l((9.2, 7.0), (9.0, 12.5), 1.0);
        }
        Icon::SpreadMotion => {
            // curved motion arc + key dots over 3 panel squares
            l((2.5, 7.5), (8.0, 3.5), 1.2);
            l((8.0, 3.5), (13.5, 6.5), 1.2);
            for (kx, ky) in [(2.5, 7.5), (8.0, 3.5), (13.5, 6.5)] {
                dot(kx, ky, 1.4, Color::new(0.85, 0.90, 0.95, 1.0));
            }
            for x in [1.5, 6.2, 10.9] {
                fill(x, 10.2, 3.6, 3.6, Color::new(0.32, 0.68, 0.92, 1.0));
            }
        }
        Icon::Snap => {
            // a magnet
            l((4.0, 2.0), (4.0, 9.0), 2.2);
            l((12.0, 2.0), (12.0, 9.0), 2.2);
            circ(8.0, 9.0, 4.0);
            fill(2.8, 1.0, 2.4, 2.5, Color::new(0.9, 0.35, 0.35, 1.0));
            fill(10.8, 1.0, 2.4, 2.5, Color::new(0.9, 0.35, 0.35, 1.0));
        }
        Icon::Overwrite => {
            fill(1.0, 5.0, 7.0, 7.0, Color::new(0.9, 0.35, 0.35, 1.0));
            rect(6.0, 3.0, 9.0, 11.0);
        }
        Icon::AnimaticMode => {
            rect(1.0, 3.0, 14.0, 10.0);
            l((5.0, 3.0), (5.0, 13.0), 1.0);
            l((10.0, 3.0), (10.0, 13.0), 1.0);
            tri((11.5, 6.0), (11.5, 10.0), (14.0, 8.0), Color::new(0.9, 0.35, 0.35, 1.0));
        }
        Icon::TimelineMenu => {
            rect(2.0, 1.0, 10.0, 14.0);
            for k in 0..3 {
                l((4.5, 4.5 + k as f32 * 3.5), (9.5, 4.5 + k as f32 * 3.5), 1.2);
            }
            tri((11.0, 11.0), (15.0, 11.0), (13.0, 14.0), c);
        }
        Icon::LightTable | Icon::Logo => {
            let col = if icon == Icon::LightTable { C_YELLOW } else { c };
            dot(8.0, 5.8, 4.4, col);
            fill(6.0, 9.8, 4.0, 2.0, col);
            if icon == Icon::LightTable {
                fill(6.2, 11.8, 3.6, 2.6, Color::new(0.65, 0.68, 0.72, 1.0));
            } else {
                fill(6.0, 11.0, 4.0, 3.5, col);
            }
        }
        Icon::ZoomIn | Icon::ZoomOut => {
            circ(6.5, 6.5, 4.5);
            l((10.0, 10.0), (14.5, 14.5), 2.2);
            l((4.5, 6.5), (8.5, 6.5), 1.3);
            if icon == Icon::ZoomIn {
                l((6.5, 4.5), (6.5, 8.5), 1.3);
            }
        }
        Icon::Fit => {
            for (a, b, d) in [((1.0, 5.0), (1.0, 1.0), (5.0, 1.0)), ((11.0, 1.0), (15.0, 1.0), (15.0, 5.0)), ((15.0, 11.0), (15.0, 15.0), (11.0, 15.0)), ((5.0, 15.0), (1.0, 15.0), (1.0, 11.0))] {
                l(a, b, 1.5);
                l(b, d, 1.5);
            }
        }
        Icon::First => {
            fill(2.0, 3.0, 2.0, 10.0, c);
            tri((14.0, 3.0), (14.0, 13.0), (5.0, 8.0), c);
        }
        Icon::Prev => {
            tri((8.0, 3.0), (8.0, 13.0), (1.0, 8.0), c);
            tri((15.0, 3.0), (15.0, 13.0), (8.0, 8.0), c);
        }
        Icon::Play => tri((4.0, 2.0), (4.0, 14.0), (14.0, 8.0), c),
        Icon::Pause => {
            fill(3.5, 2.0, 3.0, 12.0, c);
            fill(9.5, 2.0, 3.0, 12.0, c);
        }
        Icon::Stop => fill(3.0, 3.0, 10.0, 10.0, c),
        Icon::Next => {
            tri((1.0, 3.0), (1.0, 13.0), (8.0, 8.0), c);
            tri((8.0, 3.0), (8.0, 13.0), (15.0, 8.0), c);
        }
        Icon::Last => {
            tri((2.0, 3.0), (2.0, 13.0), (11.0, 8.0), c);
            fill(12.0, 3.0, 2.0, 10.0, c);
        }
        Icon::NewSeq => {
            rect(1.0, 4.0, 5.0, 8.0);
            rect(10.0, 4.0, 5.0, 8.0);
            fill(6.5, 2.0, 3.0, 12.0, Color::new(0.45, 0.75, 0.95, 1.0));
        }
        Icon::SmartAdd => {
            rect(1.0, 3.0, 12.0, 10.0);
            fill(9.0, 9.0, 6.0, 2.0, Color::new(0.45, 0.85, 0.45, 1.0));
            fill(11.0, 7.0, 2.0, 6.0, Color::new(0.45, 0.85, 0.45, 1.0));
        }
        Icon::NewTrans => {
            fill(2.0, 3.0, 12.0, 10.0, Color::new(0.25, 0.75, 0.85, 1.0));
            l((2.0, 3.0), (14.0, 13.0), 1.3);
            l((14.0, 3.0), (2.0, 13.0), 1.3);
        }
        Icon::DelTrans => {
            rect(2.0, 3.0, 12.0, 10.0);
            l((5.0, 6.0), (11.0, 10.0), 1.5);
            l((11.0, 6.0), (5.0, 10.0), 1.5);
        }
        Icon::SelFirst => {
            fill(2.0, 3.0, 2.5, 10.0, c);
            tri((13.0, 3.0), (13.0, 13.0), (6.0, 8.0), c);
        }
        Icon::PlaySel => {
            tri((3.0, 2.0), (3.0, 11.0), (11.0, 6.5), c);
            fill(2.0, 12.5, 12.0, 2.0, Color::new(0.45, 0.85, 0.95, 1.0));
        }
        Icon::Loop => {
            draw_arc(o.x + 8.0 * s, o.y + 8.0 * s, 14, 5.5 * s, 30.0, 1.5 * s, 300.0, c);
            tri((12.0, 1.5), (15.5, 6.0), (10.5, 6.5), c);
        }
        Icon::Sound | Icon::Mute => {
            fill(1.5, 5.5, 3.5, 5.0, c);
            tri((4.0, 8.0), (9.0, 2.0), (9.0, 14.0), c);
            if icon == Icon::Sound {
                draw_arc(o.x + 9.0 * s, o.y + 8.0 * s, 8, 3.5 * s, -50.0, 1.2 * s, 100.0, c);
                draw_arc(o.x + 9.0 * s, o.y + 8.0 * s, 8, 6.0 * s, -50.0, 1.2 * s, 100.0, c);
            } else {
                l((11.0, 5.0), (15.0, 11.0), 1.5);
                l((15.0, 5.0), (11.0, 11.0), 1.5);
            }
        }
        Icon::Pdf => {
            poly_line(&[(3.0, 1.0), (10.0, 1.0), (13.0, 4.0), (13.0, 15.0), (3.0, 15.0)], o, s, 1.3, c, true);
            fill(5.0, 6.0, 6.0, 1.3, c);
            fill(5.0, 9.0, 6.0, 1.3, c);
            fill(5.0, 12.0, 4.0, 1.3, c);
        }
        Icon::Movie => {
            rect(1.0, 4.0, 10.0, 8.0);
            tri((11.0, 8.0), (15.0, 4.5), (15.0, 11.5), c);
        }
        Icon::LayerAdd | Icon::GroupAdd => {
            poly_line(&[(1.0, 8.0), (7.0, 5.0), (13.0, 8.0), (7.0, 11.0)], o, s, 1.3, c, true);
            if icon == Icon::GroupAdd {
                poly_line(&[(1.0, 11.0), (7.0, 14.0), (13.0, 11.0)], o, s, 1.3, c, false);
            }
            l((13.0, 0.5), (13.0, 5.5), 1.5);
            l((10.5, 3.0), (15.5, 3.0), 1.5);
        }
        Icon::Up => tri((8.0, 3.0), (14.0, 12.0), (2.0, 12.0), c),
        Icon::Down => tri((8.0, 13.0), (14.0, 4.0), (2.0, 4.0), c),
        Icon::Eye | Icon::EyeOff => {
            draw_ellipse_lines(o.x + 8.0 * s, o.y + 8.0 * s, 7.0 * s, 4.0 * s, 0.0, 1.3 * s, c);
            dot(8.0, 8.0, 2.0, c);
            if icon == Icon::EyeOff {
                l((2.0, 14.0), (14.0, 2.0), 1.5);
            }
        }
        Icon::Folder => {
            poly_line(&[(1.0, 3.0), (6.0, 3.0), (7.5, 5.0), (15.0, 5.0), (15.0, 13.0), (1.0, 13.0)], o, s, 1.2, c, true);
        }
        Icon::Link => {
            draw_ellipse_lines(o.x + 5.5 * s, o.y + 10.0 * s, 4.0 * s, 2.5 * s, -45.0, 1.3 * s, c);
            draw_ellipse_lines(o.x + 10.5 * s, o.y + 6.0 * s, 4.0 * s, 2.5 * s, -45.0, 1.3 * s, c);
        }
        Icon::Plus => {
            l((8.0, 2.0), (8.0, 14.0), 2.0);
            l((2.0, 8.0), (14.0, 8.0), 2.0);
        }
        Icon::Minus => l((2.0, 8.0), (14.0, 8.0), 2.0),
        // alignment guide buttons: an L of rulers (cyan) with a small sign
        Icon::GuideShow | Icon::GuideLock | Icon::GuideClear | Icon::GuideNewH | Icon::GuideNewV => {
            let cyan = Color::new(0.25, 0.8, 0.95, 1.0);
            let lc = |a: (f32, f32), b: (f32, f32)| draw_line(o.x + a.0 * s, o.y + a.1 * s, o.x + b.0 * s, o.y + b.1 * s, 1.4 * s.max(0.8), cyan);
            lc((1.0, 3.0), (12.0, 3.0));
            lc((4.0, 1.0), (4.0, 12.0));
            match icon {
                Icon::GuideShow => {
                    circ(11.5, 11.5, 2.6);
                    dot(11.5, 11.5, 1.0, c);
                }
                Icon::GuideLock => {
                    fill(9.0, 10.5, 5.5, 4.0, c);
                    circ(11.75, 9.5, 1.8);
                }
                Icon::GuideClear => {
                    l((9.0, 9.0), (14.0, 14.0), 1.5);
                    l((14.0, 9.0), (9.0, 14.0), 1.5);
                }
                Icon::GuideNewH => {
                    lc((7.0, 8.0), (15.0, 8.0));
                    l((11.5, 10.0), (11.5, 15.0), 1.2);
                    l((9.0, 12.5), (14.0, 12.5), 1.2);
                }
                _ => {
                    lc((8.0, 6.0), (8.0, 15.0));
                    l((12.5, 9.0), (12.5, 14.0), 1.2);
                    l((10.0, 11.5), (15.0, 11.5), 1.2);
                }
            }
        }
        Icon::Safe => {
            rect(1.0, 2.0, 14.0, 12.0);
            for i in 0..5 {
                let x = 3.5 + i as f32 * 2.2;
                l((x, 4.5), (x + 1.0, 4.5), 1.0);
                l((x, 11.5), (x + 1.0, 11.5), 1.0);
            }
        }
        Icon::Grid => {
            for i in 0..3 {
                for j in 0..3 {
                    fill(1.0 + i as f32 * 5.0, 1.0 + j as f32 * 5.0, 4.0, 4.0, c);
                }
            }
        }
        Icon::Merge => {
            l((4.0, 2.0), (8.0, 8.0), 1.5);
            l((12.0, 2.0), (8.0, 8.0), 1.5);
            l((8.0, 8.0), (8.0, 14.0), 1.5);
        }
    }
}
