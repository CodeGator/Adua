//! The first-run tour: a short, passive walk through the parts of the window a new person needs
//! first. It dims the window, cuts a spotlight round the part being described and puts a card
//! beside it, with Back, Next and Skip.
//!
//! The parts of the window say where they are: while the tour is on, the code that draws each one
//! calls `Tour::anchor` with its rectangle, so the tour never has to know about layout. A part that
//! is not on the screen (a panel the person closed, say) has no rectangle, and its card is shown in
//! the middle of the window instead, so a step is never lost.
//!
//! The tour is shown once, at the first start (`Prefs::tour_seen`), and again whenever Help > Take
//! the Tour or the command palette asks. Raise [`VERSION`] when a release adds something big
//! enough to show to people who have already seen it.

use super::{App, Pending};
use egui::{Align2, Color32, Pos2, Rect, RichText, Stroke, Vec2};
use std::collections::HashMap;

/// The tour's version: people who last saw an older one are shown it again.
pub const VERSION: u32 = 2;

/// A part of the window a step can point at.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Target {
    /// The start screen's New, Open and chord chart buttons, and its lists.
    StartScreen,
    /// The ribbon: its tabs and the commands of the tab shown.
    Ribbon,
    Score,
    Palette,
    /// Play, loop, metronome and speed in the toolbar.
    Transport,
    Tracks,
    /// The instrument views (not drawn anywhere now, so the card is centred).
    Views,
}

/// Which screen a step needs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Screen {
    Start,
    Score,
}

struct Step {
    screen: Screen,
    target: Option<Target>,
    title: &'static str,
    /// What the card says. `{palette}` is the command palette's key.
    body: &'static str,
}

const STEPS: [Step; 10] = [
    Step {
        screen: Screen::Start,
        target: None,
        title: "Welcome to Adua",
        body: "Adua writes, edits and plays music in tablature and standard notation, and makes chord charts.\n\nThis tour takes about a minute. You can leave it at any time with Esc, and bring it back from the Help tab.",
    },
    Step {
        screen: Screen::Start,
        target: Some(Target::StartScreen),
        title: "Start here",
        body: "Start a new song or chord chart, or open a song you already have: Adua reads Guitar Pro, MusicXML, MIDI and text tab files.\n\nBelow, your recent files, the templates and some examples are one click away.",
    },
    Step {
        screen: Screen::Score,
        target: Some(Target::Ribbon),
        title: "The ribbon",
        body: "Every command is here. File opens the file commands: new, open, save, import, export and print. The other tabs hold what you do to the song, as groups of buttons: Note, Bar, Effects, Track and so on.

Click the open tab again to fold the ribbon up when you want more room.",
    },
    Step {
        screen: Screen::Score,
        target: Some(Target::Score),
        title: "The score",
        body: "This is your song, in notation and tab together. Click a bar or a note to select it, then use the arrow keys to move about and type fret numbers to write.\n\nThis is an example song, so you can look around freely.",
    },
    Step {
        screen: Screen::Score,
        target: Some(Target::Palette),
        title: "The editing palette",
        body: "Everything you can put on a note lives here: durations, rests, bends, slides, dynamics and more. Pick one to apply it to what you have selected.",
    },
    Step {
        screen: Screen::Score,
        target: Some(Target::Transport),
        title: "Play it back",
        body: "Play and pause (Space), loop the selected bars, turn on the metronome or a count-in, and slow a hard passage down. The score shows what is playing as it goes.",
    },
    Step {
        screen: Screen::Score,
        target: Some(Target::Tracks),
        title: "Tracks and the mixer",
        body: "Each instrument in the song is a track. Add more, choose their sounds, and set volume, mute and solo here.",
    },
    Step {
        screen: Screen::Score,
        target: Some(Target::Views),
        title: "Click notes in on the instrument",
        body: "On the View tab, Instruments shows a guitar fretboard, a bass, mandolin or banjo neck, a keyboard or a drum kit. Click on it to add notes, and watch it light up as the song plays.",
    },
    Step {
        screen: Screen::Score,
        target: None,
        title: "Find anything",
        body: "Press {palette} to open the command palette: type a few letters of anything Adua can do, from a technique to a ribbon button, and run it from there.\n\nThe ribbon's tabs and Help > Shortcuts list the rest.",
    },
    Step {
        screen: Screen::Score,
        target: None,
        title: "That's the tour",
        body: "There is more to find: harmony, chord charts, ear training, the tuner, printing and an optional assistant. The User Guide on the Help tab covers all of it.\n\nTake this tour again any time from Help > Take the Tour.",
    },
];

/// Where the tour is, and where the parts of the window were last drawn.
#[derive(Default)]
pub struct Tour {
    /// The step showing, or none when the tour is off.
    step: Option<usize>,
    anchors: HashMap<Target, Rect>,
}

impl Tour {
    pub fn is_on(&self) -> bool {
        self.step.is_some()
    }

    /// Says where a part of the window is. Parts made of several pieces call this for each, and
    /// the tour points at all of them. Costs nothing while the tour is off.
    pub fn anchor(&mut self, target: Target, rect: Rect) {
        if self.step.is_some() {
            self.anchors
                .entry(target)
                .and_modify(|r| *r = r.union(rect))
                .or_insert(rect);
        }
    }
}

/// Room kept between a card and the edge of the window.
const MARGIN: f32 = 12.0;
/// The card's width.
const CARD_W: f32 = 340.0;

impl App {
    /// Jumps to a step (the pictures use it).
    pub(super) fn tour_goto(&mut self, k: usize) {
        self.go_to_tour_step(k);
    }

    /// Starts the tour from its first step, on the start screen.
    pub(super) fn start_tour(&mut self) {
        self.cmdbar.open = false;
        self.tour.anchors.clear();
        self.tour.step = Some(0);
        self.go_to_tour_step(0);
    }

    /// Whether this start should show the tour: only the person's own first run.
    pub(super) fn tour_due(&self) -> bool {
        self.prefs.tour_seen < VERSION
    }

    fn end_tour(&mut self) {
        self.tour.step = None;
        self.tour.anchors.clear();
    }

    /// Shows step `k`, switching to the screen it needs.
    fn go_to_tour_step(&mut self, k: usize) {
        let k = k.min(STEPS.len() - 1);
        self.tour.step = Some(k);
        // The anchors of the screen being left are of no use to the one being shown.
        self.tour.anchors.clear();
        match STEPS[k].screen {
            Screen::Start => self.browse.show = true,
            Screen::Score if self.browse.show => {
                if self.open.tabs.is_empty() {
                    // Nothing is open: an example to point at, which is not anyone's file.
                    self.run_pending(Pending::Demo);
                } else {
                    self.browse.show = false;
                }
            }
            Screen::Score => {}
        }
    }

    /// The keys the tour takes, while it is on. Right, Enter and Down go on, Left and Up go back,
    /// Esc leaves.
    pub(super) fn tour_keys(&mut self, ctx: &egui::Context) {
        use egui::Key;
        let Some(k) = self.tour.step else { return };
        let none = egui::Modifiers::NONE;
        let (next, back, leave) = ctx.input_mut(|i| {
            (
                i.consume_key(none, Key::ArrowRight)
                    | i.consume_key(none, Key::Enter)
                    | i.consume_key(none, Key::ArrowDown),
                i.consume_key(none, Key::ArrowLeft) | i.consume_key(none, Key::ArrowUp),
                i.consume_key(none, Key::Escape),
            )
        });
        // Whatever else was pressed is not for the score behind the tour.
        ctx.input_mut(|i| {
            i.events
                .retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_)))
        });
        if leave {
            self.end_tour();
        } else if next {
            if k + 1 >= STEPS.len() {
                self.end_tour();
            } else {
                self.go_to_tour_step(k + 1);
            }
        } else if back && k > 0 {
            self.go_to_tour_step(k - 1);
        }
    }

    /// Draws the tour over the window, as the last thing of a frame.
    pub(super) fn tour_overlay(&mut self, ctx: &egui::Context) {
        let Some(k) = self.tour.step else { return };
        let step = &STEPS[k];
        let screen = ctx.content_rect();
        // A part that is not on the screen is described in the middle instead.
        let target = step
            .target
            .and_then(|t| self.tour.anchors.get(&t))
            .map(|r| r.intersect(screen))
            .filter(|r| r.is_positive());
        // The anchors are drawn again every frame; clear them so a part that goes away is noticed.
        self.tour.anchors.clear();

        // The dimming, which also keeps clicks from reaching the window behind it.
        let hole = target.map(|r| r.expand(5.0).intersect(screen));
        egui::Area::new(egui::Id::new("tour-dim"))
            .order(egui::Order::Foreground)
            .fixed_pos(screen.min)
            .sense(egui::Sense::click_and_drag())
            .show(ctx, |ui| {
                ui.allocate_rect(screen, egui::Sense::click_and_drag());
                let p = ui.painter();
                let dim = Color32::from_black_alpha(150);
                match hole {
                    Some(h) => {
                        p.rect_filled(
                            Rect::from_min_max(screen.min, Pos2::new(screen.max.x, h.top())),
                            0.0,
                            dim,
                        );
                        p.rect_filled(
                            Rect::from_min_max(Pos2::new(screen.min.x, h.bottom()), screen.max),
                            0.0,
                            dim,
                        );
                        p.rect_filled(
                            Rect::from_min_max(
                                Pos2::new(screen.min.x, h.top()),
                                Pos2::new(h.left(), h.bottom()),
                            ),
                            0.0,
                            dim,
                        );
                        p.rect_filled(
                            Rect::from_min_max(
                                Pos2::new(h.right(), h.top()),
                                Pos2::new(screen.max.x, h.bottom()),
                            ),
                            0.0,
                            dim,
                        );
                        p.rect_stroke(
                            h,
                            6.0,
                            Stroke::new(2.5, super::panels::BLUE),
                            egui::StrokeKind::Outside,
                        );
                    }
                    None => {
                        p.rect_filled(screen, 0.0, dim);
                    }
                }
            });

        let (pos, pivot) = card_place(screen, hole);
        let last = k + 1 == STEPS.len();
        let mut go: Option<isize> = None;
        let body = step.body.replace(
            "{palette}",
            &super::shortcuts::sc(super::shortcuts::Act::CommandPalette),
        );
        egui::Area::new(egui::Id::new("tour-card"))
            .order(egui::Order::Tooltip)
            .fixed_pos(pos)
            .pivot(pivot)
            .constrain_to(screen.shrink(MARGIN))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style())
                    .inner_margin(egui::Margin::same(16))
                    .show(ui, |ui| {
                        ui.set_width(CARD_W - 32.0);
                        ui.label(RichText::new(step.title).size(17.0).strong());
                        ui.add_space(6.0);
                        ui.label(body);
                        ui.add_space(12.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("{} of {}", k + 1, STEPS.len())).weak());
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let label = if last { "Done" } else { "Next" };
                                    if ui
                                        .add(
                                            egui::Button::new(label)
                                                .fill(super::panels::BLUE)
                                                .min_size(Vec2::new(64.0, 26.0)),
                                        )
                                        .clicked()
                                    {
                                        go = Some(1);
                                    }
                                    if k > 0 && ui.button("Back").clicked() {
                                        go = Some(-1);
                                    }
                                    if !last
                                        && ui
                                            .add(egui::Button::new("Skip tour").frame(false))
                                            .clicked()
                                    {
                                        go = Some(isize::MAX);
                                    }
                                },
                            );
                        });
                    });
            });
        match go {
            Some(isize::MAX) => self.end_tour(),
            Some(1) if last => self.end_tour(),
            Some(1) => self.go_to_tour_step(k + 1),
            Some(_) => self.go_to_tour_step(k.saturating_sub(1)),
            None => {}
        }
        ctx.request_repaint();
    }
}

/// Where the card goes and which of its points sits there: beside the spotlight on the side with
/// the most room, or in the middle when there is no spotlight or it fills most of the window.
fn card_place(screen: Rect, hole: Option<Rect>) -> (Pos2, Align2) {
    let middle = (screen.center(), Align2::CENTER_CENTER);
    let Some(h) = hole else { return middle };
    if h.width() > screen.width() * 0.6 && h.height() > screen.height() * 0.6 {
        return (h.center(), Align2::CENTER_CENTER);
    }
    let (below, above) = (screen.bottom() - h.bottom(), h.top() - screen.top());
    let (right, left) = (screen.right() - h.right(), h.left() - screen.left());
    // The card is about 240 high with its longest text.
    let x = h.center().x.clamp(
        screen.left() + CARD_W * 0.5 + MARGIN,
        screen.right() - CARD_W * 0.5 - MARGIN,
    );
    let y = h
        .center()
        .y
        .clamp(screen.top() + 140.0, screen.bottom() - 140.0);
    if below >= 270.0 {
        (Pos2::new(x, h.bottom() + MARGIN), Align2::CENTER_TOP)
    } else if above >= 270.0 {
        (Pos2::new(x, h.top() - MARGIN), Align2::CENTER_BOTTOM)
    } else if right >= CARD_W + 2.0 * MARGIN {
        (Pos2::new(h.right() + MARGIN, y), Align2::LEFT_CENTER)
    } else if left >= CARD_W + 2.0 * MARGIN {
        (Pos2::new(h.left() - MARGIN, y), Align2::RIGHT_CENTER)
    } else {
        // Nothing beside it has room: over the spotlight, which is large.
        (h.center(), Align2::CENTER_CENTER)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_has_words_and_the_last_one_is_not_a_spotlight() {
        for s in &STEPS {
            assert!(!s.title.is_empty() && !s.body.is_empty());
        }
        assert!(STEPS.last().unwrap().target.is_none());
        assert_eq!(
            STEPS[0].screen,
            Screen::Start,
            "the tour begins on the start screen"
        );
    }

    #[test]
    fn the_card_goes_where_there_is_room() {
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(1200.0, 800.0));
        let toolbar = Rect::from_min_size(Pos2::new(400.0, 40.0), Vec2::new(400.0, 30.0));
        let (pos, pivot) = card_place(screen, Some(toolbar));
        assert_eq!(pivot, Align2::CENTER_TOP);
        assert!(pos.y > toolbar.bottom());
        let strip = Rect::from_min_size(Pos2::new(0.0, 600.0), Vec2::new(1200.0, 200.0));
        assert_eq!(card_place(screen, Some(strip)).1, Align2::CENTER_BOTTOM);
        assert_eq!(card_place(screen, None).1, Align2::CENTER_CENTER);
    }
}
