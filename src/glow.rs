//! The neon look of our pointers: a bright, rounded arrow with a dark rim and a soft light around it, a comet tail that follows it while it
//! moves, a ring of light where it clicks, and a small dark label beside it that says what it is doing. Every pointer that works at the same
//! time has a color of its own, so several of them can be told apart at a glance.
//! Only pixels, nothing of Windows: everything here can be tested and pictured on any machine. Pictures are premultiplied BGRA.

/// Colors as R, G, B.
pub type Hue = [u8; 3];

pub const LIME: Hue = [200, 255, 62];
pub const CYAN: Hue = [70, 232, 255];
pub const VIOLET: Hue = [170, 120, 255];
pub const PINK: Hue = [255, 96, 196];
pub const AMBER: Hue = [255, 186, 72];

/// The colors of pointers that work side by side, in the order they are handed out. The first is the one of the only pointer there usually is.
pub const LANES: [Hue; 5] = [LIME, CYAN, VIOLET, PINK, AMBER];

/// The rim around the arrow and behind labels: nearly black, a little blue.
pub const RIM: Hue = [14, 16, 22];
pub const PLATE: Hue = [22, 24, 31];
pub const LETTERS: Hue = [236, 239, 246];

/// A color by its name in the settings, or as #rrggbb.
pub fn named(name: &str) -> Option<Hue> {
    let n = name.trim().to_ascii_lowercase();
    Some(match n.as_str() {
        "lime" | "green" => LIME,
        "cyan" | "blue" => CYAN,
        "violet" | "purple" => VIOLET,
        "pink" => PINK,
        "amber" | "orange" => AMBER,
        _ => {
            let hex = n.strip_prefix('#')?;
            if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
                return None;
            }
            let v = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
            [v(0)?, v(2)?, v(4)?]
        }
    })
}

/// The color of the pointer with this number, when `first` is the color of the first one: the others follow in the order of `LANES`.
pub fn lane(i: usize, first: Hue) -> Hue {
    if i == 0 {
        return first;
    }
    let rest: Vec<Hue> = LANES.iter().copied().filter(|h| *h != first).collect();
    rest[(i - 1) % rest.len()]
}

/// The letter a pointer goes by: A, B, C …
pub fn letter(i: usize) -> char {
    (b'A' + (i % 26) as u8) as char
}

/// How a pointer looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Neon {
    pub color: Hue,
    /// How strong the light around it is: 0 none, 1 as meant, up to 2.
    pub glow: f32,
    /// A comet tail behind it while it moves.
    pub trail: bool,
    pub trail_px: u32,
    pub pinpoint: bool,
}

impl Default for Neon {
    fn default() -> Self {
        Self { color: LIME, glow: 1.0, trail: true, trail_px: 160, pinpoint: true }
    }
}

impl Neon {
    /// The same, in the color of another pointer that works beside it.
    pub fn lane(self, i: usize) -> Self {
        Self { color: lane(i, self.color), ..self }
    }

    /// Bound the path before calculating the backing bitmap, including diagonal monitor jumps.
    pub fn limit(&self, scale: f32) -> f32 {
        if self.trail { (self.trail_px as f32 * scale).min(320.0) } else { 0.0 }
    }

    /// Clip the last segment instead of dropping the entire tail on a fast move.
    pub fn clipped(&self, points: impl IntoIterator<Item = (f32, f32)>, scale: f32) -> Vec<(f32, f32)> {
        let mut left = self.limit(scale);
        let mut out: Vec<(f32, f32)> = Vec::new();
        for p in points {
            if left <= 0.0 { break }
            if let Some(&a) = out.last() {
                let (dx, dy) = (p.0 - a.0, p.1 - a.1);
                let d = dx.hypot(dy);
                if d < 0.5 { continue }
                if d >= left {
                    out.push((a.0 + dx * left / d, a.1 + dy * left / d));
                    break;
                }
                left -= d;
            }
            out.push(p);
        }
        out
    }

    /// How far its light reaches beyond its edge, for a pointer so many pixels high.
    pub fn reach(&self, high: f32) -> f32 {
        (high * (0.3 + 0.55 * self.glow.clamp(0.0, 2.0))).ceil() + 2.0
    }
}

/// The arrow in a square of 1 by 1, its tip at 0, 0, with round corners: each corner is cut by a small arc.
pub fn arrow(high: f32, at: (f32, f32)) -> Vec<(f32, f32)> {
    const CORNERS: [(f32, f32); 4] = [(0.0, 0.0), (0.92, 0.38), (0.52, 0.52), (0.38, 0.92)];
    // how round each corner is, as a part of the height
    const ROUND: [f32; 4] = [0.05, 0.1, 0.06, 0.1];
    let mut out = Vec::with_capacity(4 * 7);
    for i in 0..4 {
        let (p, a, b) = (CORNERS[i], CORNERS[(i + 3) % 4], CORNERS[(i + 1) % 4]);
        let r = ROUND[i];
        let unit = |q: (f32, f32)| {
            let (dx, dy) = (q.0 - p.0, q.1 - p.1);
            let l = dx.hypot(dy).max(1e-6);
            (dx / l, dy / l)
        };
        let (u, v) = (unit(a), unit(b));
        // a curve from the way in to the way out
        let (from, to) = ((p.0 + u.0 * r, p.1 + u.1 * r), (p.0 + v.0 * r, p.1 + v.1 * r));
        for s in 0..=6 {
            let t = s as f32 / 6.0;
            let (q0, q1) = ((from.0 + (p.0 - from.0) * t, from.1 + (p.1 - from.1) * t), (p.0 + (to.0 - p.0) * t, p.1 + (to.1 - p.1) * t));
            let q = (q0.0 + (q1.0 - q0.0) * t, q0.1 + (q1.1 - q0.1) * t);
            out.push((at.0 + q.0 * high, at.1 + q.1 * high));
        }
    }
    out
}

/// The executor's single pointer adopts observed native cursor semantics.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CursorShape {
    #[default]
    Arrow, Text, SizeWe, SizeNs, SizeNwse, SizeNesw, Move, Cross, Hand,
}

impl CursorShape {
    pub fn outline(self, high: f32, at: (f32, f32)) -> Vec<(f32, f32)> {
        use CursorShape::*;
        if self == Arrow { return arrow(high, at); }
        const IBEAM: &[(f32,f32)] = &[(-0.24,-0.46),(0.24,-0.46),(0.24,-0.35),(0.06,-0.35),(0.06,0.35),(0.24,0.35),(0.24,0.46),(-0.24,0.46),(-0.24,0.35),(-0.06,0.35),(-0.06,-0.35),(-0.24,-0.35)];
        const SIZE: &[(f32,f32)] = &[(-0.48,0.0),(-0.23,-0.23),(-0.23,-0.07),(0.23,-0.07),(0.23,-0.23),(0.48,0.0),(0.23,0.23),(0.23,0.07),(-0.23,0.07),(-0.23,0.23)];
        const MOVE: &[(f32,f32)] = &[(0.0,-0.48),(0.17,-0.29),(0.07,-0.29),(0.07,-0.07),(0.29,-0.07),(0.29,-0.17),(0.48,0.0),(0.29,0.17),(0.29,0.07),(0.07,0.07),(0.07,0.29),(0.17,0.29),(0.0,0.48),(-0.17,0.29),(-0.07,0.29),(-0.07,0.07),(-0.29,0.07),(-0.29,0.17),(-0.48,0.0),(-0.29,-0.17),(-0.29,-0.07),(-0.07,-0.07),(-0.07,-0.29),(-0.17,-0.29)];
        const CROSS: &[(f32,f32)] = &[(-0.06,-0.43),(0.06,-0.43),(0.06,-0.06),(0.43,-0.06),(0.43,0.06),(0.06,0.06),(0.06,0.43),(-0.06,0.43),(-0.06,0.06),(-0.43,0.06),(-0.43,-0.06),(-0.06,-0.06)];
        const HAND: &[(f32,f32)] = &[(-0.06,0.0),(0.06,0.0),(0.10,0.08),(0.10,0.37),(0.23,0.28),(0.34,0.32),(0.45,0.42),(0.54,0.53),(0.51,0.80),(0.39,0.95),(0.08,0.95),(-0.18,0.60),(-0.16,0.47),(-0.06,0.46),(-0.02,0.53),(-0.02,0.10)];
        let (poly, angle) = match self {
            Text => (IBEAM, 0.0), SizeWe => (SIZE, 0.0),
            SizeNs => (SIZE, std::f32::consts::FRAC_PI_2),
            SizeNwse => (SIZE, std::f32::consts::FRAC_PI_4),
            SizeNesw => (SIZE, -std::f32::consts::FRAC_PI_4),
            Move => (MOVE, 0.0), Cross => (CROSS, 0.0), Hand => (HAND, 0.0),
            Arrow => unreachable!(),
        };
        let (sin, cos) = angle.sin_cos();
        poly.iter().map(|&(x,y)| (at.0 + high*(x*cos-y*sin), at.1 + high*(x*sin+y*cos))).collect()
    }
}

#[cfg(test)]
#[test]
fn contextual_cursor_shapes() {
    use CursorShape::*;
    let at=(200.0,300.0);
    let shapes=[Arrow,Text,SizeWe,SizeNs,SizeNwse,SizeNesw,Move,Cross,Hand];
    let outlines: Vec<_>=shapes.iter().map(|s|s.outline(24.0,at)).collect();
    for poly in &outlines {
        assert!(poly.len()>=4 && poly.iter().all(|p| p.0.is_finite() && p.1.is_finite()));
    }
    for i in 0..outlines.len() { for j in i+1..outlines.len() { assert_ne!(outlines[i],outlines[j]); } }
    let text=&outlines[1];
    assert!(polygon(at,text)<0.0); // I-beam centered at the real caret
    let h=bounds(outlines[2].iter(),0.0); let v=bounds(outlines[3].iter(),0.0);
    assert!(h[2]-h[0]>h[3]-h[1] && v[3]-v[1]>v[2]-v[0]);
}

/// Distance from `p` to the edge of a polygon, negative inside.
pub fn polygon(p: (f32, f32), poly: &[(f32, f32)]) -> f32 {
    let (mut d, mut inside) = (f32::MAX, false);
    let mut a = poly[poly.len() - 1];
    for &b in poly {
        let (e, v) = ((b.0 - a.0, b.1 - a.1), (p.0 - a.0, p.1 - a.1));
        let t = ((v.0 * e.0 + v.1 * e.1) / (e.0 * e.0 + e.1 * e.1).max(1e-9)).clamp(0.0, 1.0);
        d = d.min((v.0 - e.0 * t).hypot(v.1 - e.1 * t));
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
            inside = !inside;
        }
        a = b;
    }
    if inside { -d } else { d }
}

/// Distance to the edge of a rectangle with round corners (x0, y0, x1, y1), negative inside.
pub fn rounded([x0, y0, x1, y1]: [f32; 4], r: f32, p: (f32, f32)) -> f32 {
    let r = r.min((x1 - x0) / 2.0).min((y1 - y0) / 2.0);
    let (qx, qy) = ((p.0 - (x0 + x1) / 2.0).abs() - (x1 - x0) / 2.0 + r, (p.1 - (y0 + y1) / 2.0).abs() - (y1 - y0) / 2.0 + r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

/// A picture being painted: premultiplied R, G, B, A, each 0 to 1.
pub struct Sheet {
    pub w: usize,
    pub h: usize,
    px: Vec<[f32; 4]>,
}

impl Sheet {
    pub fn new(w: usize, h: usize) -> Self {
        Self { w, h, px: vec![[0.0; 4]; w * h] }
    }

    /// Lay a color on top of one pixel, so much of it.
    fn over(&mut self, i: usize, c: [f32; 3], a: f32) {
        if a <= 0.0 {
            return;
        }
        let a = a.min(1.0);
        let p = &mut self.px[i];
        let rest = 1.0 - a;
        for k in 0..3 {
            p[k] = c[k] * a + p[k] * rest;
        }
        p[3] = a + p[3] * rest;
    }

    /// Premultiplied BGRA bytes, the way a layered window takes them.
    pub fn bgra(&self) -> Vec<u8> {
        let to = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        self.px.iter().flat_map(|p| {
            let a = p[3].clamp(0.0, 1.0);
            [to(p[2].min(a)), to(p[1].min(a)), to(p[0].min(a)), to(a)]
        }).collect()
    }

    /// Another premultiplied BGRA picture on top, its corner here.
    pub fn stamp(&mut self, bgra: &[u8], w: usize, h: usize, at: (i32, i32)) {
        for y in 0..h {
            let sy = y as i32 + at.1;
            if sy < 0 || sy >= self.h as i32 {
                continue;
            }
            for x in 0..w {
                let sx = x as i32 + at.0;
                if sx < 0 || sx >= self.w as i32 {
                    continue;
                }
                let s = &bgra[(y * w + x) * 4..][..4];
                let a = s[3] as f32 / 255.0;
                let p = &mut self.px[sy as usize * self.w + sx as usize];
                let rest = 1.0 - a;
                p[0] = s[2] as f32 / 255.0 + p[0] * rest;
                p[1] = s[1] as f32 / 255.0 + p[1] * rest;
                p[2] = s[0] as f32 / 255.0 + p[2] * rest;
                p[3] = a + p[3] * rest;
            }
        }
    }

    /// How much of the pixel is covered, 0 to 1.
    #[cfg(test)]
    pub fn alpha(&self, x: usize, y: usize) -> f32 {
        self.px[y * self.w + x][3]
    }
}

fn rgb(h: Hue) -> [f32; 3] {
    [h[0] as f32 / 255.0, h[1] as f32 / 255.0, h[2] as f32 / 255.0]
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
}

/// One pixel wide soft edges.
fn cover(d: f32) -> f32 {
    (0.5 - d).clamp(0.0, 1.0)
}

/// What is to be painted of one pointer, everything in pixels of the sheet.
pub struct Shot<'a> {
    /// The outline of the pointer; usually `arrow`, but it may be any shape, such as the dot it draws together to while it moves quickly.
    pub body: &'a [(f32, f32)],
    /// Where it points.
    pub hot: (f32, f32),
    /// How high it is.
    pub high: f32,
    /// Where it has just been, from the tip back. Its tail follows these.
    pub tail: &'a [(f32, f32)],
    /// After a click: 0 to 1.
    pub wave: Option<f32>,
    /// How much of all of it is to be seen.
    pub fade: f32,
}

/// The box around a set of points, grown by so much: x0, y0, x1, y1.
pub fn bounds<'a>(points: impl IntoIterator<Item = &'a (f32, f32)>, grow: f32) -> [f32; 4] {
    let e = points.into_iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |e, p| [e[0].min(p.0), e[1].min(p.1), e[2].max(p.0), e[3].max(p.1)]);
    [e[0] - grow, e[1] - grow, e[2] + grow, e[3] + grow]
}

/// Where the paint of this shot can reach: x0, y0, x1, y1.
pub fn extent(s: &Shot, n: &Neon) -> [f32; 4] {
    let reach = n.reach(s.high);
    let mut e = bounds(s.body.iter().chain(if n.trail { s.tail } else { &[] }), reach);
    if s.wave.is_some() {
        let r = s.high * 1.6 + reach;
        e = [e[0].min(s.hot.0 - r), e[1].min(s.hot.1 - r), e[2].max(s.hot.0 + r), e[3].max(s.hot.1 + r)];
    }
    e
}

/// The tail: at each point its distance from the middle line less how thick it is there, and how far back along it that is (0 at the tip).
/// Pieces further away than `far` do not count.
fn tail_at(p: (f32, f32), tail: &[((f32, f32), f32, f32)], far: f32) -> (f32, f32) {
    let (mut best, mut along) = (f32::MAX, 1.0);
    for w in tail.windows(2) {
        let [(a, ta, ua), (b, tb, ub)] = [w[0], w[1]];
        if p.0 < a.0.min(b.0) - far || p.0 > a.0.max(b.0) + far {
            continue;
        }
        let d = (b.0 - a.0, b.1 - a.1);
        let t = (((p.0 - a.0) * d.0 + (p.1 - a.1) * d.1) / (d.0 * d.0 + d.1 * d.1).max(1e-6)).clamp(0.0, 1.0);
        let e = (p.0 - a.0 - d.0 * t).hypot(p.1 - a.1 - d.1 * t) - (ta + (tb - ta) * t);
        if e < best {
            (best, along) = (e, ua + (ub - ua) * t);
        }
    }
    (best, along)
}

/// Paint one pointer onto the sheet.
pub fn paint(sheet: &mut Sheet, s: &Shot, n: &Neon) {
    if s.fade <= 0.0 || s.body.len() < 3 {
        return;
    }
    let color = rgb(n.color);
    let (white, rim) = ([1.0; 3], rgb(RIM));
    let glow = n.glow.clamp(0.0, 2.0);
    let reach = n.reach(s.high);
    let line = (s.high / 12.0).max(1.0);
    // the tail, with how thick it is and how far back each of its points is
    let mut tail = vec![];
    if n.trail && s.tail.len() > 1 {
        let long: f32 = s.tail.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum();
        if long > 2.0 {
            let thick = s.high * 0.2;
            let mut gone = 0.0;
            for (i, p) in s.tail.iter().enumerate() {
                if i > 0 {
                    gone += (p.0 - s.tail[i - 1].0).hypot(p.1 - s.tail[i - 1].1);
                }
                let u = gone / long;
                tail.push((*p, thick * (1.0 - u).powf(0.8), u));
            }
        }
    }
    let body_box = bounds(s.body, reach + 1.0);
    let tail_box = bounds(tail.iter().map(|t| &t.0), reach + s.high * 0.25);
    let in_box = |b: &[f32; 4], p: (f32, f32)| p.0 >= b[0] && p.0 <= b[2] && p.1 >= b[1] && p.1 <= b[3];
    let (soft_body, soft_tail, soft_ring) = (s.high * 0.16 * glow.max(0.05), s.high * 0.22 * glow.max(0.05), s.high * 0.14 * glow.max(0.05));
    let ring = s.wave.map(|w| {
        let e = 1.0 - (1.0 - w).powi(3);
        (s.high * (0.22 + 1.25 * e), (1.0 - w).powf(1.4), w)
    });
    // light falls off toward the lower right: the tip is the brightest
    let (top, bottom) = (mix(color, white, 0.42), mix(color, [0.0; 3], 0.12));
    let far = reach + s.high * 0.25;
    let mut near_row = vec![];
    for y in 0..sheet.h {
        let fy = y as f32 + 0.5;
        // only the pieces of the tail that come near this row
        near_row.clear();
        let mut run: Vec<((f32, f32), f32, f32)> = vec![];
        for w in tail.windows(2) {
            let near = w[0].0.1.min(w[1].0.1) - far <= fy && fy <= w[0].0.1.max(w[1].0.1) + far;
            if near {
                if run.is_empty() {
                    run.push(w[0]);
                }
                run.push(w[1]);
            } else if !run.is_empty() {
                near_row.push(std::mem::take(&mut run));
            }
        }
        if !run.is_empty() {
            near_row.push(run);
        }
        let ring_rows = ring.is_some_and(|(r, _, _)| (fy - s.hot.1).abs() <= r + reach + s.high);
        let body_row = fy >= body_box[1] && fy <= body_box[3];
        if near_row.is_empty() && !ring_rows && !body_row {
            continue;
        }
        for x in 0..sheet.w {
            let p = (x as f32 + 0.5, fy);
            let i = y * sheet.w + x;
            let body = if in_box(&body_box, p) { polygon(p, s.body) } else { f32::MAX };
            let (tl, along) = if in_box(&tail_box, p) {
                near_row.iter().map(|r| tail_at(p, r, far)).fold((f32::MAX, 1.0), |a, b| if b.0 < a.0 { b } else { a })
            } else {
                (f32::MAX, 1.0)
            };
            if body > reach && tl > far && !ring_rows {
                continue;
            }
            let fade = s.fade;
            // the light around everything, below it all
            if glow > 0.0 {
                let a = (-(body.max(0.0)) / soft_body).exp() * 0.5 * glow.min(1.4);
                if body > 0.0 {
                    sheet.over(i, color, a * fade);
                }
                if tl > 0.0 && tl < f32::MAX {
                    sheet.over(i, color, (-tl / soft_tail).exp() * 0.42 * glow.min(1.4) * (1.0 - along).powi(2) * fade);
                }
            }
            if let Some((r, left, w)) = ring {
                let d = (p.0 - s.hot.0).hypot(p.1 - s.hot.1);
                // a flash where it clicked, then a ring that runs out
                sheet.over(i, mix(color, white, 0.5), (-d / (s.high * 0.35)).exp() * (1.0 - w).powi(3) * 0.7 * fade);
                let e = (d - r).abs() - line * 0.8;
                if glow > 0.0 {
                    sheet.over(i, color, (-e.max(0.0) / soft_ring).exp() * 0.55 * left * glow.min(1.4) * fade);
                }
                sheet.over(i, mix(color, white, 0.35), cover(e) * left * fade);
                if n.pinpoint {
                    let (dx, dy) = ((p.0 - s.hot.0).abs(), (p.1 - s.hot.1).abs());
                    let tick = (dx.min(dy) - line * 0.45).max((dx.max(dy) - s.high * 0.47).abs() - s.high * 0.14);
                    sheet.over(i, rim, cover(tick - 0.9) * left * fade);
                    sheet.over(i, white, cover(tick) * left * fade);
                }
            }
            if tl < f32::MAX {
                // the core of the tail is white at its head and the color further back
                let k = (1.0 - along).powf(1.3);
                // A fine pearl core down the middle of the tapered ribbon.
                let spine = (tl + s.high * 0.2 * (1.0 - along).powf(0.8)) / line;
                let pearl = (-spine * spine * 2.5).exp();
                sheet.over(i, mix(color, white, k * (0.32 + 0.60 * pearl)), cover(tl) * k * 0.95 * fade);
            }
            if body < line + 1.0 {
                sheet.over(i, rim, cover(body - line) * 0.92 * fade);
                let t = (((p.0 - s.hot.0) + (p.1 - s.hot.1)) / (s.high * 1.2)).clamp(0.0, 1.0);
                sheet.over(i, mix(top, bottom, t), cover(body) * fade);
                // a thin light just inside the edge, like a lit glass tube
                let g = (body + line * 0.75) / (line * 0.5);
                sheet.over(i, white, (-g * g).exp() * 0.32 * cover(body) * fade);
            }
        }
    }
}

/// A label beside a pointer: a dark plate with round ends, a dot in the pointer's color with a little light, and a thin edge of that color.
/// Returns where its words go: x0, y0, x1, y1. `rect`: the whole plate.
pub fn label(sheet: &mut Sheet, rect: [f32; 4], color: Hue, fade: f32, k: f32) -> [f32; 4] {
    let (c, plate) = (rgb(color), rgb(PLATE));
    let h = rect[3] - rect[1];
    let round = h / 2.0;
    let dot = (rect[0] + h * 0.5, (rect[1] + rect[3]) / 2.0);
    let dot_r = h * 0.16;
    let grow = 6.0 * k;
    let [x0, y0, x1, y1] = [rect[0] - grow, rect[1] - grow, rect[2] + grow, rect[3] + grow];
    for y in (y0.max(0.0) as usize)..(y1.ceil().max(0.0) as usize).min(sheet.h) {
        for x in (x0.max(0.0) as usize)..(x1.ceil().max(0.0) as usize).min(sheet.w) {
            let p = (x as f32 + 0.5, y as f32 + 0.5);
            let i = y * sheet.w + x;
            let d = rounded(rect, round, p);
            // a soft shadow, then the plate with its edge
            sheet.over(i, [0.0; 3], (-(d.max(0.0)) / (3.0 * k)).exp() * 0.35 * (d > 0.0) as u8 as f32 * fade);
            sheet.over(i, mix(plate, c, 0.55), cover(d) * fade);
            sheet.over(i, plate, cover(d + k) * fade);
            let e = (p.0 - dot.0).hypot(p.1 - dot.1);
            sheet.over(i, c, (-(e - dot_r).max(0.0) / (2.5 * k)).exp() * 0.5 * cover(d + k) * fade);
            sheet.over(i, mix(c, [1.0; 3], 0.25), cover(e - dot_r) * fade);
        }
    }
    [dot.0 + dot_r + 0.5 * h * 0.6, rect[1], rect[2] - h * 0.45, rect[3]]
}

/// Where a label of this size goes beside a pointer whose tip is here: below and to the right of it, or to the left where there is no room.
/// `free`: the part of the screen it may be on, x0, y0, x1, y1.
pub fn beside(tip: (f32, f32), high: f32, size: (f32, f32), free: [f32; 4]) -> [f32; 4] {
    let (mut x, mut y) = (tip.0 + high * 0.75, tip.1 + high * 0.95);
    if x + size.0 > free[2] {
        x = tip.0 - high * 0.35 - size.0;
    }
    if y + size.1 > free[3] {
        y = tip.1 - high * 0.2 - size.1;
    }
    x = x.clamp(free[0], (free[2] - size.0).max(free[0]));
    y = y.clamp(free[1], (free[3] - size.1).max(free[1]));
    [x.round(), y.round(), (x + size.0).round(), (y + size.1).round()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shot<'a>(body: &'a [(f32, f32)], tail: &'a [(f32, f32)], wave: Option<f32>) -> Shot<'a> {
        Shot { body, hot: (60.0, 60.0), high: 28.0, tail, wave, fade: 1.0 }
    }

    #[test]
    fn bounded_trails_and_click_marks() {
        let n = Neon::default();
        let pts = [(0.0, 0.0), (0.0, 60.0), (3000.0, 4060.0)];
        assert_eq!(n.clipped(pts, 1.0), [pts[0], pts[1], (60.0, 140.0)]);
        assert_eq!(n.limit(4.0), 320.0);
        assert!(Neon { trail: false, ..n }.clipped(pts, 1.0).is_empty());
        let body = arrow(28.0, (60.0, 60.0));
        let mut a = Sheet::new(120, 120);
        let mut b = Sheet::new(120, 120);
        let s = shot(&body, &[], Some(0.2));
        paint(&mut a, &s, &n);
        paint(&mut b, &s, &Neon { pinpoint: false, ..n });
        assert!(a.alpha(47, 60) > b.alpha(47, 60));
    }

    #[test]
    fn colors_by_name_and_by_number() {
        assert_eq!(named("Lime"), Some(LIME));
        assert_eq!(named("#ff0080"), Some([255, 0, 128]));
        assert_eq!(named("#ff008"), None);
        assert_eq!(named("teal"), None);
        assert_eq!(lane(0, CYAN), CYAN);
        assert_eq!(lane(1, CYAN), LIME, "the others follow, without the first one again");
        assert_ne!(lane(1, LIME), LIME);
        assert_eq!((letter(0), letter(2)), ('A', 'C'));
    }

    #[test]
    fn the_arrow_is_bright_with_a_dark_rim_and_light_around_it() {
        let n = Neon::default();
        let body = arrow(28.0, (60.0, 60.0));
        let mut sh = Sheet::new(140, 140);
        paint(&mut sh, &shot(&body, &[], None), &n);
        let px = sh.bgra();
        let at = |x: usize, y: usize| &px[(y * 140 + x) * 4..][..4];
        let inside = at(70, 70);
        assert!(inside[3] == 255 && inside[1] > 200, "solid and bright: {inside:?}");
        assert!(at(58, 62)[3] > 0 && at(58, 62)[1] < 120, "a dark rim at the edge: {:?}", at(58, 62));
        let halo = at(52, 70);
        assert!(halo[3] > 10 && halo[3] < 200, "light, not solid, just outside: {halo:?}");
        assert_eq!(at(2, 2)[3], 0, "nothing far away");
        assert!(px.chunks(4).all(|c| c[..3].iter().all(|&v| v <= c[3])), "premultiplied");
        // without light nothing is around it
        let mut dim = Sheet::new(140, 140);
        paint(&mut dim, &shot(&body, &[], None), &Neon { glow: 0.0, ..n });
        assert_eq!(dim.bgra()[(70 * 140 + 50) * 4 + 3], 0);
    }

    #[test]
    fn a_tail_follows_it_and_fades() {
        let n = Neon::default();
        let body = arrow(28.0, (60.0, 60.0));
        let tail: Vec<_> = (0..12).map(|i| (60.0 - i as f32 * 5.0, 60.0 + i as f32 * 5.0)).collect();
        let mut sh = Sheet::new(140, 140);
        paint(&mut sh, &shot(&body, &tail, None), &n);
        let (near, far) = (sh.alpha(50, 70), sh.alpha(12, 108));
        assert!(near > far && near > 0.5, "{near} {far}");
        let mut none = Sheet::new(140, 140);
        paint(&mut none, &shot(&body, &tail, None), &Neon { trail: false, ..n });
        assert!(none.alpha(30, 90) < 0.01, "no tail when it is switched off");
        let e = extent(&shot(&body, &tail, None), &n);
        assert!(e[0] < 5.0 && e[3] > 115.0, "the tail counts for where the paint reaches: {e:?}");
    }

    #[test]
    fn a_click_sends_out_a_ring() {
        let n = Neon::default();
        let body = arrow(28.0, (60.0, 60.0));
        let mut early = Sheet::new(160, 160);
        paint(&mut early, &shot(&body, &[], Some(0.5)), &n);
        let r = 28.0 * (0.22 + 1.25 * (1.0 - 0.5f32.powi(3)));
        assert!(early.alpha((60.0 - r) as usize, 60) > 0.4, "the ring is there");
        let mut late = Sheet::new(160, 160);
        paint(&mut late, &shot(&body, &[], Some(0.99)), &n);
        assert!(late.alpha((60.0 - r) as usize, 60) < early.alpha((60.0 - r) as usize, 60));
    }

    #[test]
    fn labels_stay_on_the_screen() {
        let free = [0.0, 0.0, 1920.0, 1080.0];
        let r = beside((100.0, 100.0), 20.0, (120.0, 26.0), free);
        assert!(r[0] > 100.0 && r[1] > 100.0, "below right: {r:?}");
        let r = beside((1900.0, 1070.0), 20.0, (120.0, 26.0), free);
        assert!(r[2] <= 1900.0 && r[3] <= 1070.0, "above left at the corner: {r:?}");
        let mut sh = Sheet::new(200, 60);
        let words = label(&mut sh, [10.0, 10.0, 150.0, 38.0], CYAN, 1.0, 1.0);
        assert!(words[0] > 20.0 && words[2] < 150.0);
        assert!(sh.alpha(80, 24) > 0.99, "the plate is solid where the words are");
    }
}
