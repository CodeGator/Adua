//! The markup layer: ink drawn over the pages of a score with a pen or a highlighter.
//!
//! It is never part of the music and never saved: it is not in the song, not in the music's undo
//! steps and not in any file, so drawing on a score does not make it "modified". It lives while the
//! score is open, has undo and redo of its own, and can be hidden or cleared. Ink belongs to a page
//! and a place on it (not to a note, bar or track), so it can go anywhere, over the title or the
//! copyright as well as the music. It stays where it was drawn if the score is changed after.

/// The pens (name, red, green, blue).
pub const PENS: [(&str, [u8; 3]); 4] = [
    ("Red", [225, 40, 40]),
    ("Blue", [40, 100, 230]),
    ("Green", [40, 160, 70]),
    ("Orange", [255, 140, 40]),
];

/// The colours the highlighter can have (name, red, green, blue).
pub const COLORS: [(&str, [u8; 3]); 5] = [
    ("Yellow", [255, 214, 0]),
    ("Green", [80, 200, 90]),
    ("Blue", [70, 150, 255]),
    ("Pink", [255, 105, 180]),
    ("Orange", [255, 140, 40]),
];

/// How wide a pen can draw (name, width as drawn at the score's normal size, in the page's units).
pub const PEN_WIDTHS: [(&str, f32); 4] = [
    ("Fine", 1.2),
    ("Medium", 2.2),
    ("Thick", 3.8),
    ("Extra thick", 6.0),
];
/// The width a pen starts with (an entry of `PEN_WIDTHS`).
pub const PEN_WIDTH_START: usize = 1;

/// What the pointer does on the score.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tool {
    /// The pointer works as usual: it places the cursor and selects.
    #[default]
    Off,
    /// A pen of one of `PENS` (its place in the list), drawing as wide as `pen_width`.
    Pen(usize),
    /// A wide, see-through line, that leaves the music readable under it.
    Highlighter,
    /// Takes away any ink the pointer crosses.
    Eraser,
}

/// The highlighter's width (the page's own units).
pub const HIGHLIGHTER_WIDTH: f32 = 15.0;
/// How far from the pointer the eraser reaches (page units).
pub const ERASER_RADIUS: f32 = 7.0;

/// One line drawn without lifting the pen.
#[derive(Clone, PartialEq, Debug)]
pub struct Stroke {
    /// The page it is on (counting from 0).
    pub page: usize,
    /// Where it passes, in the page's own units (the page at the score's normal size).
    pub pts: Vec<[f32; 2]>,
    pub color: [u8; 3],
    pub width: f32,
    /// Drawn see-through.
    pub highlighter: bool,
}

impl Stroke {
    /// Whether any part of the line comes within `r` of a point.
    fn near(&self, p: [f32; 2], r: f32) -> bool {
        let r = r + self.width * 0.5;
        if let [only] = self.pts[..] {
            return dist(only, p) <= r;
        }
        self.pts.windows(2).any(|w| seg_dist(w[0], w[1], p) <= r)
    }
}

fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// The distance from a point to a line segment.
fn seg_dist(a: [f32; 2], b: [f32; 2], p: [f32; 2]) -> f32 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    if len2 <= f32::EPSILON {
        return dist(a, p);
    }
    let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0);
    dist([a[0] + t * dx, a[1] + t * dy], p)
}

/// The ink on one open score, the tool in hand, and undo and redo of its own.
#[derive(Clone, Debug)]
pub struct Markup {
    pub strokes: Vec<Stroke>,
    /// Ink shows on the score (it is kept while hidden).
    pub shown: bool,
    pub tool: Tool,
    /// The width of the pens: an entry of `PEN_WIDTHS`.
    pub pen_width: usize,
    pub highlighter_color: [u8; 3],
    undo: Vec<Vec<Stroke>>,
    redo: Vec<Vec<Stroke>>,
    /// The eraser has already made its step of undo in this stroke of the mouse.
    erased: bool,
    /// A line is being drawn, with the mouse still down.
    drawing: bool,
}

impl Default for Markup {
    fn default() -> Self {
        Markup {
            strokes: vec![],
            shown: true,
            tool: Tool::Off,
            pen_width: PEN_WIDTH_START,
            highlighter_color: COLORS[0].1,
            undo: vec![],
            redo: vec![],
            erased: false,
            drawing: false,
        }
    }
}

impl Markup {
    /// One step of undo: the ink as it is now.
    fn step(&mut self) {
        self.undo.push(self.strokes.clone());
        if self.undo.len() > 200 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    /// Chooses a tool; choosing the one in hand puts it down. Picking one shows the markup, as
    /// the mouse only draws while it shows.
    pub fn pick(&mut self, tool: Tool) {
        self.tool = if self.tool == tool { Tool::Off } else { tool };
        if self.tool != Tool::Off {
            self.shown = true;
        }
    }

    /// Whether the mouse draws now (markup mode): a tool is in hand and the markup shows.
    /// Otherwise the mouse works on the score as usual.
    pub fn drawing(&self) -> bool {
        self.shown && self.tool != Tool::Off
    }

    /// Starts a line at a point of a page with the tool in hand (the pen or the highlighter).
    /// Returns false if the tool in hand draws nothing.
    pub fn begin(&mut self, page: usize, at: [f32; 2]) -> bool {
        let (color, width, highlighter) = match self.tool {
            Tool::Pen(i) => (
                PENS[i.min(PENS.len() - 1)].1,
                PEN_WIDTHS[self.pen_width.min(PEN_WIDTHS.len() - 1)].1,
                false,
            ),
            Tool::Highlighter => (self.highlighter_color, HIGHLIGHTER_WIDTH, true),
            _ => return false,
        };
        self.step();
        self.drawing = true;
        self.strokes.push(Stroke {
            page,
            pts: vec![at],
            color,
            width,
            highlighter,
        });
        true
    }

    /// Carries the line being drawn on to a point (ignoring one that is too close to the last).
    pub fn extend(&mut self, at: [f32; 2]) {
        if let Some(s) = self.strokes.last_mut()
            && s.pts.last().is_none_or(|&l| dist(l, at) >= 0.8)
        {
            s.pts.push(at);
        }
    }

    /// The pointer is at a point of a page with the mouse down: the pen carries its line on (or
    /// starts one, on a new page), the eraser takes what it crosses.
    pub fn touch(&mut self, page: usize, at: [f32; 2]) {
        if !self.shown {
            return;
        }
        match self.tool {
            Tool::Pen(_) | Tool::Highlighter => {
                if self.drawing && self.strokes.last().is_some_and(|s| s.page == page) {
                    self.extend(at);
                } else {
                    self.begin(page, at);
                }
            }
            Tool::Eraser => {
                self.erase_at(page, at);
            }
            Tool::Off => {}
        }
    }

    /// The mouse went up: the line is done, and the eraser's next passes are a step of their own.
    pub fn lift(&mut self) {
        self.drawing = false;
        self.erased = false;
    }

    /// Erases the lines that pass within reach of a point of a page. Returns whether any went.
    pub fn erase_at(&mut self, page: usize, at: [f32; 2]) -> bool {
        if !self
            .strokes
            .iter()
            .any(|s| s.page == page && s.near(at, ERASER_RADIUS))
        {
            return false;
        }
        if !self.erased {
            self.step();
            self.erased = true;
        }
        self.strokes
            .retain(|s| !(s.page == page && s.near(at, ERASER_RADIUS)));
        true
    }

    /// Paints the ink of one page (`origin` is where its corner is and `z` how big the page is
    /// drawn), over the page as drawn by the score.
    pub fn paint_page(
        painter: &egui::Painter,
        strokes: &[Stroke],
        page: usize,
        origin: egui::Pos2,
        z: f32,
    ) {
        for s in strokes
            .iter()
            .filter(|s| s.page == page && !s.pts.is_empty())
        {
            let [r, g, b] = s.color;
            let color = if s.highlighter {
                egui::Color32::from_rgba_unmultiplied(r, g, b, 100)
            } else {
                egui::Color32::from_rgb(r, g, b)
            };
            let pts: Vec<egui::Pos2> = s
                .pts
                .iter()
                .map(|p| egui::Pos2::new(origin.x + p[0] * z, origin.y + p[1] * z))
                .collect();
            if let [dot] = pts[..] {
                painter.circle_filled(dot, s.width * z * 0.5, color);
            } else {
                painter.add(egui::Shape::line(
                    pts,
                    egui::Stroke::new(s.width * z, color),
                ));
            }
        }
    }

    /// Removes all the ink, as one step of undo.
    pub fn clear(&mut self) -> bool {
        if self.strokes.is_empty() {
            return false;
        }
        self.step();
        self.strokes.clear();
        true
    }

    /// Whether a step of undo is left.
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Whether a step of redo is left.
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Undoes the last change to the ink.
    pub fn undo(&mut self) {
        if let Some(m) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.strokes, m));
        }
    }

    /// Redoes what was undone.
    pub fn redo(&mut self) {
        if let Some(m) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.strokes, m));
        }
    }

    /// The ink to draw: none while hidden.
    pub fn visible(&self) -> &[Stroke] {
        if self.shown { &self.strokes } else { &[] }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draw(m: &mut Markup, page: usize, from: [f32; 2], to: [f32; 2]) {
        assert!(m.begin(page, from));
        m.extend([(from[0] + to[0]) * 0.5, (from[1] + to[1]) * 0.5]);
        m.extend(to);
    }

    #[test]
    fn the_pen_and_the_highlighter_draw_and_undo_and_redo() {
        let mut m = Markup::default();
        // With no tool in hand nothing is drawn.
        assert!(!m.begin(0, [1.0, 1.0]) && m.strokes.is_empty() && !m.can_undo());
        m.pick(Tool::Pen(0));
        draw(&mut m, 0, [10.0, 10.0], [50.0, 10.0]);
        m.pick(Tool::Highlighter);
        draw(&mut m, 1, [10.0, 40.0], [90.0, 40.0]);
        assert_eq!(m.strokes.len(), 2);
        assert!(!m.strokes[0].highlighter && m.strokes[1].highlighter);
        assert_eq!(
            (m.strokes[0].color, m.strokes[1].color),
            (PENS[0].1, COLORS[0].1)
        );
        assert!(m.strokes[1].width > m.strokes[0].width);
        assert_eq!(m.strokes[0].pts.len(), 3);
        // A point too close to the last is left out.
        m.extend([90.1, 40.0]);
        assert_eq!(m.strokes[1].pts.len(), 3);
        m.undo();
        assert_eq!(m.strokes.len(), 1);
        m.undo();
        assert!(m.strokes.is_empty() && !m.can_undo());
        m.redo();
        m.redo();
        assert_eq!(m.strokes.len(), 2);
        assert!(!m.can_redo());
        // Drawing after an undo ends the redo.
        m.undo();
        assert!(m.can_redo());
        m.pick(Tool::Pen(1));
        draw(&mut m, 0, [0.0, 0.0], [5.0, 5.0]);
        assert_eq!(m.strokes.last().map(|s| s.color), Some(PENS[1].1));
        assert!(!m.can_redo());
    }

    #[test]
    fn a_pen_draws_as_wide_as_chosen() {
        let mut m = Markup::default();
        m.pick(Tool::Pen(1));
        for (k, (_, w)) in PEN_WIDTHS.iter().enumerate() {
            m.pen_width = k;
            draw(&mut m, 0, [0.0, 0.0], [9.0, 9.0]);
            assert_eq!(m.strokes.last().map(|s| s.width), Some(*w));
        }
        // The widths are in order, each wider than the one before, and all thinner than the highlighter.
        assert!(PEN_WIDTHS.windows(2).all(|w| w[0].1 < w[1].1));
        assert!(PEN_WIDTHS.iter().all(|w| w.1 < HIGHLIGHTER_WIDTH));
    }

    #[test]
    fn choosing_the_tool_in_hand_puts_it_down() {
        let mut m = Markup::default();
        m.pick(Tool::Pen(2));
        assert_eq!(m.tool, Tool::Pen(2));
        // Another pen takes the place of the first, and the same pen again puts it down.
        m.pick(Tool::Pen(3));
        assert_eq!(m.tool, Tool::Pen(3));
        m.pick(Tool::Eraser);
        assert_eq!(m.tool, Tool::Eraser);
        m.pick(Tool::Eraser);
        assert_eq!(m.tool, Tool::Off);
    }

    #[test]
    fn the_eraser_takes_what_it_crosses_in_one_step() {
        let mut m = Markup::default();
        m.pick(Tool::Pen(0));
        draw(&mut m, 0, [0.0, 0.0], [100.0, 0.0]);
        draw(&mut m, 0, [0.0, 50.0], [100.0, 50.0]);
        draw(&mut m, 1, [0.0, 0.0], [100.0, 0.0]);
        let steps = m.undo.len();
        m.lift();
        // Between the points of a line still hits it; another page, and empty paper, do not.
        assert!(!m.erase_at(0, [50.0, 25.0]));
        assert_eq!(m.undo.len(), steps);
        assert!(m.erase_at(0, [30.0, 3.0]));
        assert!(m.erase_at(0, [70.0, 50.0]));
        assert_eq!(m.strokes.len(), 1);
        assert_eq!(m.strokes[0].page, 1);
        // Both passes were one step.
        assert_eq!(m.undo.len(), steps + 1);
        m.undo();
        assert_eq!(m.strokes.len(), 3);
        // A single dot is erased too.
        let mut d = Markup::default();
        d.pick(Tool::Highlighter);
        assert!(d.begin(0, [20.0, 20.0]));
        d.lift();
        assert!(d.erase_at(0, [22.0, 20.0]));
        assert!(d.strokes.is_empty());
    }

    #[test]
    fn clear_hide_and_show() {
        let mut m = Markup::default();
        assert!(!m.clear());
        m.pick(Tool::Pen(0));
        draw(&mut m, 0, [0.0, 0.0], [5.0, 5.0]);
        assert!(m.drawing());
        m.shown = false;
        assert!(m.visible().is_empty() && m.strokes.len() == 1);
        // Hidden, the mouse is not drawing and a touch draws nothing.
        assert!(!m.drawing());
        m.touch(0, [9.0, 9.0]);
        m.touch(0, [20.0, 9.0]);
        assert_eq!(m.strokes.len(), 1);
        // Picking a tool shows the markup again, and the mouse draws.
        m.pick(Tool::Pen(0));
        assert!(
            !m.shown && !m.drawing(),
            "putting the tool down does not show it"
        );
        m.pick(Tool::Pen(0));
        assert!(m.shown && m.drawing());
        draw(&mut m, 0, [9.0, 9.0], [20.0, 9.0]);
        assert_eq!(m.visible().len(), 2);
        assert!(m.clear());
        assert!(m.strokes.is_empty());
        m.undo();
        assert_eq!(m.strokes.len(), 2);
    }
}
