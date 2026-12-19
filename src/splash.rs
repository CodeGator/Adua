//! The splash screen: a street bard of Adua slings his lute up, strikes a chord, and the name
//! rises with the music.
//!
//! It is drawn entirely with egui's painter (no image files), so it scales to any window. It
//! has a window of its own, so the program's window can stay hidden until it is over. Call
//! [`Splash::show`] once per frame; while it returns `true` the program should draw nothing.
//! It ends by itself, or on a click or key press.

// Drawing sizes and colours are small numbers made from floats; nothing here can go wrong by
// rounding them.
#![allow(
    clippy::cast_possible_truncation,
    reason = "pixel sizes and colour channels from floats"
)]

use egui::{Align2, Color32, FontId, Pos2, Rect, Shape, Stroke, vec2};

/// The program's name, in the title.
const NAME: &str = "ADUA";
/// What the program is, under the title (drawn letter-spaced); leave it empty for none.
const TAGLINE: &str = "TOOLKIT FOR MUSICIANS";
/// A small joke under that, in the bard's voice; leave it empty for none.
const QUIP: &str = "Spare a coin for the bard?";

/// The size of the splash window, in points.
const WINDOW: [f32; 2] = [640.0, 380.0];

/// When (in seconds) he heaves the lute up.
const T_HEAVE: f64 = 1.1;
/// When (in seconds) he strikes the first chord.
const T_STRUM: f64 = 1.8;
/// How long the fade-out at the end lasts.
const FADE: f64 = 0.5;
/// When the whole splash is over.
const TOTAL: f64 = T_STRUM + 4.4 + FADE;

/// The splash screen's state.
#[derive(Debug, Default)]
pub(crate) struct Splash {
    start: Option<f64>,
    done: bool,
}

impl Splash {
    /// A splash that has not started yet; it starts at the first call to [`Splash::show`].
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// A splash that is already over: for tests and screenshot runs, which have none.
    pub(crate) fn skipped() -> Self {
        Self {
            start: None,
            done: true,
        }
    }

    /// Shows the splash in a small window of its own, centred on the monitor, while the
    /// program's window is hidden, and shows the program when it is over. Returns `true` while
    /// it is still showing.
    pub(crate) fn show(&mut self, ctx: &egui::Context) -> bool {
        if self.done {
            return false;
        }
        let now = ctx.input(|i| i.time);
        let start = *self.start.get_or_insert(now);
        let t = now - start;
        // The program's window is kept hidden (eframe shows it after its first frame whatever it
        // was built with).
        ctx.send_viewport_cmd_to(
            egui::ViewportId::ROOT,
            egui::ViewportCommand::Visible(false),
        );
        let size = vec2(WINDOW[0], WINDOW[1]);
        let mut builder = egui::ViewportBuilder::default()
            .with_title("Adua")
            .with_inner_size(size)
            .with_decorations(false)
            .with_resizable(false)
            .with_taskbar(false)
            .with_always_on_top();
        if let Some(monitor) = ctx.input(|i| i.viewport().monitor_size) {
            builder = builder.with_position(((monitor - size) * 0.5).to_pos2());
        }
        let mut skip = false;
        ctx.show_viewport_immediate(
            egui::ViewportId::from_hash_of("adua_splash"),
            builder,
            |ctx, _class| {
                skip = ctx.input(|i| {
                    i.pointer.any_click()
                        || i.events
                            .iter()
                            .any(|e| matches!(e, egui::Event::Key { pressed: true, .. }))
                });
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| {
                        let rect = ui.max_rect();
                        let mut painter = ui.painter_at(rect);
                        painter.set_opacity(1.0 - smooth((t - (TOTAL - FADE)) / FADE));
                        draw_scene(&painter, rect, t);
                    });
            },
        );
        if skip || t >= TOTAL {
            self.done = true;
            ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Focus);
            ctx.request_repaint();
            return false;
        }
        ctx.request_repaint();
        true
    }
}

// ---------------------------------------------------------------- helpers

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn lerp2(a: (f32, f32), b: (f32, f32), t: f32) -> (f32, f32) {
    (lerp(a.0, b.0, t), lerp(a.1, b.1, t))
}

fn smooth(x: f64) -> f32 {
    let x = x.clamp(0.0, 1.0) as f32;
    x * x * (3.0 - 2.0 * x)
}

/// A repeatable pseudo-random number in `0..=1`, so the city and the stars are the same every
/// time.
fn hash(i: u32) -> f32 {
    let mut x = i.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    x = ((x >> ((x >> 28) + 4)) ^ x).wrapping_mul(277_803_737);
    (((x >> 22) ^ x) as f32) / (u32::MAX as f32)
}

fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, (a.clamp(0.0, 1.0) * 255.0) as u8)
}

/// A thick line with round ends.
fn limb(p: &egui::Painter, a: Pos2, b: Pos2, w: f32, col: Color32) {
    p.line_segment([a, b], Stroke::new(w, col));
    p.circle_filled(a, w * 0.5, col);
    p.circle_filled(b, w * 0.5, col);
}

/// A soft glow on a line: brightest at `hot_x` on the row `y_hot`, fading sideways (over
/// `spread`) and towards the row `y_far`. A grid of plain triangles, like the sky.
fn glow_band(
    p: &egui::Painter,
    (hot_x, spread): (f32, f32),
    (y_hot, y_far): (f32, f32),
    (r, g, b): (u8, u8, u8),
    alpha: f32,
) {
    let across = [-1.0_f32, -0.6, -0.3, 0.0, 0.3, 0.6, 1.0];
    let weight = [0.0_f32, 0.35, 0.75, 1.0, 0.75, 0.35, 0.0];
    let rows = [(0.0_f32, 1.0_f32), (0.4, 0.5), (1.0, 0.0)];
    let mut mesh = egui::Mesh::default();
    for (along, fade) in rows {
        for (x, w) in across.iter().zip(weight) {
            let a = (alpha * w * fade).clamp(0.0, 1.0);
            let part = |c: u8| (f32::from(c) * a) as u8;
            mesh.colored_vertex(
                Pos2::new(hot_x + x * spread, lerp(y_hot, y_far, along)),
                Color32::from_rgba_premultiplied(part(r), part(g), part(b), (a * 255.0) as u8),
            );
        }
    }
    let cols = across.len() as u32;
    for row in 0..(rows.len() as u32 - 1) {
        for c in 0..cols - 1 {
            let i = row * cols + c;
            mesh.add_triangle(i, i + 1, i + cols);
            mesh.add_triangle(i + 1, i + cols + 1, i + cols);
        }
    }
    p.add(Shape::mesh(mesh));
}

/// The text with a space between its letters, and wider gaps between its words.
fn spaced(text: &str) -> String {
    text.split(' ')
        .map(|word| word.chars().map(String::from).collect::<Vec<_>>().join(" "))
        .collect::<Vec<_>>()
        .join("   ")
}

/// A musical note: an eighth note, or a pair joined by a beam.
fn note(p: &egui::Painter, at: Pos2, size: f32, col: Color32, pair: bool) {
    let stem_w = (size * 0.2).max(1.0);
    let head = |c: Pos2| {
        p.add(Shape::ellipse_filled(
            c,
            vec2(size * 0.62, size * 0.45),
            col,
        ))
    };
    let stem = |c: Pos2| {
        let from = c + vec2(size * 0.55, 0.0);
        let to = from + vec2(0.0, -size * 2.2);
        p.line_segment([from, to], Stroke::new(stem_w, col));
        to
    };
    head(at);
    let top = stem(at);
    if pair {
        let second = at + vec2(size * 1.7, -size * 0.35);
        head(second);
        let top2 = stem(second);
        p.line_segment([top, top2], Stroke::new(size * 0.45, col));
    } else {
        p.line_segment(
            [top, top + vec2(size * 0.85, size * 0.8)],
            Stroke::new(stem_w * 1.4, col),
        );
    }
}

// ------------------------------------------------------------------ scene

fn draw_scene(p: &egui::Painter, rect: Rect, t: f64) {
    let w = rect.width();
    let h = rect.height();
    let k = h / 460.0;
    let tf = t as f32;
    let ground_y = rect.min.y + h * 0.80;

    // Dusk sky: indigo overhead, rose and amber at the rooftops.
    let mut mesh = egui::Mesh::default();
    for (y, col) in [
        (rect.min.y, rgb(18, 16, 46)),
        (ground_y - h * 0.34, rgb(98, 52, 96)),
        (ground_y, rgb(236, 142, 98)),
    ] {
        mesh.colored_vertex(Pos2::new(rect.min.x, y), col);
        mesh.colored_vertex(Pos2::new(rect.max.x, y), col);
    }
    for row in 0..2u32 {
        let i = row * 2;
        mesh.add_triangle(i, i + 1, i + 2);
        mesh.add_triangle(i + 1, i + 3, i + 2);
    }
    p.add(Shape::mesh(mesh));

    // Stars, twinkling, and a pale moon.
    for i in 0..46u32 {
        let x = rect.min.x + w * hash(i * 3);
        let y = rect.min.y + (ground_y - rect.min.y) * 0.5 * hash(i * 3 + 1);
        let a = 0.25 + 0.6 * (0.5 + 0.5 * (tf * (1.0 + hash(i * 3 + 2)) + i as f32).sin());
        p.circle_filled(
            Pos2::new(x, y),
            (0.7 + hash(i * 3 + 2)) * k,
            rgba(255, 244, 224, a),
        );
    }
    let moon = Pos2::new(rect.min.x + w * 0.88, rect.min.y + h * 0.15);
    p.circle_filled(moon, 26.0 * k, rgba(255, 240, 210, 0.07));
    p.circle_filled(moon, 14.0 * k, rgb(246, 238, 214));

    // The city: a far skyline, the Agriont's tower, and a near one with lit windows.
    skyline(p, rect, ground_y, 0, 16, rgb(78, 50, 92), 0.20, tf);
    let tower_x = rect.min.x + w * 0.5;
    p.rect_filled(
        Rect::from_min_max(
            Pos2::new(tower_x - 11.0 * k, ground_y - h * 0.56),
            Pos2::new(tower_x + 11.0 * k, ground_y),
        ),
        0.0,
        rgb(58, 38, 76),
    );
    p.add(Shape::convex_polygon(
        vec![
            Pos2::new(tower_x - 14.0 * k, ground_y - h * 0.56),
            Pos2::new(tower_x + 14.0 * k, ground_y - h * 0.56),
            Pos2::new(tower_x, ground_y - h * 0.68),
        ],
        rgb(58, 38, 76),
        Stroke::NONE,
    ));
    skyline(p, rect, ground_y, 1, 11, rgb(32, 22, 48), 0.30, tf);

    // Cobbles, lit by a street lamp.
    p.rect_filled(
        Rect::from_min_max(Pos2::new(rect.min.x, ground_y), rect.max),
        0.0,
        rgb(34, 26, 40),
    );
    for row in 0..5u32 {
        let y = ground_y + h * (0.03 + 0.045 * row as f32 * (1.0 + 0.2 * row as f32));
        let stone = (22.0 + 8.0 * row as f32) * k;
        let mut x = rect.min.x - hash(row) * stone;
        while x < rect.max.x {
            p.rect_filled(
                Rect::from_min_size(
                    Pos2::new(x, y),
                    vec2(stone * 0.85, 3.0 * k + row as f32 * k),
                ),
                1.5,
                rgba(120, 100, 140, 0.16),
            );
            x += stone;
        }
    }
    p.line_segment(
        [
            Pos2::new(rect.min.x, ground_y),
            Pos2::new(rect.max.x, ground_y),
        ],
        Stroke::new(1.5, rgb(96, 70, 96)),
    );
    let lamp_x = rect.min.x + w * 0.07;
    let lamp_top = ground_y - h * 0.30;
    let flick = 0.88 + 0.12 * (tf * 7.0).sin() + 0.05 * (tf * 17.0).sin();
    glow_band(
        p,
        (lamp_x, 0.30 * w),
        (lamp_top, lamp_top - 0.32 * h),
        (255, 190, 100),
        0.26 * flick,
    );
    glow_band(
        p,
        (lamp_x, 0.30 * w),
        (lamp_top, ground_y + 0.15 * h),
        (255, 190, 100),
        0.26 * flick,
    );
    p.line_segment(
        [Pos2::new(lamp_x, ground_y), Pos2::new(lamp_x, lamp_top)],
        Stroke::new(2.4 * k, rgb(14, 12, 20)),
    );
    p.rect_filled(
        Rect::from_center_size(
            Pos2::new(lamp_x, lamp_top - 6.0 * k),
            vec2(9.0 * k, 12.0 * k),
        ),
        1.5,
        rgb(255, 214, 140),
    );
    p.rect_stroke(
        Rect::from_center_size(
            Pos2::new(lamp_x, lamp_top - 6.0 * k),
            vec2(9.0 * k, 12.0 * k),
        ),
        1.5,
        Stroke::new(1.5 * k, rgb(14, 12, 20)),
        egui::StrokeKind::Outside,
    );

    let origin = Pos2::new(rect.min.x + w * 0.29, ground_y + 6.0);
    draw_bard(p, origin, h * 0.0046, t);
    draw_notes(p, origin, h * 0.0046, t);
    draw_title(p, rect, t);
}

/// One row of buildings along the horizon: walls, roofs, the odd spire or dome, and windows.
#[allow(clippy::too_many_arguments)]
fn skyline(
    p: &egui::Painter,
    rect: Rect,
    ground_y: f32,
    row: u32,
    n: u32,
    col: Color32,
    max_height: f32,
    tf: f32,
) {
    let w = rect.width();
    let h = rect.height();
    let k = h / 460.0;
    let slot = w / n as f32;
    for j in 0..n {
        let id = j + row * 100;
        let bw = slot * (0.75 + 0.35 * hash(id));
        let x = rect.min.x + slot * j as f32 + (slot - bw) * hash(id + 50);
        let bh = h * (max_height * 0.45 + max_height * 0.55 * hash(id + 25));
        let top = ground_y - bh;
        p.rect_filled(
            Rect::from_min_max(Pos2::new(x, top), Pos2::new(x + bw, ground_y)),
            0.0,
            col,
        );
        match (hash(id + 75) * 3.0) as u32 {
            0 => p.add(Shape::convex_polygon(
                vec![
                    Pos2::new(x - 1.5 * k, top),
                    Pos2::new(x + bw + 1.5 * k, top),
                    Pos2::new(x + bw * 0.5, top - bw * 0.55),
                ],
                col,
                Stroke::NONE,
            )),
            1 => p.add(Shape::circle_filled(
                Pos2::new(x + bw * 0.5, top),
                bw * 0.42,
                col,
            )),
            _ => p.add(Shape::LineSegment {
                points: [
                    Pos2::new(x + bw * 0.5, top),
                    Pos2::new(x + bw * 0.5, top - 16.0 * k),
                ],
                stroke: Stroke::new(2.0 * k, col),
            }),
        };
        if row == 1 {
            let (ww, wh, gap) = (3.2 * k, 4.6 * k, 7.5 * k);
            let cols = ((bw - 4.0 * k) / gap).floor().max(1.0) as u32;
            let rows = ((bh - 8.0 * k) / (gap * 1.2)).floor().max(1.0) as u32;
            for cy in 0..rows {
                for cx in 0..cols {
                    let seed = id * 977 + cy * 31 + cx;
                    if hash(seed) < 0.38 {
                        let a = 0.55 + 0.35 * (tf * (0.6 + hash(seed + 7)) + seed as f32).sin();
                        p.rect_filled(
                            Rect::from_min_size(
                                Pos2::new(
                                    x + 3.0 * k + cx as f32 * gap,
                                    top + 6.0 * k + cy as f32 * gap * 1.2,
                                ),
                                vec2(ww, wh),
                            ),
                            0.0,
                            rgba(255, 204, 120, a),
                        );
                    }
                }
            }
        }
    }
}

// ------------------------------------------------------------------ bard

fn draw_bard(p: &egui::Painter, o: Pos2, s: f32, t: f64) {
    // Heave: 0 is the lute standing at his side, 1 is the lute across his chest. A little
    // wind-up first, and a bounce after.
    let dh = t - T_HEAVE;
    let q: f32 = if dh < -0.2 {
        0.0
    } else if dh < 0.0 {
        -0.06 * ((dh + 0.2) / 0.2 * std::f64::consts::PI).sin() as f32
    } else {
        (1.0 - (-5.5 * dh).exp() * (8.0 * dh).cos()) as f32
    };
    let qc = q.clamp(0.0, 1.0);

    // Strumming: hard at first, then an easy pick.
    let ds = t - T_STRUM;
    let tf = t as f32;
    let amp = if ds < 0.0 {
        0.0
    } else {
        (-1.6 * ds).exp() as f32 + 0.25
    };
    let strum = (tf * 24.0).sin() * amp;
    let grin = smooth(ds / 0.4);
    let wink = (0.55..1.0).contains(&ds);
    let lean = (tf * 3.0).sin() * 1.1 * qc;
    let tap = (1.0 - qc) * (tf * 5.5).sin().max(0.0) * 2.4;

    let at = |x: f32, y: f32| o + vec2(x * s, y * s);

    let hat_col = rgb(122, 30, 56);
    let hat_dark = rgb(90, 20, 42);
    let cream = rgb(246, 238, 214);
    let teal = rgb(30, 112, 124);
    let teal_dark = rgb(20, 80, 92);
    let mustard = rgb(214, 160, 52);
    let hose = rgb(44, 36, 58);
    let boot = rgb(150, 98, 58);
    let boot_dark = rgb(100, 62, 38);
    let skin = rgb(236, 192, 160);
    let skin_dark = rgb(206, 152, 124);
    let hair = rgb(72, 44, 30);
    let gold = rgb(228, 184, 84);
    let wood = rgb(178, 118, 64);
    let wood_dark = rgb(92, 54, 30);

    // Shadow.
    p.add(Shape::ellipse_filled(
        at(0.0, 0.5),
        vec2(24.0 * s, 4.0 * s),
        rgba(0, 0, 0, 0.35),
    ));

    // The cape, hanging behind from one shoulder.
    p.add(Shape::convex_polygon(
        vec![
            at(-7.0 + lean, -85.0),
            at(-19.0 + lean, -83.0),
            at(-27.0, -36.0),
            at(-5.0, -39.0),
        ],
        hat_dark,
        Stroke::NONE,
    ));

    // Legs: dark hose, tall boots with folded cuffs. He tips a toe to the beat.
    let foot_l = (-9.0_f32, -4.0_f32);
    let foot_r = lerp2((15.0, -4.0), (12.0, -4.0), qc);
    for (side, foot, lift) in [(-1.0_f32, foot_l, 0.0_f32), (1.0, foot_r, tap)] {
        let hip = at(side * 5.0 + lean * 0.3, -46.0);
        let knee = at(foot.0 * 0.8 + side * 1.0, -27.0);
        let ankle = at(foot.0, -8.0 - lift);
        limb(p, hip, knee, 8.0 * s, hose);
        limb(p, knee, ankle, 7.6 * s, boot);
        p.rect_filled(
            Rect::from_center_size(knee, vec2(10.0 * s, 4.6 * s)),
            2.0,
            boot_dark,
        );
        p.rect_filled(
            Rect::from_center_size(
                at(foot.0 + side * 2.0, foot.1 - lift),
                vec2(13.0 * s, 6.0 * s),
            ),
            2.5,
            boot,
        );
    }

    // Doublet, with a flared skirt, belt and buttons.
    let sh_y = -84.0;
    p.add(Shape::convex_polygon(
        vec![
            at(-13.0 + lean, sh_y),
            at(13.0 + lean, sh_y),
            at(9.0, -48.0),
            at(-9.0, -48.0),
        ],
        teal,
        Stroke::NONE,
    ));
    p.add(Shape::convex_polygon(
        vec![
            at(-9.0, -48.0),
            at(9.0, -48.0),
            at(14.0, -38.0),
            at(-14.0, -38.0),
        ],
        teal_dark,
        Stroke::NONE,
    ));
    p.line_segment(
        [at(-9.5, -48.0), at(9.5, -48.0)],
        Stroke::new(3.2 * s, boot_dark),
    );
    p.rect_filled(
        Rect::from_center_size(at(0.0, -48.0), vec2(5.0 * s, 4.4 * s)),
        1.0,
        gold,
    );
    for j in 0..5u8 {
        let f = f32::from(j) / 4.0;
        p.circle_filled(
            at(lean * (1.0 - f), lerp(sh_y + 4.0, -52.0, f)),
            1.0 * s,
            gold,
        );
    }
    // A frilled collar.
    for dx in [-5.0_f32, -2.5, 0.0, 2.5, 5.0] {
        p.circle_filled(at(lean + dx, sh_y - 0.8), 2.4 * s, cream);
    }

    // The lute: at rest it stands at his side; heaved up, it lies across his chest.
    let rest_c = (-30.0_f32, -18.0_f32);
    let play_c = (-3.0_f32, -57.0_f32);
    let c = lerp2(rest_c, play_c, q);
    let psi = lerp(-0.03, 0.95, q);
    let dir = vec2(psi.sin(), -psi.cos());
    let side_v = vec2(-dir.y, dir.x);
    let cpos = at(c.0, c.1);
    let u = |d: f32| cpos + dir * (d * s);
    // Neck, fingerboard, frets and a bent-back head.
    let neck_end = u(66.0);
    p.line_segment([u(10.0), neck_end], Stroke::new(4.6 * s, wood_dark));
    p.line_segment([u(12.0), neck_end], Stroke::new(3.0 * s, rgb(60, 36, 24)));
    for d in [26.0_f32, 34.0, 41.0, 47.0, 52.0] {
        p.line_segment(
            [u(d) - side_v * (1.6 * s), u(d) + side_v * (1.6 * s)],
            Stroke::new(0.8 * s, rgb(220, 200, 150)),
        );
    }
    let bend = {
        let a = -1.1_f32;
        vec2(
            dir.x * a.cos() - dir.y * a.sin(),
            dir.x * a.sin() + dir.y * a.cos(),
        )
    };
    let head_end = neck_end + bend * (11.0 * s);
    limb(p, neck_end, head_end, 5.4 * s, wood_dark);
    for j in 0..3u8 {
        let f = (f32::from(j) + 0.5) / 3.0;
        p.circle_filled(
            neck_end.lerp(head_end, f) + side_v * (3.2 * s),
            1.2 * s,
            gold,
        );
    }
    // Pear-shaped body: a big round and a smaller one, with a rose and a bridge.
    p.circle_filled(u(-3.0), 16.2 * s, wood_dark);
    p.circle_filled(u(10.0), 11.2 * s, wood_dark);
    limb(p, u(-3.0), u(10.0), 20.0 * s, wood_dark);
    p.circle_filled(u(-3.0), 15.0 * s, wood);
    p.circle_filled(u(10.0), 10.0 * s, wood);
    limb(p, u(-3.0), u(10.0), 18.4 * s, wood);
    p.circle_filled(
        u(-9.0) - side_v * (5.0 * s),
        4.0 * s,
        rgba(255, 236, 190, 0.35),
    );
    p.circle_filled(u(2.0), 5.4 * s, gold);
    p.circle_filled(u(2.0), 4.2 * s, rgb(40, 22, 14));
    p.line_segment(
        [u(-9.0) - side_v * (5.0 * s), u(-9.0) + side_v * (5.0 * s)],
        Stroke::new(2.0 * s, rgb(50, 30, 20)),
    );
    // Strings, trembling after a strum.
    let wob = (tf * 70.0).sin() * amp * 0.9 * s;
    for off in [-1.5_f32, -0.5, 0.5, 1.5] {
        let a = u(-9.0) + side_v * (off * 1.4 * s);
        let b = neck_end + side_v * (off * 0.9 * s);
        let m = a.lerp(b, 0.5) + side_v * wob * (1.0 - off.abs() * 0.2);
        p.add(Shape::line(
            vec![a, m, b],
            Stroke::new(0.5 * s, rgba(236, 230, 210, 0.85)),
        ));
    }

    // Left arm of the picture: the strumming hand, over the strings.
    let sh_l = at(-13.0 + lean, -81.0);
    let hl = lerp2((c.0 + 1.0, -80.0), (c.0 + 3.0, c.1 + 1.0 + strum * 3.4), qc);
    let hand_l = at(hl.0, hl.1);
    let elbow_l = Pos2::new(
        (sh_l.x + hand_l.x) * 0.5 - 4.0 * s,
        (sh_l.y + hand_l.y) * 0.5 + 6.0 * s,
    );
    limb(p, sh_l, elbow_l, 9.0 * s, mustard);
    limb(p, elbow_l, hand_l, 6.4 * s, cream);
    p.circle_filled(hand_l, 3.2 * s, skin);

    // Right arm of the picture: a hand on the hip, then up the neck of the lute.
    let sh_r = at(13.0 + lean, -81.0);
    let fret = (c.0 + dir.x * 36.0, c.1 + dir.y * 36.0);
    let hr = lerp2((15.0, -50.0), fret, qc);
    let hand_r = at(hr.0, hr.1);
    let elbow_off = lerp(9.0, 3.0, qc);
    let elbow_r = Pos2::new(
        (sh_r.x + hand_r.x) * 0.5 + elbow_off * s,
        (sh_r.y + hand_r.y) * 0.5 + 4.0 * s,
    );
    limb(p, sh_r, elbow_r, 9.0 * s, mustard);
    limb(p, elbow_r, hand_r, 6.4 * s, cream);
    for sl in [0.3_f32, 0.6] {
        let m = sh_r.lerp(elbow_r, sl);
        p.line_segment(
            [m - vec2(3.5 * s, 0.0), m + vec2(3.5 * s, 0.0)],
            Stroke::new(1.0 * s, teal),
        );
    }
    p.circle_filled(hand_r, 3.2 * s, skin);

    // Head.
    let hx = lean * 1.2 - 1.5 * (1.0 - qc);
    let hy = lerp(-92.0, -96.0, qc) + (tf * 5.5).sin() * 0.6 * (1.0 - qc);
    let hc = at(hx, hy);
    for side in [-1.0_f32, 1.0] {
        p.circle_filled(at(hx + side * 8.2, hy + 3.5), 4.4 * s, hair);
        p.circle_filled(at(hx + side * 9.4, hy + 8.0), 3.4 * s, hair);
    }
    p.circle_filled(at(hx, hy + 1.0), 9.2 * s, hair);
    limb(p, at(lean, sh_y + 2.0), hc, 4.4 * s, skin_dark);
    p.add(Shape::ellipse_filled(hc, vec2(8.2 * s, 9.6 * s), skin));
    for side in [-1.0_f32, 1.0] {
        p.circle_filled(
            at(hx + side * 5.2, hy + 4.2),
            2.6 * s,
            rgba(214, 100, 96, 0.28),
        );
    }
    // Brows, eyes (one winks), nose.
    let brow_lift = lerp(0.0, 0.9, grin);
    for side in [-1.0_f32, 1.0] {
        p.line_segment(
            [
                at(hx + side * 1.8, hy - 2.0 - brow_lift * 0.6),
                at(hx + side * 6.0, hy - 3.0 - brow_lift),
            ],
            Stroke::new(1.1 * s, hair),
        );
    }
    let eye_y = hy + 0.4;
    p.add(Shape::ellipse_filled(
        at(hx - 3.6, eye_y),
        vec2(1.9 * s, 1.4 * s),
        rgb(250, 246, 238),
    ));
    p.circle_filled(at(hx - 3.2, eye_y), 0.85 * s, rgb(34, 24, 20));
    if wink {
        p.add(Shape::line(
            vec![
                at(hx + 1.8, eye_y + 0.4),
                at(hx + 3.6, eye_y - 0.5),
                at(hx + 5.4, eye_y + 0.4),
            ],
            Stroke::new(1.0 * s, rgb(40, 28, 22)),
        ));
    } else {
        p.add(Shape::ellipse_filled(
            at(hx + 3.6, eye_y),
            vec2(1.9 * s, 1.4 * s),
            rgb(250, 246, 238),
        ));
        p.circle_filled(at(hx + 4.0, eye_y), 0.85 * s, rgb(34, 24, 20));
    }
    p.circle_filled(at(hx + 0.2, hy + 3.0), 1.7 * s, skin_dark);
    // A curled moustache and a pointed goatee.
    for side in [-1.0_f32, 1.0] {
        p.add(Shape::line(
            vec![
                at(hx + side * 0.4, hy + 5.0),
                at(hx + side * 3.6, hy + 5.4),
                at(hx + side * 6.2, hy + 3.8),
            ],
            Stroke::new(1.3 * s, hair),
        ));
    }
    p.add(Shape::convex_polygon(
        vec![
            at(hx - 2.0, hy + 8.6),
            at(hx + 2.0, hy + 8.6),
            at(hx, hy + 13.4),
        ],
        hair,
        Stroke::NONE,
    ));
    // A wide grin.
    let mw = lerp(2.6, 4.2, grin);
    let top_at = |x: f32| hy + 6.8 + 0.5 * grin * (1.0 - (x / mw).powi(2));
    let bot_at = |x: f32| hy + 6.8 + (0.4 + 2.6 * grin) * (1.0 - (x / mw).powi(2));
    let cols = 8u32;
    for c in 0..cols {
        let x0 = -mw + 2.0 * mw * c as f32 / cols as f32;
        let x1 = -mw + 2.0 * mw * (c + 1) as f32 / cols as f32;
        p.add(Shape::convex_polygon(
            vec![
                at(hx + x0, top_at(x0)),
                at(hx + x1, top_at(x1)),
                at(hx + x1, bot_at(x1)),
                at(hx + x0, bot_at(x0)),
            ],
            rgb(120, 34, 44),
            Stroke::NONE,
        ));
        if grin > 0.3 {
            p.line_segment(
                [at(hx + x0, top_at(x0) + 0.4), at(hx + x1, top_at(x1) + 0.4)],
                Stroke::new(1.2 * s, cream),
            );
        }
    }

    // The hat: a wide brim tipped over one eye, a crown, a band and a long feather.
    let brim_l = at(hx - 18.0, hy - 5.8);
    let brim_r = at(hx + 17.0, hy - 9.0);
    limb(p, brim_l, brim_r, 5.2 * s, hat_dark);
    limb(p, brim_l, brim_r, 3.6 * s, hat_col);
    p.add(Shape::convex_polygon(
        vec![
            at(hx - 8.0, hy - 7.0),
            at(hx + 8.6, hy - 9.6),
            at(hx + 6.6, hy - 24.0),
            at(hx - 6.4, hy - 22.0),
        ],
        hat_col,
        Stroke::NONE,
    ));
    p.line_segment(
        [at(hx - 8.0, hy - 10.4), at(hx + 8.6, hy - 12.8)],
        Stroke::new(2.6 * s, gold),
    );
    let flutter = (tf * 5.0).sin() * 1.3 * (0.4 + qc) + strum * 1.2;
    let feather = [
        at(hx + 7.0, hy - 13.0),
        at(hx + 14.0, hy - 21.0),
        at(hx + 22.0, hy - 25.0 + flutter),
        at(hx + 30.0, hy - 22.0 + flutter * 1.5),
        at(hx + 35.0, hy - 15.0 + flutter * 2.0),
    ];
    let widths = [5.4_f32, 5.8, 5.0, 3.4];
    for (pair, wd) in feather.windows(2).zip(widths) {
        limb(p, pair[0], pair[1], wd * s, cream);
        // Barbs along the underside.
        for f in [0.25_f32, 0.6] {
            let m = pair[0].lerp(pair[1], f);
            p.line_segment(
                [m, m + vec2(1.0 * s, 3.6 * s)],
                Stroke::new(0.8 * s, rgb(224, 212, 186)),
            );
        }
    }
    p.add(Shape::line(
        feather.to_vec(),
        Stroke::new(0.6 * s, rgb(210, 196, 170)),
    ));
    // Sound rings from the rose of the lute after the chord.
    let rose = u(2.0);
    for ring in 0..3u32 {
        let age = ds - 0.02 - f64::from(ring) * 0.2;
        if (0.0..1.0).contains(&age) {
            let a = (1.0 - age as f32) * 0.5;
            p.circle_stroke(
                rose,
                (9.0 + age as f32 * 70.0) * s,
                Stroke::new(1.6 * s, rgba(255, 224, 150, a)),
            );
        }
    }
}

/// Notes rising from the lute, a few at a time, for as long as he plays.
fn draw_notes(p: &egui::Painter, o: Pos2, s: f32, t: f64) {
    let ds = t - T_STRUM;
    if ds < 0.0 {
        return;
    }
    let life = 2.8_f32;
    let palette = [
        rgb(255, 214, 120),
        rgb(255, 172, 150),
        rgb(190, 222, 255),
        rgb(246, 242, 255),
        rgb(255, 204, 255),
    ];
    for i in 0..16u32 {
        let start = f64::from(i) * 0.17 + f64::from(hash(i)) * 0.1;
        let age_all = (ds - start) as f32;
        if age_all < 0.0 {
            continue;
        }
        let age = age_all % life;
        let fade_in = smooth(f64::from(age / 0.3));
        let fade_out = 1.0 - smooth(f64::from((age - 1.9) / 0.9));
        // They drift off to the left, clear of his face and hat.
        let x = -14.0 - age * (8.0 + 12.0 * hash(i + 40)) + (age * 3.0 + i as f32).sin() * 5.0;
        let y = -56.0 - age * (20.0 + 12.0 * hash(i + 80));
        let size = (3.4 + 2.2 * hash(i + 120)) * s;
        let col = palette[(i % 5) as usize];
        let col = Color32::from_rgba_unmultiplied(
            col.r(),
            col.g(),
            col.b(),
            (fade_in * fade_out * 235.0) as u8,
        );
        note(p, o + vec2(x * s, y * s), size, col, i % 3 == 0);
    }
}

// ----------------------------------------------------------------- title

fn draw_title(p: &egui::Painter, rect: Rect, t: f64) {
    let k = rect.height() / 460.0;
    let cx = rect.min.x + rect.width() * 0.70;
    let cy = rect.min.y + rect.height() * 0.40;

    let font = FontId::proportional(88.0 * k);
    let spacing = 16.0 * k;
    let widths: Vec<f32> = NAME
        .chars()
        .map(|c| {
            p.layout_no_wrap(c.to_string(), font.clone(), Color32::WHITE)
                .size()
                .x
        })
        .collect();
    let total: f32 = widths.iter().sum::<f32>() + spacing * (widths.len() as f32 - 1.0);
    let mut x = cx - total * 0.5;

    // A soft dark backing keeps the lines readable over the lit windows.
    let pk = smooth((t - (T_STRUM + 0.4)) / 0.6);
    p.rect_filled(
        Rect::from_min_max(
            Pos2::new(cx - total * 0.5 - 24.0 * k, cy - 62.0 * k),
            Pos2::new(cx + total * 0.5 + 24.0 * k, cy + 112.0 * k),
        ),
        12.0 * k,
        rgba(12, 8, 26, 0.34 * pk),
    );

    for (i, ch) in NAME.chars().enumerate() {
        let start = T_STRUM + 0.5 + i as f64 * 0.12;
        let f = smooth((t - start) / 0.5);
        if f > 0.0 {
            // Anchored by the middle of the line, so a program's own fonts (which differ in
            // how much room they leave above the letters) do not move the title.
            let pos = Pos2::new(x, cy - 8.0 * k + (1.0 - f) * 18.0 * k);
            p.text(
                pos + vec2(2.0, 3.0) * k,
                Align2::LEFT_CENTER,
                ch,
                font.clone(),
                rgba(10, 6, 24, 0.5 * f),
            );
            p.text(
                pos,
                Align2::LEFT_CENTER,
                ch,
                font.clone(),
                rgba(238, 196, 100, f),
            );
            // A twinkle that passes over each letter in turn.
            let tw = ((t - start) as f32 * 2.4 + i as f32 * 1.7)
                .sin()
                .max(0.0)
                .powi(6)
                * f;
            if tw > 0.02 {
                let c = pos + vec2(widths[i] * 0.78, -28.0 * k);
                let r = 7.0 * k * tw;
                let col = rgba(255, 250, 230, tw);
                p.line_segment(
                    [c - vec2(r, 0.0), c + vec2(r, 0.0)],
                    Stroke::new(1.3 * k, col),
                );
                p.line_segment(
                    [c - vec2(0.0, r), c + vec2(0.0, r)],
                    Stroke::new(1.3 * k, col),
                );
            }
        }
        x += widths[i] + spacing;
    }

    // A rule that grows out from the middle.
    let rk = smooth((t - (T_STRUM + 1.3)) / 0.7);
    if rk > 0.0 {
        let half = total * 0.5 * rk;
        p.line_segment(
            [
                Pos2::new(cx - half, cy + 54.0 * k),
                Pos2::new(cx + half, cy + 54.0 * k),
            ],
            Stroke::new(1.6 * k, rgba(238, 196, 100, 0.85)),
        );
    }

    if !TAGLINE.is_empty() {
        let sk = smooth((t - (T_STRUM + 1.6)) / 0.6);
        if sk > 0.0 {
            p.text(
                Pos2::new(cx + 1.0 * k, cy + 67.5 * k),
                Align2::CENTER_TOP,
                spaced(TAGLINE),
                FontId::proportional(14.0 * k),
                rgba(8, 4, 20, 0.85 * sk),
            );
            p.text(
                Pos2::new(cx, cy + 66.0 * k),
                Align2::CENTER_TOP,
                spaced(TAGLINE),
                FontId::proportional(14.0 * k),
                rgba(214, 200, 232, sk),
            );
        }
    }
    if !QUIP.is_empty() {
        let qk = smooth((t - (T_STRUM + 2.3)) / 0.8);
        if qk > 0.0 {
            p.text(
                Pos2::new(cx + 1.0 * k, cy + 93.5 * k),
                Align2::CENTER_TOP,
                QUIP,
                FontId::proportional(12.5 * k),
                rgba(8, 4, 20, 0.85 * qk),
            );
            p.text(
                Pos2::new(cx, cy + 92.0 * k),
                Align2::CENTER_TOP,
                QUIP,
                FontId::proportional(12.5 * k),
                rgba(214, 198, 230, qk),
            );
        }
    }
}
