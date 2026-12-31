//! Stage mode: chord charts on the whole screen in large type on a dark background, turned a
//! page at a time with keys that foot pedals send or with MIDI switches, and from one song of
//! a set list to the next. Sections played again are written out again, so the pages only go
//! forward.

use super::App;
use crate::awake::Awake;
use crate::chart::{self, ChordChart, Item};
use egui::{Align2, Color32, Context, FontFamily, FontId, Key, Pos2, Sense, Ui, Vec2};

/// The smallest and largest text, as parts of the standard size, and one step between.
const TEXT_RANGE: std::ops::RangeInclusive<f32> = 0.6..=2.0;
const TEXT_STEP: f32 = 0.1;
/// Lines of words that fit the screen's height at the standard size.
const LINES: f32 = 30.0;
/// The narrowest column worth having, and the space between two (page points).
const MIN_COLUMN: f32 = 280.0;
const MAX_COLUMN: f32 = 560.0;
const GAP: f32 = 40.0;

pub struct Stage {
    /// The songs as read when stage mode started.
    pub songs: Vec<ChordChart>,
    pub song: usize,
    /// The page of the song; one past the last means the last (set when turning back into it).
    pub page: usize,
    /// A turn was asked for past the last page of the last song.
    pub ended: bool,
    /// Keeps the screen on until stage mode is left (None under test and for pictures).
    _awake: Option<Awake>,
}

/// Where a page turn from (`song`, `page`) goes, in a song of `pages` pages out of `songs`.
/// None at either end of the set.
pub fn turn(
    song: usize,
    page: usize,
    pages: usize,
    songs: usize,
    forward: bool,
) -> Option<(usize, usize)> {
    match forward {
        true if page + 1 < pages => Some((song, page + 1)),
        true if song + 1 < songs => Some((song + 1, 0)),
        false if page > 0 => Some((song, page - 1)),
        // Back into the song before, at its last page.
        false if song > 0 => Some((song - 1, usize::MAX)),
        _ => None,
    }
}

/// How many columns a width (page points) takes, and how wide each is.
fn columns(width: f32) -> (usize, f32) {
    if width >= 2.0 * MIN_COLUMN + GAP {
        (2, (width - GAP) * 0.5)
    } else {
        (1, width.min(MAX_COLUMN))
    }
}

impl App {
    /// Shows these charts on stage, starting with the first.
    pub(super) fn start_stage(&mut self, ctx: &Context, songs: Vec<ChordChart>) {
        if songs.is_empty() {
            return;
        }
        self.stop();
        let awake = (crate::surroundings::is_the_persons_app() && self.demo.screenshot.is_none())
            .then(Awake::new);
        self.stage = Some(Stage {
            songs,
            song: 0,
            page: 0,
            ended: false,
            _awake: awake,
        });
        if self.demo.screenshot.is_none() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
        }
    }

    /// View > Stage Mode: the open chart as it is now, saved or not.
    pub(super) fn stage_open_chart(&mut self, ctx: &Context) {
        let Some(doc) = self.doc.chart.as_ref().map(|c| c.doc.clone()) else {
            return;
        };
        self.start_stage(ctx, vec![doc]);
    }

    pub(super) fn leave_stage(&mut self, ctx: &Context) {
        if self.stage.take().is_some() && self.demo.screenshot.is_none() {
            // Back to how the window was.
            ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(self.win.fullscreen));
        }
    }

    /// The whole window while on stage.
    pub(super) fn stage_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let screen = ui.max_rect();
        let click = ui.interact(screen, ui.id().with("stage"), Sense::click());
        // What the MIDI switches and the keys ask for. A key held down turns one page only.
        let (mut turns, mut size, mut first, mut leave) =
            (std::mem::take(&mut self.midi_in.turns), 0.0, false, false);
        ctx.input(|i| {
            for e in &i.events {
                if let egui::Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    ..
                } = e
                {
                    match key {
                        Key::ArrowRight
                        | Key::ArrowDown
                        | Key::PageDown
                        | Key::Space
                        | Key::Enter => turns.push(true),
                        Key::ArrowLeft | Key::ArrowUp | Key::PageUp | Key::Backspace => {
                            turns.push(false)
                        }
                        Key::Plus | Key::Equals => size += TEXT_STEP,
                        Key::Minus => size -= TEXT_STEP,
                        Key::Home => first = true,
                        Key::Escape => leave = true,
                        _ => {}
                    }
                }
            }
        });
        // A click turns too: on the left third back, elsewhere on.
        if click.clicked()
            && let Some(p) = click.interact_pointer_pos()
        {
            turns.push(p.x > screen.left() + screen.width() / 3.0);
        }
        if leave {
            self.leave_stage(&ctx);
            ctx.request_repaint();
            return;
        }
        if size != 0.0 {
            self.prefs.stage_text =
                (self.prefs.stage_text + size).clamp(*TEXT_RANGE.start(), *TEXT_RANGE.end());
            if self.demo.screenshot.is_none() {
                self.prefs.save();
            }
        }
        let text = self
            .prefs
            .stage_text
            .clamp(*TEXT_RANGE.start(), *TEXT_RANGE.end());
        let Some(stage) = &mut self.stage else { return };
        if first {
            stage.page = 0;
            stage.ended = false;
        }

        let p = ui.painter();
        p.rect_filled(screen, 0.0, Color32::from_rgb(12, 13, 16));
        let (margin, head, foot) = (40.0, 76.0, 44.0);
        let body = egui::Rect::from_min_max(
            screen.min + Vec2::new(margin, head),
            screen.max - Vec2::new(margin, foot),
        );
        let look = chart::ChartLook::on_stage();
        // Screen points per page point.
        let z = (screen.height() / LINES).max(16.0) * text / look.lyrics.size;
        let (cols, col_w) = columns(body.width() / z);
        let measure = chart::painter_measure(p);
        let lay =
            |c: &ChordChart| chart::stage_pages(c, col_w, GAP, body.height() / z, cols, &measure);
        let shown: Vec<ChordChart> = stage.songs.iter().map(|c| c.on_stage()).collect();
        let mut pages = lay(&shown[stage.song]);
        stage.page = stage.page.min(pages.len() - 1);
        for forward in turns {
            match turn(stage.song, stage.page, pages.len(), shown.len(), forward) {
                Some((song, page)) => {
                    if song != stage.song {
                        pages = lay(&shown[song]);
                    }
                    stage.song = song;
                    stage.page = page.min(pages.len() - 1);
                    stage.ended = false;
                }
                None => stage.ended = forward,
            }
        }

        // The song, over the columns.
        let c = &shown[stage.song];
        let bold = |size: f32| FontId::new(size, FontFamily::Name("bold".into()));
        let dim = Color32::from_gray(150);
        let title = p.layout_no_wrap(c.title.clone(), bold(30.0), Color32::from_gray(245));
        let title_w = title.size().x;
        p.galley(screen.min + Vec2::new(margin, 18.0), title, Color32::WHITE);
        p.text(
            screen.min + Vec2::new(margin + title_w + 18.0, 30.0),
            Align2::LEFT_TOP,
            &c.artist,
            FontId::proportional(18.0),
            dim,
        );
        let mut facts = vec![];
        if !c.key.trim().is_empty() {
            facts.push(format!("Key {}", c.key.trim()));
        }
        if !c.capo.trim().is_empty() && !c.capo.eq_ignore_ascii_case("none") {
            facts.push(format!("Capo {}", c.capo.trim()));
        }
        if let Some(key) = c.sounding_key() {
            facts.push(format!("Sounds in {key}"));
        }
        facts.push(format!("{} BPM", c.bpm));
        facts.push(c.time.clone());
        p.text(
            Pos2::new(screen.right() - margin, screen.top() + 24.0),
            Align2::RIGHT_TOP,
            facts.join("   \u{00B7}   "),
            FontId::proportional(20.0),
            Color32::from_gray(200),
        );
        p.hline(
            body.x_range(),
            body.top() - 10.0,
            egui::Stroke::new(1.0, Color32::from_gray(60)),
        );

        // Centred when one column doesn't fill the width.
        let used = cols as f32 * col_w + (cols - 1) as f32 * GAP;
        let left = body.left() + ((body.width() - used * z) * 0.5).max(0.0);
        let at = |x: f32, y: f32| Pos2::new(left + x * z, body.top() + y * z);
        for pl in &pages[stage.page] {
            let (x, y) = (pl.pos.x, pl.pos.y);
            let line = |x: f32, text: &str, look: &chart::TextLook| {
                p.text(at(x, y), Align2::LEFT_TOP, text, look.font(z), look.ink());
            };
            match &pl.item {
                Item::Heading { text, .. } => line(x, text, &look.heading),
                Item::Repeat { text, .. } => line(x, text, &look.repeat),
                Item::Chords { chords, .. } => chords
                    .iter()
                    .for_each(|(dx, name)| line(x + dx, name, &look.chords)),
                Item::Lyric { text, .. } => line(x, text, &look.lyrics),
                Item::Bars { text, .. } => line(x, text, &look.bars),
                Item::Diagrams { .. } => {}
            }
        }

        // Where this is, and what comes next.
        let y = screen.bottom() - 28.0;
        p.text(Pos2::new(screen.left() + margin, y), Align2::LEFT_CENTER, "Arrows, Space or Page Up/Down turn   \u{00B7}   + and \u{2212} text size   \u{00B7}   Esc leaves", FontId::proportional(15.0), Color32::from_gray(120));
        let next = match shown.get(stage.song + 1) {
            Some(n) => format!("Next: {}", n.title),
            None if stage.ended => "End of the set".to_string(),
            None if shown.len() > 1 => "Last song".to_string(),
            None => String::new(),
        };
        let mut place = format!("Page {} of {}", stage.page + 1, pages.len());
        if shown.len() > 1 {
            place = format!(
                "Song {} of {}   \u{00B7}   {place}",
                stage.song + 1,
                shown.len()
            );
        }
        if !next.is_empty() {
            place = format!("{place}   \u{00B7}   {next}");
        }
        p.text(
            Pos2::new(screen.right() - margin, y),
            Align2::RIGHT_CENTER,
            place,
            FontId::proportional(18.0),
            Color32::from_gray(210),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_run_on_into_the_next_song_and_back() {
        // Two songs: the first of two pages, the second of one.
        assert_eq!(turn(0, 0, 2, 2, true), Some((0, 1)));
        assert_eq!(turn(0, 1, 2, 2, true), Some((1, 0)));
        assert_eq!(turn(1, 0, 1, 2, true), None);
        assert_eq!(turn(1, 0, 1, 2, false), Some((0, usize::MAX)));
        assert_eq!(turn(0, 1, 2, 2, false), Some((0, 0)));
        assert_eq!(turn(0, 0, 2, 2, false), None);
    }

    #[test]
    fn wide_screens_get_two_columns() {
        assert_eq!(columns(400.0), (1, 400.0));
        assert_eq!(columns(590.0), (1, MAX_COLUMN));
        assert_eq!(columns(740.0), (2, 350.0));
    }
}
