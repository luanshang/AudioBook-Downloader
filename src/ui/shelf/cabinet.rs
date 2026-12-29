use super::*;
use cpui::{ColorStop, FillRule, GradientShape, Painter, Path, Rect, Response};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

// Orthographic camera: 28 degrees right of the front, 30 degrees above it.
// x runs along the shelf, d toward its back and z upward.
const C: f32 = 0.8829476;
const S: f32 = 0.46947156;
const Z: f32 = 0.8660254;
type Pt = (f32, f32);
fn project(x: f32, d: f32, z: f32) -> Pt {
    (C * x + S * d, 0.5 * (S * x - C * d) - Z * z)
}
#[derive(Clone, Copy)]
struct Camera {
    origin: Pt,
    k: f32,
}
impl Camera {
    fn at(self, x: f32, d: f32, z: f32) -> Pt {
        let (u, v) = project(x, d, z);
        (self.origin.0 + self.k * u, self.origin.1 + self.k * v)
    }
}
fn polygon(p: &mut Painter, points: [Pt; 4], color: Color) {
    let mut path = Path::new();
    path.move_to(points[0].0, points[0].1);
    for (x, y) in &points[1..] {
        path.line_to(*x, *y);
    }
    path.close();
    p.fill_path(&path, FillRule::NonZero, color);
}
#[derive(Clone, Copy)]
struct Finish {
    top: Color,
    front: Color,
    side: Color,
    edge: Color,
}
impl Finish {
    fn new(dark: bool) -> Self {
        let [top, front, side, edge] = if dark {
            [0xa36e4b, 0x78482d, 0x50301f, 0xe9ba84]
        } else {
            [0xe9c598, 0xc99460, 0xa96f42, 0xffe3b1]
        };
        Self {
            top: Color::hex(top),
            front: Color::hex(front),
            side: Color::hex(side),
            edge: Color::hex(edge),
        }
    }
}
// Grain follows each board's local long axis, including the cabinet uprights.
fn timber(p: &mut Painter, o: Pt, end: Pt, across: Pt, seed: f32) {
    let u = (end.0 - o.0, end.1 - o.1);
    let v = (across.0 - o.0, across.1 - o.1);
    let length = v.0.hypot(v.1);
    let lines = (length / 2.6).clamp(3., 48.) as usize;
    for n in 0..lines {
        let f = n as f32 + 0.5;
        let phase = seed + f * 13.71 + (f * 8.67).sin();
        let t = (f + phase.sin() * 0.32) / lines as f32;
        let pt = |x: f32, bend: f32| {
            let y = (t + bend * t.min(1. - t).min(0.09)).clamp(0., 1.);
            (o.0 + u.0 * x + v.0 * y, o.1 + u.1 * x + v.1 * y)
        };
        let a = pt(0., 0.);
        let b = pt(0.27, 0.6 * (t * 17. + seed).sin() + 0.14 * phase.cos());
        let c = pt(0.71, 0.42 * (t * 24. + seed).cos());
        let d = pt(1., 0.);
        let mut path = Path::new();
        path.move_to(a.0, a.1)
            .cubic_to(b.0, b.1, c.0, c.1, d.0, d.1);
        let ink = if n % 3 == 1 {
            Color::hex(0xffdea1)
        } else {
            Color::hex(0x341809)
        };
        p.stroke_path(
            &path,
            cpui::StrokeStyle::new(0.56 + 0.95 * phase.cos().abs()),
            ink.alpha(0.047 + 0.068 * phase.sin().abs()),
        );
    }
}
fn slab(p: &mut Painter, cam: Camera, m: Finish, [x, d, z, w, l, h]: [f32; 6]) {
    let a = cam.at(x, d, z + h);
    let b = cam.at(x + w, d, z + h);
    let c = cam.at(x + w, d + l, z + h);
    let e = cam.at(x, d + l, z + h);
    let f = cam.at(x, d, z);
    let g = cam.at(x + w, d, z);
    let j = cam.at(x + w, d + l, z);
    polygon(p, [a, b, g, f], m.front);
    polygon(p, [b, c, j, g], m.side);
    polygon(p, [a, b, c, e], m.top);
    if w > 100. {
        timber(p, a, b, f, h * 0.2);
        if l > 20. {
            timber(p, a, b, e, w * 0.02);
        }
        p.line((a.0, a.1 + 1.), (b.0, b.1 + 1.), 1.3, m.edge.alpha(0.50));
        p.line(f, g, 1.4, Color::hex(0x351606).alpha(0.44));
    } else if h > 60. {
        timber(p, a, f, b, x);
        timber(p, b, g, c, x + 3.);
    }
    for (u, v) in [
        (a, b),
        (b, c),
        (c, e),
        (e, a),
        (a, f),
        (b, g),
        (c, j),
        (f, g),
        (g, j),
    ] {
        p.line(u, v, 0.8, m.edge.alpha(0.52));
    }
}

// Turned three-step feet. Both rims project as ellipses.
fn foot(p: &mut Painter, cam: Camera, m: Finish, x: f32, d: f32, board: f32) {
    for (base, length, radius) in [(36., 10., 8.), (12., 24., 10.), (0., 12., 12.)] {
        let (cx, cy) = cam.at(x, d, -board - base - length);
        let r = radius * cam.k;
        let top = cy - length * Z * cam.k;
        let mut profile = Path::new();
        profile
            .move_to(cx - r, top)
            .line_to(cx - r, cy)
            .cubic_to(cx - r, cy + r * 0.66, cx + r, cy + r * 0.66, cx + r, cy)
            .line_to(cx + r, top)
            .cubic_to(cx + r, top + r * 0.66, cx - r, top + r * 0.66, cx - r, top)
            .close();
        let stops = [
            ColorStop::new(m.front, 0.),
            ColorStop::new(m.top, 0.32),
            ColorStop::new(m.side, 1.),
        ];
        p.fill_path_gradient(
            &profile,
            FillRule::NonZero,
            GradientShape::Linear(90.),
            &stops,
            Rect::new(cx - r, top, 2. * r, cy - top + r),
        );
        p.stroke_path(&profile, cpui::StrokeStyle::new(0.75), m.edge.alpha(0.7));
    }
}
fn contacts(
    p: &mut Painter,
    cam: Camera,
    z: f32,
    row: &[Volume],
    xs: &[f32],
    hover: &HashMap<usize, f32>,
    d: f32,
) {
    for (v, &x) in row.iter().zip(xs) {
        let travel = v.pull(hover.get(&v.i).copied().unwrap_or(0.));
        let front = (v.front(d) - travel).max(3.);
        let back = v.front(d) + v.d * v.pitch().1 - travel;
        let [_, _, r, l] = v.g.corners;
        for (extra, a) in [(8., 0.055), (4., 0.09), (1.5, 0.18)] {
            let left = x + l.0 - extra * 0.4;
            let right = x + r.0 + extra;
            let start = front - extra * 0.36;
            polygon(
                p,
                [
                    cam.at(left, start, z),
                    cam.at(right, start, z),
                    cam.at(right, back + extra, z),
                    cam.at(left, back + extra, z),
                ],
                Color::hex(0x101720).alpha(a),
            );
        }
    }
}
fn floor(
    p: &mut Painter,
    cam: Camera,
    m: Finish,
    w: f32,
    d: f32,
    clear: f32,
    board: f32,
    bottom: bool,
) {
    let ink = Color::hex(0x0c1723);
    if bottom {
        for j in 0..12 {
            let r = j as f32 * 1.6;
            polygon(
                p,
                [
                    cam.at(14. - r, 6. - r, -board - 46.),
                    cam.at(w - 8. + r, 6. - r, -board - 46.),
                    cam.at(w - 8. + r, d + r, -board - 46.),
                    cam.at(14. - r, d + r, -board - 46.),
                ],
                ink.alpha(0.010),
            );
        }
        for depth in [d - 16., 12.] {
            for x in [19., w - 19.] {
                foot(p, cam, m, x, depth, board);
            }
        }
    }
    let mut back = m;
    back.front = m.side;
    slab(p, cam, back, [7., d - 6., 0., w - 14., 6., clear]);
    for i in 0..9 {
        let base = clear - i as f32 * 6.;
        polygon(
            p,
            [
                cam.at(10., d - 6., base),
                cam.at(w - 10., d - 6., base),
                cam.at(w - 10., d - 6., clear),
                cam.at(10., d - 6., clear),
            ],
            ink.alpha(0.032),
        );
    }
    slab(p, cam, m, [0., 0., -board, w, d, board]);
    slab(p, cam, m, [0., 0., 0., 13., d, clear]);
    if bottom {
        for i in 0..(w / 46.) as usize {
            let x = 24. + 46. * i as f32;
            if x + 22. > w - 10. {
                break;
            }
            let q = |u, v| cam.at(x + u, 0., -board * v);
            polygon(
                p,
                [q(0., 0.22), q(21., 0.22), q(21., 0.78), q(0., 0.78)],
                m.side.alpha(0.72),
            );
            p.line(q(2., 0.72), q(19., 0.72), 0.8, m.edge);
        }
    }
}
fn cap(p: &mut Painter, cam: Camera, m: Finish, w: f32, d: f32, clear: f32, board: f32) {
    slab(p, cam, m, [-8., -5., clear, w + 16., d + 10., board]);
    let a = cam.at(0., 3., clear + board);
    let b = cam.at(w, 3., clear + board);
    let c = cam.at(w, d - 3., clear + board);
    let e = cam.at(0., d - 3., clear + board);
    for (u, v) in [(a, b), (b, c), (c, e), (e, a)] {
        p.line(u, v, 0.8, m.edge.alpha(0.48));
    }
    let z = clear + board;
    slab(p, cam, m, [22., 21., z, 74., 31., 2.]);
    for (i, length) in [47., 30., 54.].into_iter().enumerate() {
        let depth = 29. + i as f32 * 7.;
        p.line(
            cam.at(31., depth, z + 2.),
            cam.at(31. + length, depth, z + 2.),
            1.2,
            m.edge.alpha(0.7),
        );
    }
}

#[derive(Clone, Copy)]
struct Volume {
    i: usize,
    w: f32,
    h: f32,
    d: f32,
    lean: f32,
    flat: bool,
    display: bool,
    g: Binding,
}
impl Volume {
    fn read(s: &AppState, i: usize, grid: bool) -> Self {
        let b = &s.config.bookshelf[i];
        let cfg = &s.config.bookshelf_settings;
        let tall = b
            .custom_height
            .unwrap_or(cfg.book_height + (i * 37 % 19) as f32 - 9.)
            .clamp(110., 260.);
        let thick = b.custom_width.unwrap_or(cfg.spine_width).clamp(20., 76.);
        let wide = b
            .custom_cover_width
            .unwrap_or(cfg.cover_width)
            .clamp(84., 200.);
        let display = grid || b.pose == "display";
        let flat = !grid && b.pose == "flat";
        let (w, h, d) = if display {
            (wide, tall, thick * 0.64)
        } else if flat {
            (tall, thick, wide)
        } else {
            (thick, tall, wide)
        };
        let lean = if grid {
            0.
        } else {
            match b.pose.as_str() {
                "lean_left" => -0.18 * h,
                "lean_right" => 0.18 * h,
                _ => 0.,
            }
        };
        Self {
            i,
            w,
            h,
            d,
            lean,
            flat,
            display,
            g: Binding::new(w, h, lean),
        }
    }
    fn pitch(self) -> Pt {
        if self.display {
            18f32.to_radians().sin_cos()
        } else {
            (0., 1.)
        }
    }
    fn front(self, depth: f32) -> f32 {
        if !self.display {
            return 12.;
        }
        let (sn, cs) = self.pitch();
        depth - 6. - self.h * sn - self.d * cs
    }
    fn origin(self) -> Pt {
        if self.display {
            let (sn, cs) = self.pitch();
            return project(0., self.h * sn, self.h * cs + self.d * sn);
        }
        let a = self.g.corners[0];
        project(a.0, 0., self.g.height - a.1)
    }
    fn pull(self, t: f32) -> f32 {
        t * if self.display { 28. } else { self.d * 0.36 }
    }
}
struct Art {
    image: Bitmap,
    offset: Pt,
    size: Pt,
    _source: [Option<Bitmap>; 2],
}

fn sample(img: &Bitmap, u: f32, v: f32) -> [f32; 3] {
    let (w, h) = img.size();
    let x = (u * w as f32 - 0.5).clamp(0., (w - 1) as f32);
    let y = (v * h as f32 - 0.5).clamp(0., (h - 1) as f32);
    let (ix, iy) = (x as usize, y as usize);
    let (jx, jy) = ((ix + 1).min(w as usize - 1), (iy + 1).min(h as usize - 1));
    let raw = img.rgba();
    std::array::from_fn(|ch| {
        let row = |j| {
            let pix = |i: usize| raw[(j * w as usize + i) * 4 + ch] as f32;
            pix(ix) * (1. - x.fract()) + pix(jx) * x.fract()
        };
        row(iy) * (1. - y.fract()) + row(jy) * y.fract()
    })
}
fn rgb(x: u32) -> [f32; 3] {
    [(x >> 16) as f32, ((x >> 8) & 255) as f32, (x & 255) as f32]
}
fn jacket(art: Option<&Bitmap>, style: &str, u: f32, v: f32) -> [f32; 3] {
    if let Some(image) = art {
        return sample(image, u, v);
    }
    let (base, accent) = binding_colors(style);
    let edge = u.min(1. - u).min(v * 1.4).min((1. - v) * 1.4);
    let diamond = (u - 0.5).abs() + (v - 0.43).abs() * 1.4;
    if (edge - 0.065).abs() < 0.005 || (diamond - 0.13).abs() < 0.009 || diamond < 0.045 {
        rgb(0xbbae8c)
    } else if u < 0.05 || diamond < 0.11 {
        rgb(base)
    } else {
        rgb(accent)
    }
}
fn spine(face: &mut Face) -> Option<Bitmap> {
    // Keep glyphs and renderer resources warm across differently sized books.
    // Separate cover and narrow spine targets to avoid clearing a full cover per title.
    type Target = (cpui::Context, cpui::Offscreen);
    thread_local! {
        static TARGETS: std::cell::RefCell<[Option<Target>;2]> = Default::default();
    }
    TARGETS.with(|targets| {
        let mut targets = targets.borrow_mut();
        let slot = &mut targets[usize::from(face.display)];
        if slot.is_none() {
            let width = if face.display { 200. } else { 76. };
            *slot = Some((
                cpui::Context::new(cpui::Theme::dark()),
                cpui::Offscreen::new(width, 260., 2.).ok()?.with_threads(1),
            ));
        }
        let (ctx, buffer) = slot.as_mut()?;
        ctx.frame(buffer, face);
        let im = buffer.snapshot();
        let w = (face.w * 2.).round() as u32;
        let h = (face.h * 2.).round() as u32;
        let mut data = Vec::with_capacity((w * h * 4) as usize);
        for row in im.pixels.chunks_exact(im.width as usize).take(h as usize) {
            for &pixel in &row[..w as usize] {
                data.extend_from_slice(&[
                    (pixel >> 16) as u8,
                    (pixel >> 8) as u8,
                    pixel as u8,
                    255,
                ]);
            }
        }
        Bitmap::from_rgba(w, h, data)
    })
}

// Invert the two projected front axes. A ray entering the box meets the
// front, top or right plane at the largest of the three entry distances.
fn render(v: Volume, face: &mut Face, cover: Option<&Bitmap>, solid: bool) -> Option<Art> {
    let texture = spine(face)?;
    let (c, s) = (v.g.c, v.g.s);
    let (a, b) = project(c, 0., -s);
    let (sn, cs) = v.pitch();
    let (e, f) = project(-s, -sn, -c * cs);
    let (du, dv) = project(0., cs, -sn);
    let det = a * f - b * e;
    let local = |x: f32, y: f32| ((f * x - e * y) / det, (a * y - b * x) / det);
    let (ax, ay) = local(du, dv);
    let (ox, oy) = v.origin();
    let left = ox + (e * v.h).min(0.);
    let top = oy + dv * v.d;
    let width = a * v.w + e.abs() * v.h + du * v.d;
    let height = b * v.w + f * v.h - dv * v.d;
    let (nx, ny) = ((width * 2.).ceil() as usize, (height * 2.).ceil() as usize);
    let mut pixels = vec![0u8; nx * ny * 4];
    let r = if !solid {
        0.
    } else if v.display {
        1.7
    } else {
        4.2
    };
    for j in 0..ny {
        for i in 0..nx {
            let x = (i as f32 + 0.5) * width / nx as f32 + left - ox;
            let y = (j as f32 + 0.5) * height / ny as f32 + top - oy;
            let (u, t) = local(x, y);
            let side = (u - v.w) / ax;
            let upper = t / ay;
            let mut depth = 0f32.max(side).max(upper);
            let (dist, ratio, other) = if v.flat {
                (-t, -ay, side)
            } else {
                (u - v.w, ax, upper)
            };
            let mut turn = 0.;
            // Exact ray intersection with the circular binding between the two planes.
            if r > 0. && dist > -r && dist < ratio * r {
                let q = (dist + r) / r - ratio;
                let theta = (q / (1. + ratio * ratio).sqrt()).clamp(-1., 1.).asin() + ratio.atan();
                let hit = r * (1. - theta.cos());
                if other <= hit {
                    depth = hit;
                    turn = theta / std::f32::consts::FRAC_PI_2;
                }
            }
            let local_x = u - ax * depth;
            let local_y = t - ay * depth;
            if local_x < 0. || local_y > v.h || depth > v.d {
                continue;
            }
            let (x, y, z) = (
                (local_x / v.w).clamp(0., 1.),
                (local_y / v.h).clamp(0., 1.),
                depth / v.d,
            );
            let front = || {
                if v.flat {
                    sample(&texture, 1. - y, x)
                } else {
                    sample(&texture, x, y)
                }
            };
            let art = || {
                if v.flat {
                    jacket(cover, &face.style, z, x)
                } else {
                    jacket(cover, &face.style, z, y)
                }
            };
            let paper = |across: f32| {
                let margin = across.min(1. - across);
                let grain = if margin < 0.046 || z > 0.978 {
                    0.61
                } else if (across * 8.).fract() < 0.11 {
                    0.91
                } else {
                    1.
                };
                [233. * grain, 235. * grain, 237. * grain]
            };
            let (color, light) = if turn > 0. {
                let one = front();
                let two = if v.display { paper(z) } else { art() };
                let blend = turn * turn * (3. - 2. * turn);
                (
                    std::array::from_fn(|k| one[k] + (two[k] - one[k]) * blend),
                    1. + 0.12 * (turn * std::f32::consts::PI).sin() - 0.15 * turn,
                )
            } else if depth == 0. {
                if v.display {
                    (front(), 1.05 - y * 0.09)
                } else {
                    let across = if v.flat { 1. - y } else { x };
                    let edge = across.min(1. - across);
                    let joint = (1. - (edge - 0.1).abs() * 25.).max(0.);
                    let grain = ((i * 17 + j * 31 + i * j) % 19) as f32 * 0.0016;
                    (
                        front(),
                        1.065 - 0.68 * (across - 0.39).powi(2) - joint * 0.085 - grain,
                    )
                }
            } else if upper >= side {
                (
                    if v.flat {
                        art()
                    } else if v.display {
                        paper(z)
                    } else {
                        paper(x)
                    },
                    1.02 - 0.07 * z,
                )
            } else {
                (
                    if v.flat {
                        paper(y)
                    } else if v.display {
                        paper(z)
                    } else {
                        art()
                    },
                    0.87 - 0.12 * z - 0.06 * y,
                )
            };
            let k = (j * nx + i) * 4;
            for ch in 0..3 {
                pixels[k + ch] = (color[ch] * light) as u8;
            }
            pixels[k + 3] = 255;
        }
    }
    Some(Art {
        image: Bitmap::from_rgba(nx as u32, ny as u32, pixels)?,
        offset: (left, top),
        size: (width, height),
        _source: [face.img.clone(), cover.cloned()],
    })
}
#[derive(Clone)]
struct Design {
    id: String,
    face: Face,
    cover: Option<Bitmap>,
    solid: bool,
}
fn design(s: &AppState, v: Volume) -> Design {
    let b = &s.config.bookshelf[v.i];
    let cfg = &s.config.bookshelf_settings;
    let key = cover_cache_key(&b.platform, &b.album_id);
    let cover = s.book_covers.get(&key);
    let custom = s.book_spine_images.get(&key);
    let style = resolve_spine_style(
        b,
        cfg.cover_spine_pattern,
        cover.is_some(),
        custom.is_some(),
    );
    let img = if v.display {
        cover
    } else {
        match style {
            "custom_image" => custom.or(cover),
            "cover" | "jacket" => cover,
            _ => None,
        }
    };
    let solid = cfg.cover_style != "flat";
    let id = format!(
        "{:?}",
        (
            (v.w, v.h, v.d, v.lean, v.flat, v.display),
            style,
            &b.title,
            cfg.hide_title_meta,
            solid,
            img.map(|i| i.rgba().as_ptr()),
            cover.map(|i| i.rgba().as_ptr())
        )
    );
    let face = Face {
        w: if v.flat { v.h } else { v.w },
        h: if v.flat { v.w } else { v.h },
        style: style.into(),
        title: b.title.clone(),
        img: img.cloned(),
        hide: cfg.hide_title_meta,
        display: v.display,
    };
    Design {
        id,
        face,
        cover: cover.cloned(),
        solid,
    }
}
fn artwork(design: &Design, v: Volume) -> Option<Arc<Art>> {
    let id = &design.id;
    type Cache = (u64, HashMap<String, (Arc<Art>, u64)>);
    // A pre-rendered tier and its interactive version share the same book images.
    // Hold the lock only for lookup and insertion, never during rasterization.
    static CACHE: LazyLock<Mutex<Cache>> = LazyLock::new(Default::default);
    let found = {
        let mut c = CACHE.lock().unwrap_or_else(|e| e.into_inner());
        c.0 += 1;
        let now = c.0;
        c.1.get_mut(id).map(|(art, stamp)| {
            *stamp = now;
            art.clone()
        })
    };
    if found.is_some() {
        return found;
    }
    let art = Arc::new(render(
        v,
        &mut design.face.clone(),
        design.cover.as_ref(),
        design.solid,
    )?);
    {
        let mut c = CACHE.lock().unwrap_or_else(|e| e.into_inner());
        let stamp = c.0;
        if c.1.len() >= 160
            && let Some(old) =
                c.1.iter()
                    .min_by_key(|(_, entry)| entry.1)
                    .map(|(k, _)| k.clone())
        {
            c.1.remove(&old);
        }
        c.1.insert(id.clone(), (art.clone(), stamp));
    }
    Some(art)
}
fn place(row: &mut [Volume], width: f32, upper: bool) -> Vec<f32> {
    if row.is_empty() {
        return vec![];
    }
    let last = row.len() - 1;
    for idx in [0, last] {
        let v = &mut row[idx];
        if (idx == 0 && v.lean < 0.) || (idx == last && v.lean > 0.) {
            v.lean = 0.;
            v.g = Binding::new(v.w, v.h, 0.);
        }
    }
    let mut xs = vec![0.];
    let mut gaps = 0;
    for pair in row.windows(2) {
        let a = pair[0];
        let b = pair[1];
        xs.push(xs.last().unwrap() + a.g.advance(b.g));
        if a.lean <= 0. && b.lean >= 0. {
            gaps += 1
        }
    }
    let span = xs[last] + row[last].g.width;
    let gap = ((width - 66. - span) / gaps.max(1) as f32).clamp(0., if upper { 14. } else { 88. });
    let mut x = (width - span - gap * gaps as f32) * 0.5;
    for (j, pos) in xs.iter_mut().enumerate() {
        if j > 0 && row[j - 1].lean <= 0. && row[j].lean >= 0. {
            x += gap
        }
        *pos += x;
    }
    xs
}

fn hit(
    ui: &mut Ui,
    s: &mut AppState,
    i: usize,
    rect: [f32; 4],
    action: &mut impl FnMut(&mut Ui, &mut AppState, usize, Response),
) {
    let [x, y, w, h] = rect;
    let (_, response) = ui
        .stack()
        .absolute()
        .left(x)
        .top(y)
        .w(w)
        .h(h)
        .children_with_response(|_| {});
    action(ui, s, i, response);
}
fn grid(
    ui: &mut Ui,
    s: &mut AppState,
    ids: &[usize],
    width: f32,
    action: &mut impl FnMut(&mut Ui, &mut AppState, usize, Response),
) {
    let mut lines: Vec<Vec<Volume>> = vec![vec![]];
    let mut used = 0.;
    for &i in ids {
        let v = Volume::read(s, i, true);
        if used > 0. && used + v.w > width {
            lines.push(vec![]);
            used = 0.;
        }
        lines.last_mut().unwrap().push(v);
        used += v.w + 16.;
    }
    for line in lines {
        ui.row().w_fill().gap(16).items_end().children(|ui| {
            for v in line {
                let b = &s.config.bookshelf[v.i];
                let cover = s
                    .book_covers
                    .get(&cover_cache_key(&b.platform, &b.album_id));
                let (_, response) = ui.stack().w(v.w).h(v.h).children_with_response(|ui| {
                    book_face(
                        ui,
                        v.w,
                        v.h,
                        "cover",
                        cover,
                        &b.title,
                        true,
                        s.config.bookshelf_settings.hide_title_meta,
                    );
                });
                action(ui, s, v.i, response);
            }
        });
    }
}
// Cache the stationary wood separately so pulling a book only moves its
// bitmap and contact shadow. The side and bookends still occlude the books.
#[derive(Clone, Copy)]
struct Backdrop {
    cam: Camera,
    size: Pt,
    width: f32,
    depth: f32,
    clear: f32,
    board: f32,
    dark: bool,
    bottom: bool,
}
impl cpui::App for Backdrop {
    fn ui(&mut self, ui: &mut Ui) {
        let m = Finish::new(self.dark);
        ui.canvas(self.size.0, self.size.1)
            .pointer_events_none()
            .paint(|p| {
                if self.clear == 0. {
                    cap(
                        p,
                        self.cam,
                        m,
                        self.width,
                        self.depth,
                        -self.board,
                        self.board,
                    );
                } else {
                    floor(
                        p,
                        self.cam,
                        m,
                        self.width,
                        self.depth,
                        self.clear,
                        self.board,
                        self.bottom,
                    );
                }
            });
    }
}
impl Backdrop {
    fn draw(mut self, ui: &mut Ui) {
        type Entry = ([i32; 10], Bitmap);
        thread_local! {static WOOD:std::cell::RefCell<std::collections::VecDeque<Entry>>=Default::default();}
        let key = [
            self.size.0,
            self.size.1,
            self.cam.k * 100.,
            self.cam.origin.1,
            self.width,
            self.depth,
            self.clear,
            self.board,
            self.dark as u8 as f32,
            self.bottom as u8 as f32,
        ]
        .map(|n| (n * 32.).round() as i32);
        let image = WOOD.with(|wood| {
            let mut cache = wood.borrow_mut();
            if let Some(i) = cache.iter().position(|(k, _)| *k == key) {
                let entry = cache.remove(i)?;
                let bitmap = entry.1.clone();
                cache.push_front(entry);
                return Some(bitmap);
            }
            let mut buf = cpui::Offscreen::new_transparent(self.size.0, self.size.1, 1.25)
                .ok()?
                .with_threads(1);
            cpui::Context::new(cpui::Theme::dark()).frame(&mut buf, &mut self);
            let bitmap = snapshot(&buf)?;
            cache.push_front((key, bitmap.clone()));
            cache.truncate(12);
            Some(bitmap)
        });
        if let Some(bitmap) = image {
            ui.image(&bitmap).w(self.size.0).h(self.size.1);
        } else {
            cpui::App::ui(&mut self, ui);
        }
    }
}

fn stand(ui: &mut Ui, cam: Camera, size: Pt, m: Finish, x: f32, z: f32, d: f32, right: bool) {
    ui.stack()
        .absolute()
        .left(0)
        .top(0)
        .w(size.0)
        .h(size.1)
        .children(|ui| {
            ui.canvas(size.0, size.1).pointer_events_none().paint(|p| {
                slab(
                    p,
                    cam,
                    m,
                    [x + if right { 0. } else { -32. }, 16., z, 39., d - 40., 7.],
                );
                slab(p, cam, m, [x, 14., z, 7., d - 34., 111.]);
            });
        });
}

fn smooth(x: f32) -> f32 {
    let u = x.clamp(0., 1.);
    u * u * (3. - 2. * u)
}

// Fade the tier itself, so wallpaper and translucent panels show through unchanged.
fn fade_top(image: Bitmap, y: f32, height: f32, band: f32) -> Bitmap {
    if y >= band || y + height <= 0. || height <= 0. {
        return image;
    }
    let (w, h) = image.size();
    let step = height / h as f32;
    // Write into the final bitmap allocation; reuse it while the viewport rests.
    type Fade = (Bitmap, [u32; 3], Bitmap);
    thread_local! {static RECENT:std::cell::RefCell<std::collections::VecDeque<Fade>>=Default::default();}
    let key = [y.to_bits(), height.to_bits(), band.to_bits()];
    if let Some(hit) = RECENT.with(|recent| {
        recent
            .borrow()
            .iter()
            .find(|(src, k, _)| *k == key && src.rgba().as_ptr() == image.rgba().as_ptr())
            .map(|(_, _, out)| out.clone())
    }) {
        return hit;
    }
    let mut data = Arc::<[u8]>::from(image.rgba());
    let pixels = Arc::get_mut(&mut data).expect("fresh pixel buffer");
    for (i, row) in pixels.chunks_exact_mut(4 * w as usize).enumerate() {
        let distance = y + (i as f32 + 0.5) * step;
        if distance >= band {
            break;
        }
        if distance < 0. {
            row.fill(0);
            continue;
        }
        let alpha = (smooth(distance / band) * 255.).round() as u16;
        for a in row[3..].iter_mut().step_by(4) {
            *a = ((*a as u16 * alpha + 127) / 255) as u8;
        }
    }
    let Some(output) = Bitmap::from_rgba(w, h, data) else {
        return image;
    };
    RECENT.with(|recent| {
        let mut recent = recent.borrow_mut();
        recent.push_front((image, key, output.clone()));
        recent.truncate(3);
    });
    output
}

pub(super) fn bottom_edge(ui: &mut Ui) {
    let theme = ui.theme();
    let tint = theme
        .surface
        .mix(theme.background, if theme.is_dark() { 0.04 } else { 0.15 });
    ui.canvas(cpui::Sizing::FILL, cpui::Sizing::FILL)
        .pointer_events_none()
        .paint(|p| {
            let (w, h) = p.size();
            if w < 20. || h < 40. {
                return;
            }
            let band = (h * 0.092).clamp(24., 60.);
            let stops =
                [0., 0.2, 0.4, 0.6, 0.8, 1.].map(|t| ColorStop::new(tint.alpha(1. - smooth(t)), t));
            p.fill_gradient(
                Rect::new(0., h - band, w - 12., band),
                0.,
                GradientShape::Linear(0.),
                &stops,
            );
        });
}

fn snapshot(buf: &cpui::Offscreen) -> Option<Bitmap> {
    let im = buf.snapshot();
    let mut data = Vec::with_capacity(im.pixels.len() * 4);
    for &pixel in &im.pixels {
        let [b, g, r, a] = pixel.to_le_bytes();
        if a == 0 || a == 255 {
            data.extend_from_slice(&[r, g, b, a]);
        } else {
            let channel = |c: u8| ((c as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8;
            data.extend_from_slice(&[channel(r), channel(g), channel(b), a]);
        }
    }
    let bitmap = Bitmap::from_rgba(im.width, im.height, data)?;
    Some(bitmap)
}

#[derive(Clone)]
struct Tier {
    hover: HashMap<usize, f32>,
    scale: f32,
    backdrop: Backdrop,
    row: Vec<Volume>,
    xs: Vec<f32>,
    designs: Vec<Design>,
}
impl Tier {
    // Use the same local pixel grid on the worker and UI threads. Switching
    // between window coordinates and tier coordinates rounds all books differently.
    fn rasterize(&mut self) -> Option<Bitmap> {
        type Surface = ((u32, u32, u32), cpui::Context, cpui::Offscreen);
        thread_local! {
            static SURFACES: std::cell::RefCell<std::collections::VecDeque<Surface>> = Default::default();
        }
        let (w, h) = self.backdrop.size;
        let key = (w.to_bits(), h.to_bits(), self.scale.to_bits());
        SURFACES.with(|surfaces| {
            let mut surfaces = surfaces.borrow_mut();
            let mut surface = if let Some(i) = surfaces.iter().position(|s| s.0 == key) {
                surfaces.remove(i)?
            } else {
                let buf = cpui::Offscreen::new_transparent(w, h, self.scale)
                    .ok()?
                    .with_threads(1);
                (key, cpui::Context::new(cpui::Theme::dark()), buf)
            };
            surface.1.frame(&mut surface.2, self);
            let image = snapshot(&surface.2);
            surfaces.push_front(surface);
            surfaces.truncate(2);
            image
        })
    }
    fn draw_tier(&self, ui: &mut Ui, hover: &HashMap<usize, f32>) {
        let Backdrop {
            cam,
            size: local_size,
            width,
            depth: d,
            clear,
            board,
            dark,
            ..
        } = self.backdrop;
        let m = Finish::new(dark);
        let crown = clear == 0.;
        let row = &self.row;
        let xs = &self.xs;
        let z = 0.;
        let k = cam.k;
        self.backdrop.draw(ui);
        ui.stack()
            .absolute()
            .left(0)
            .top(0)
            .w(local_size.0)
            .h(local_size.1)
            .children(|ui| {
                ui.canvas(local_size.0, local_size.1)
                    .pointer_events_none()
                    .paint(|p| {
                        if crown {
                            for (v, &x) in row.iter().zip(xs) {
                                if v.display {
                                    slab(p, cam, m, [x, d - 6., 0., v.w, 6., v.h * v.pitch().1]);
                                }
                            }
                        }
                        contacts(p, cam, z, row, xs, hover, d);
                    });
            });
        if crown {
            stand(ui, cam, local_size, m, xs[0] - 8., z, d, false);
        }
        for (j, &v) in row.iter().enumerate() {
            let x = xs[j];
            let t = hover.get(&v.i).copied().unwrap_or(0.).clamp(0., 1.);
            let base = cam.at(x, v.front(d) - v.pull(t), z);
            if let Some(art) = artwork(&self.designs[j], v) {
                let left = base.0 + art.offset.0 * k;
                let visible = if crown {
                    art.size.0 * k
                } else {
                    (cam.at(width - 8., 0., 0.).0 - left).clamp(0., art.size.0 * k)
                };
                ui.stack()
                    .absolute()
                    .left(left)
                    .top(base.1 + art.offset.1 * k)
                    .w(visible)
                    .overflow_hidden()
                    .h(art.size.1 * k)
                    .children(|ui| {
                        ui.image(&art.image).w(art.size.0 * k).h(art.size.1 * k);
                    });
            }
        }
        if crown {
            let last = row.len() - 1;
            stand(
                ui,
                cam,
                local_size,
                m,
                xs[last] + row[last].g.width + 1.,
                z,
                d,
                true,
            );
        } else {
            ui.stack()
                .absolute()
                .left(0)
                .top(0)
                .w(local_size.0)
                .h(local_size.1)
                .children(|ui| {
                    ui.canvas(local_size.0, local_size.1)
                        .pointer_events_none()
                        .paint(|p| {
                            slab(p, cam, m, [width - 13., 0., -board, 13., d, clear + board])
                        });
                });
        }
    }
    fn key(&self) -> String {
        let b = self.backdrop;
        format!(
            "{:?}",
            (
                (
                    self.scale,
                    b.size,
                    b.cam.origin,
                    b.cam.k,
                    b.width,
                    b.depth,
                    b.clear,
                    b.board,
                    b.dark,
                    b.bottom
                ),
                self.designs.iter().map(|d| &d.id).collect::<Vec<_>>()
            )
        )
    }
}
impl cpui::App for Tier {
    fn ui(&mut self, ui: &mut Ui) {
        ui.stack()
            .fill()
            .children(|ui| self.draw_tier(ui, &self.hover));
    }
}

// Keep source images alive as long as their addresses form part of the cache key.
type Layer = (String, Tier, Option<Bitmap>);
struct Layers {
    send: std::sync::mpsc::SyncSender<(String, Tier)>,
    recv: std::sync::mpsc::Receiver<Layer>,
    pending: std::collections::HashSet<String>,
    ready: std::collections::VecDeque<Layer>,
}
thread_local! {static TIERS:std::cell::RefCell<Layers>=std::cell::RefCell::new(Layers::new());}
impl Layers {
    fn new() -> Self {
        let (send, jobs) = std::sync::mpsc::sync_channel::<(String, Tier)>(8);
        let (done, recv) = std::sync::mpsc::channel();
        let _ = std::thread::Builder::new()
            .name("bookshelf".into())
            .spawn(move || {
                for (key, mut tier) in jobs {
                    let image = tier.rasterize();
                    if done.send((key, tier, image)).is_err() {
                        break;
                    }
                }
            });
        Self {
            send,
            recv,
            pending: Default::default(),
            ready: Default::default(),
        }
    }
    fn request(&mut self, tier: &Tier) -> Option<Bitmap> {
        while let Ok(entry) = self.recv.try_recv() {
            self.pending.remove(&entry.0);
            self.ready.push_front(entry);
            self.ready.truncate(16);
        }
        let key = tier.key();
        if let Some(i) = self.ready.iter().position(|e| e.0 == key) {
            let entry = self.ready.remove(i)?;
            let image = entry.2.clone();
            self.ready.push_front(entry);
            return image;
        }
        if !self.pending.contains(&key) && self.send.try_send((key.clone(), tier.clone())).is_ok() {
            self.pending.insert(key);
        }
        None
    }
}

pub(super) fn show(
    ui: &mut Ui,
    s: &mut AppState,
    ids: &[usize],
    w: f32,
    h: f32,
    grid_mode: bool,
    viewport: Rect,
    mut action: impl FnMut(&mut Ui, &mut AppState, usize, Response),
) {
    let available = (w - 336.).max(300.);
    if grid_mode {
        return grid(ui, s, ids, available, &mut action);
    }
    let board = if s.config.bookshelf_settings.shelf_style == "flat" {
        14.
    } else {
        20.
    };
    let width = (available * 0.8).clamp(520., 624.);
    if ids.is_empty() {
        return;
    }
    let mut levels = pack(ids.iter().map(|&i| Volume::read(s, i, false)), width);
    let d = levels.iter().flatten().map(|v| v.d).fold(120., f32::max) + 34.;
    let high = levels[0].iter().map(|v| v.g.height).fold(115., f32::max);
    let mut baseline = 22. + high * Z + d * C * 0.5;
    let mut shelves = vec![(baseline, 0.)];
    for row in &levels[1..] {
        let clear = row.iter().map(|v| v.g.height).fold(110., f32::max) + 29.;
        baseline += (clear + board) * Z;
        shelves.push((baseline, clear));
    }
    // Keep the same zoom for a thousand books as for three filled tiers.
    let span = width * C + d * S + 76.;
    let tail = width * S * 0.5 + 50. * Z + 40.;
    let fit = shelves[shelves.len().min(3) - 1].0 + tail;
    let min_zoom = if shelves.len() <= 3 { 0.59 } else { 0.87 };
    let k = ((h - 153.) / fit)
        .clamp(min_zoom, 1.32)
        .min(available / span);
    let size = (span * k, (baseline + tail) * k);
    ui.row().w_fill().justify_center().children(|ui| {
        ui.stack().w(size.0).h(size.1).children(|ui| {
            let (_, marker) = ui
                .stack()
                .absolute()
                .left(0)
                .top(0)
                .w(1)
                .h(1)
                .children_with_response(|_| {});
            let rect = marker.rect();
            let mut targets = Vec::new();
            let last_level = levels.len() - 1;
            let offset = if rect.h > 0. { rect.y } else { 0. };
            // Binary search the cumulative shelf heights. Overscan one shelf on either side.
            let first =
                shelves.partition_point(|&(base, _)| base * k + offset + tail * k < -80. * k);
            let end = shelves.partition_point(|&(base, _)| {
                base * k + offset < h + (260. * Z + d * C * 0.5 + 120.) * k
            });
            let now = ui.elapsed();
            let until = match s.shelf_scroll {
                Some((prev, _)) if (prev - offset).abs() > 0.25 => {
                    now + std::time::Duration::from_millis(85)
                }
                Some((_, until)) => until,
                None => now,
            };
            s.shelf_scroll = Some((offset, until));
            if until > now {
                ui.request_repaint_after(until - now);
            }
            // Submit visible layers first, then warm two layers in both directions.
            for level in (first..end)
                .rev()
                .chain(end..(end + 2).min(levels.len()))
                .chain((first.saturating_sub(2)..first).rev())
            {
                let (base_y, clear) = shelves[level];
                let top = if level == 0 {
                    0.
                } else {
                    shelves[level - 1].0 - d * C * 0.5 - 12.
                };
                let local_size = (span * k, (base_y - top + tail) * k);
                let cam = Camera {
                    origin: (38. * k, (base_y - top) * k),
                    k,
                };
                let row = &mut levels[level];
                let xs = place(row, width, level == 0);
                let z = 0.;
                let backdrop = Backdrop {
                    cam,
                    size: local_size,
                    width,
                    depth: d,
                    clear,
                    board,
                    dark: ui.theme().is_dark(),
                    bottom: level == last_level,
                };
                let designs = row.iter().map(|&v| design(s, v)).collect::<Vec<_>>();
                let mut tier = Tier {
                    hover: HashMap::new(),
                    scale: ui.scale_factor().clamp(1., 1.5),
                    backdrop,
                    row: row.clone(),
                    xs,
                    designs,
                };
                let screen_y = offset + top * k - viewport.y;
                let band = (viewport.h * 0.105).clamp(30., 72.);
                let at_top = viewport.h > 0. && screen_y < band && screen_y + local_size.1 > 0.;
                let cached = size.1 > h - 153. || at_top;
                let image = if cached {
                    TIERS.with(|cache| cache.borrow_mut().request(&tier))
                } else {
                    None
                };
                if level < first || level >= end {
                    continue;
                }
                let xs = &tier.xs;
                let active =
                    until <= now && row.iter().any(|v| s.bookshelf_hover_t.contains_key(&v.i));
                for (j, &v) in row.iter().enumerate() {
                    let x = xs[j];
                    let anchor = cam.at(x, v.front(d), z);
                    let slot = xs
                        .get(j + 1)
                        .map_or(v.g.width + v.d * S / C, |next| *next - x);
                    let h = (v.g.height * Z + v.d * C * 0.32) * k;
                    targets.push((
                        v.i,
                        [
                            anchor.0,
                            top * k + anchor.1 - h + v.w * S * 0.2 * k,
                            slot * C * k,
                            h,
                        ],
                    ));
                }

                ui.key(("tier", level), |ui| {
                    ui.stack()
                        .absolute()
                        .left(0)
                        .top(top * k)
                        .w(local_size.0)
                        .h(local_size.1)
                        .children(|ui| {
                            let image = if cached && (active || image.is_none()) {
                                tier.hover.clone_from(&s.bookshelf_hover_t);
                                tier.rasterize()
                            } else {
                                image
                            };
                            if let Some(image) = image {
                                let image = if at_top {
                                    fade_top(image, screen_y, local_size.1, band)
                                } else {
                                    image
                                };
                                ui.image(&image).w(local_size.0).h(local_size.1);
                            } else {
                                tier.draw_tier(ui, &s.bookshelf_hover_t);
                            }
                        })
                });
            }
            for (i, area) in targets {
                ui.key(("book", i), |ui| hit(ui, s, i, area, &mut action));
            }
        });
    });
}

// Reserve the tabletop for a compact display. Below it add a continuous run of
// shelves, including the space required by inclined and face-out volumes.
fn pack(books: impl ExactSizeIterator<Item = Volume>, width: f32) -> Vec<Vec<Volume>> {
    let top = ((books.len() as f32 * 0.41).round() as usize).clamp(1, 6);
    let mut rows = vec![Vec::new()];
    let mut used = 0.;
    for v in books {
        let first = rows.len() == 1;
        let limit = width - if first { 156. } else { 62. };
        let next = used + v.g.width + 3.;
        if !rows.last().unwrap().is_empty() && ((first && rows[0].len() >= top) || next > limit) {
            rows.push(Vec::new());
            used = 0.;
        }
        used += v.g.width + 3.;
        rows.last_mut().unwrap().push(v);
    }
    // Let a small collection use both interior shelves without a lone book on either.
    if rows.len() == 2 && rows[1].len() >= 6 {
        let mid = rows[1].len().div_ceil(2);
        let rest = rows[1].split_off(mid);
        rows.push(rest);
    }
    if rows.len() == 1 {
        rows.push(Vec::new());
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    fn book(flat: bool, display: bool, lean: f32) -> Volume {
        let (w, h, d) = if flat {
            (170., 36., 124.)
        } else if display {
            (124., 170., 23.)
        } else {
            (36., 170., 124.)
        };
        Volume {
            i: 0,
            w,
            h,
            d,
            lean,
            flat,
            display,
            g: Binding::new(w, h, lean),
        }
    }
    #[test]
    fn adaptive_shelves_preserve_order_and_clearance() {
        for n in [1, 10, 30, 1000, 10000] {
            let rows = pack(
                (0..n).map(|i| {
                    let mut b = book(
                        i % 19 == 12,
                        i % 13 == 7,
                        if i % 9 == 1 { -20. } else { 0. },
                    );
                    b.i = i;
                    b
                }),
                624.,
            );
            if n >= 10 {
                assert!(rows.len() >= 3);
            }
            assert!(rows.iter().flatten().map(|v| v.i).eq(0..n));
            for (i, row) in rows.iter().enumerate() {
                let used = row.iter().map(|v| v.g.width).sum::<f32>();
                assert!(used <= 624. - if i == 0 { 156. } else { 62. });
            }
        }
    }
    #[test]
    fn top_edge_preserves_background_and_book_color() {
        let input = Bitmap::from_rgba(1, 4, [21, 32, 43, 180].repeat(4)).unwrap();
        let output = fade_top(input, -0.5, 4., 2.);
        assert_eq!(
            output.rgba(),
            &[
                21, 32, 43, 0, 21, 32, 43, 90, 21, 32, 43, 180, 21, 32, 43, 180
            ]
        );
    }
    #[test]
    fn display_touches_back() {
        let v = book(false, true, 0.);
        let (sn, cs) = v.pitch();
        assert!((v.front(180.) + v.h * sn + v.d * cs - 174.).abs() < 0.001);
        assert_eq!(book(true, false, 0.).pitch(), (0., 1.));
        assert_eq!(smooth(0.5), 0.5);
    }
    #[test]
    fn reference_view_and_slide() {
        let (x, y) = project(1., 0., 0.);
        let (u, v) = project(0., 1., 0.);
        assert!((y / x - 0.266).abs() < 0.002 && (v / u + 0.94).abs() < 0.002);
        let b = book(false, false, 0.);
        let slide = project(0., -b.pull(1.), 0.);
        assert!(slide.0 < 0. && slide.1 > 0.);
        assert!(book(false, true, 0.).pull(1.) < b.pull(1.));
    }
    #[test]
    fn contact_is_retained_across_both_levels() {
        for upper in [false, true] {
            let mut row = [
                book(false, false, 0.),
                book(false, false, -30.),
                book(true, false, 0.),
            ];
            let xs = place(&mut row, 624., upper);
            assert!((xs[1] - xs[0] - row[0].g.advance(row[1].g)).abs() < 0.001);
            assert!(xs[2] + row[2].g.width < 624.);
        }
    }
    #[test]
    fn reused_spine_target_crops_and_refreshes_pixels() {
        let mut face = Face {
            w: 76.,
            h: 260.,
            style: "custom_image".into(),
            img: Bitmap::from_rgba(2, 2, [255, 0, 0, 255].repeat(4)),
            title: String::new(),
            display: false,
            hide: true,
        };
        let first = spine(&mut face).unwrap();
        assert_eq!(first.size(), (152, 520));
        face.w = 20.;
        face.h = 110.;
        face.img = Bitmap::from_rgba(2, 2, [0, 0, 255, 255].repeat(4));
        let second = spine(&mut face).unwrap();
        assert_eq!(second.size(), (40, 220));
        assert!(second.rgba().chunks_exact(4).all(|c| c[2] > c[0]));
    }

    #[test]
    fn mapped_planes_and_binding_are_populated() {
        let red = Bitmap::from_rgba(4, 4, [238, 18, 12, 255].repeat(16)).unwrap();
        for v in [
            book(false, false, 0.),
            book(false, false, -30.),
            book(true, false, 0.),
            book(false, true, 0.),
        ] {
            let mut face = Face {
                w: if v.flat { v.h } else { v.w },
                h: if v.flat { v.w } else { v.h },
                style: "bunko".into(),
                img: v.display.then_some(red.clone()),
                title: String::new(),
                display: v.display,
                hide: true,
            };
            let art = render(v, &mut face, Some(&red), true).unwrap();
            let pixels = art.image.rgba().chunks_exact(4);
            assert!(pixels.clone().filter(|p| p[0] > 145 && p[1] < 45).count() > 1200);
            assert!(pixels.clone().any(|p| p[3] == 0));
            assert!(pixels.clone().any(|p| p[0] > 160 && p[2] > 160));
        }
    }
}
