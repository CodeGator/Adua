//! The ribbon: a row of tabs with the commands of the tab shown under it, and the File
//! backstage, which takes the place of the old File menu.
//!
//! Each tab is one of the old menus. A tab's own commands are laid out in groups of big
//! buttons; whatever a tab has no buttons for yet is still there under its "More" button, which
//! opens the old menu, so nothing is lost while the tabs are filled in one by one.

use super::{App, Pending};
use egui::{Color32, Context, FontId, Key, Rect, Response, RichText, Sense, Ui, Vec2};

/// The body of the ribbon, and the selected tab that joins it.
const BODY_BG: Color32 = Color32::from_rgb(58, 63, 76);
/// How tall the body is: a big button, a group name and the margins.
const BODY_H: f32 = 84.0;

/// The ribbon's tabs, one for each of the old menus after File.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub(super) enum Tab {
    #[default]
    Edit,
    Track,
    Bar,
    Note,
    Effects,
    Section,
    Tools,
    Sound,
    View,
    Markup,
    Window,
    Help,
}

impl Tab {
    const ALL: [Tab; 12] = [
        Tab::Edit,
        Tab::Track,
        Tab::Bar,
        Tab::Note,
        Tab::Effects,
        Tab::Section,
        Tab::Tools,
        Tab::Sound,
        Tab::View,
        Tab::Markup,
        Tab::Window,
        Tab::Help,
    ];

    /// The tabs while a chord chart shows: only what works for charts.
    const CHART: [Tab; 5] = [Tab::Edit, Tab::Section, Tab::View, Tab::Tools, Tab::Help];
    /// The tabs of the start screen when no file is open.
    const BARE: [Tab; 2] = [Tab::Tools, Tab::Help];

    fn name(self) -> &'static str {
        match self {
            Tab::Edit => "Edit",
            Tab::Track => "Track",
            Tab::Bar => "Bar",
            Tab::Note => "Note",
            Tab::Effects => "Effects",
            Tab::Section => "Section",
            Tab::Tools => "Tools",
            Tab::Sound => "Sound",
            Tab::View => "View",
            Tab::Markup => "Markup",
            Tab::Window => "Window",
            Tab::Help => "Help",
        }
    }
}

/// What the File backstage shows beside its list.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Page {
    #[default]
    Nothing,
    Template,
    Recent,
    Import,
    Export,
}

/// The ribbon's state.
#[derive(Default)]
pub(super) struct Ribbon {
    tab: Tab,
    /// Only the tab names show; a click on a tab shows its commands until the next click away.
    minimized: bool,
    /// The File backstage is open.
    backstage: bool,
    page: Page,
    /// How wide each group of a tab is when shown in full, as last drawn (by tab and by
    /// whether it is the chart's).
    widths: std::collections::HashMap<(Tab, bool), Vec<f32>>,
}

/// A big button: an icon over its name, as wide as the name needs.
pub(super) fn big(ui: &mut Ui, icon: &str, label: &str, on: bool) -> Response {
    big_lit(ui, icon, label, on, false)
}

/// A big button that stays lit while what it switches is on.
pub(super) fn big_lit(ui: &mut Ui, icon: &str, label: &str, on: bool, lit: bool) -> Response {
    let color = if on {
        Color32::from_gray(228)
    } else {
        Color32::from_gray(110)
    };
    let small = FontId::proportional(11.5);
    let name = ui.painter().layout_no_wrap(label.to_owned(), small, color);
    let size = Vec2::new((name.size().x + 12.0).max(54.0), 58.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if lit {
        ui.painter()
            .rect_filled(rect, 4.0, Color32::from_rgb(52, 108, 190));
    } else if on && resp.hovered() {
        let fill = if resp.is_pointer_button_down_on() {
            Color32::from_rgb(40, 44, 54)
        } else {
            Color32::from_rgb(74, 80, 96)
        };
        ui.painter().rect_filled(rect, 4.0, fill);
    }
    ui.painter().text(
        egui::pos2(rect.center().x, rect.top() + 21.0),
        egui::Align2::CENTER_CENTER,
        icon,
        FontId::proportional(26.0),
        color,
    );
    ui.painter().galley(
        egui::pos2(
            rect.center().x - name.size().x * 0.5,
            rect.bottom() - 6.0 - name.size().y,
        ),
        name,
        color,
    );
    resp
}

/// A big button that opens a menu of its own.
pub(super) fn big_menu(ui: &mut Ui, icon: &str, label: &str, on: bool, menu: impl FnOnce(&mut Ui)) {
    let resp = big(ui, icon, label, on);
    egui::Popup::menu(&resp).show(|ui| {
        ui.set_min_width(200.0);
        menu(ui);
    });
}

/// How wide a group is once it has folded into a single button.
const FOLDED_W: f32 = 70.0;

/// The groups of the tab being drawn, and which of them are folded into a button of their own
/// because the window is too narrow for them all, as in Office: the last ones fold first.
#[derive(Default)]
pub(super) struct Groups {
    /// How wide each group is in full.
    widths: Vec<f32>,
    folded: Vec<bool>,
    next: usize,
}

impl Groups {
    /// Which of groups this wide fold to fit in `room`.
    fn plan(widths: &[f32], room: f32) -> Vec<bool> {
        let mut folded = vec![false; widths.len()];
        let mut total: f32 = widths.iter().sum();
        for i in (0..widths.len()).rev() {
            if total <= room {
                break;
            }
            total -= (widths[i] - FOLDED_W).max(0.0);
            folded[i] = true;
        }
        folded
    }

    /// A group of buttons with its name under them, and a line after it. Folded, it is one
    /// button with the group's icon and name that opens the buttons.
    pub(super) fn group(&mut self, ui: &mut Ui, name: &str, icon: &str, add: impl FnOnce(&mut Ui)) {
        let i = self.next;
        self.next += 1;
        if self.widths.len() <= i {
            self.widths.resize(i + 1, 0.0);
        }
        if self.folded.get(i).copied().unwrap_or(false) {
            let resp = big(ui, icon, &format!("{name} \u{25BE}"), true);
            egui::Popup::menu(&resp).show(|ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    add(ui);
                });
            });
            ui.separator();
            return;
        }
        let from = ui.cursor().min.x;
        ui.vertical(|ui| {
            let font = FontId::proportional(11.0);
            let galley =
                ui.painter()
                    .layout_no_wrap(name.to_owned(), font.clone(), Color32::from_gray(165));
            ui.set_min_width(galley.size().x + 8.0);
            let used = ui
                .horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    add(ui);
                })
                .response
                .rect;
            let (r, _) = ui.allocate_exact_size(
                Vec2::new(used.width().max(galley.size().x), 14.0),
                Sense::hover(),
            );
            let at = egui::pos2(used.center().x, r.center().y);
            ui.painter().text(
                at,
                egui::Align2::CENTER_CENTER,
                name,
                font,
                Color32::from_gray(165),
            );
        });
        ui.separator();
        self.widths[i] = ui.cursor().min.x - from;
    }
}

/// The backstage's list while it is drawn: its buttons, and what they decided.
pub(super) struct BackstageList {
    pub(super) page: Page,
    /// A command ran: the backstage closes.
    pub(super) done: bool,
}

impl BackstageList {
    /// A command in the list; true when it is clicked.
    pub(super) fn run(&mut self, ui: &mut Ui, label: &str, on: bool) -> bool {
        ui.add_enabled(
            on,
            egui::Button::new(RichText::new(label).size(14.5))
                .frame(false)
                .min_size(Vec2::new(ui.available_width(), 30.0)),
        )
        .clicked()
    }

    /// An entry that shows a list of its own on the right.
    pub(super) fn show(&mut self, ui: &mut Ui, label: &str, page: Page, on: bool) {
        if self.run(ui, &format!("{label}   \u{25B8}"), on) {
            self.page = page;
        }
    }
}

impl Ribbon {
    /// The name of the tab showing (for the tests).
    #[cfg(test)]
    pub(super) fn tab_name(&self) -> &'static str {
        self.tab.name()
    }

    /// Pictures for checks: the tab of that name (`ribbonbar`, `ribbonnote`, `ribbontrack`).
    pub(super) fn show_tab(&mut self, name: &str) {
        self.tab = match name {
            "ribbonbar" => Tab::Bar,
            "ribbonnote" => Tab::Note,
            "ribboneffects" => Tab::Effects,
            "ribbonsection" => Tab::Section,
            "ribbonview" => Tab::View,
            "ribbonmarkup" => Tab::Markup,
            "ribbonsound" => Tab::Sound,
            "ribbontools" => Tab::Tools,
            "ribbonhelp" => Tab::Help,
            "ribbonwindow" => Tab::Window,
            _ => Tab::Track,
        };
    }

    /// Pictures for checks: the backstage open, on the page of that name if it has one.
    pub(super) fn show_backstage(&mut self, name: &str) {
        self.backstage = true;
        self.page = match name {
            "importmenu" => Page::Import,
            "exportmenu" => Page::Export,
            _ => Page::Nothing,
        };
    }
}

impl App {
    /// The tab strip and the tab shown under it: the score's, the chord chart's, or the start
    /// screen's.
    pub(super) fn ribbon_ui(&mut self, ui: &mut Ui) {
        let home = self.browse.show;
        // In markup mode only the Markup tab is live (see `markup_mode_ui`).
        let marking = self.marking();
        if marking {
            self.ribbon.tab = Tab::Markup;
            self.ribbon.minimized = false;
        }
        // The start screen has no song to work on, whether or not files are open behind it: only
        // File, Tools and Help.
        let chart = self.doc.chart.is_some() && !home;
        let tabs: &[Tab] = if home {
            &Tab::BARE
        } else if chart {
            &Tab::CHART
        } else {
            &Tab::ALL
        };
        // The tab shown. The bare start screen shows none until one is clicked.
        let shown = if tabs.contains(&self.ribbon.tab) {
            Some(self.ribbon.tab)
        } else if home {
            None
        } else {
            Some(tabs[0])
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            // File opens the backstage instead of showing commands.
            if tab_label(ui, "File", self.ribbon.backstage).clicked() {
                self.ribbon.backstage = !self.ribbon.backstage;
            }
            for &tab in tabs {
                let lit = shown == Some(tab) && !self.ribbon.backstage;
                let resp = ui
                    .add_enabled_ui(!marking || tab == Tab::Markup, |ui| {
                        tab_label(ui, tab.name(), lit)
                    })
                    .inner;
                if resp.clicked() {
                    self.ribbon.backstage = false;
                    if shown == Some(tab) {
                        // A second click on the open tab folds the ribbon up, and again opens it.
                        self.ribbon.minimized = !self.ribbon.minimized;
                    } else {
                        self.ribbon.tab = tab;
                        self.ribbon.minimized = false;
                    }
                }
            }
        });
        let Some(tab) = shown else { return };
        if self.ribbon.minimized || self.ribbon.backstage {
            return;
        }
        egui::Frame::new()
            .fill(BODY_BG)
            .inner_margin(egui::Margin::symmetric(6, 3))
            .show(ui, |ui| {
                ui.set_min_height(BODY_H);
                ui.set_width(ui.available_width());
                let room = ui.available_width();
                // The groups that fit in full show in full; the rest fold, last first.
                let key = (tab, chart);
                let widths = self.ribbon.widths.remove(&key).unwrap_or_default();
                let mut g = Groups {
                    folded: Groups::plan(&widths, room),
                    widths,
                    next: 0,
                };
                // A window too narrow even for that scrolls the groups sideways.
                egui::ScrollArea::horizontal()
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            match (chart, tab) {
                                (true, Tab::Edit) => self.chart_edit_groups(ui, &mut g),
                                (true, Tab::Section) => self.chart_section_groups(ui, &mut g),
                                (true, Tab::View) => self.chart_view_groups(ui, &mut g),
                                (true, Tab::Tools) => self.chart_tools_groups(ui, &mut g),
                                (_, Tab::Help) => self.help_groups(ui, &mut g, chart),
                                (_, Tab::Edit) => self.edit_groups(ui, &mut g),
                                (_, Tab::Track) => self.track_groups(ui, &mut g),
                                (_, Tab::Bar) => self.bar_groups(ui, &mut g),
                                (_, Tab::Note) => self.note_groups(ui, &mut g),
                                (_, Tab::Effects) => self.effects_groups(ui, &mut g),
                                (_, Tab::Section) => self.section_groups(ui, &mut g),
                                (_, Tab::View) => self.view_groups(ui, &mut g),
                                (_, Tab::Markup) => self.markup_group(ui, &mut g),
                                (_, Tab::Sound) => self.sound_groups(ui, &mut g),
                                (_, Tab::Tools) => self.tools_groups(ui, &mut g),
                                (_, Tab::Window) => self.window_groups(ui, &mut g),
                            }
                        });
                    });
                // If measuring changed what fits, draw again at once with the new plan.
                if Groups::plan(&g.widths, room) != g.folded {
                    ui.ctx().request_repaint();
                }
                self.ribbon.widths.insert(key, g.widths);
            });
    }

    /// The File backstage: the whole window below the ribbon, with File's commands in a list
    /// on the left and, for the ones that have a list of their own, that list on the right.
    pub(super) fn backstage_ui(&mut self, ctx: &Context, top: f32) {
        if !self.ribbon.backstage {
            return;
        }
        let full = ctx.content_rect();
        let area = Rect::from_min_max(egui::pos2(full.left(), top), full.right_bottom());
        egui::Area::new(egui::Id::new("backstage"))
            .order(egui::Order::Foreground)
            .fixed_pos(area.min)
            .show(ctx, |ui| {
                ui.set_clip_rect(area);
                let (rect, _) = ui.allocate_exact_size(area.size(), Sense::click_and_drag());
                ui.painter()
                    .rect_filled(rect, 0.0, Color32::from_rgb(40, 43, 52));
                let list = Rect::from_min_size(rect.min, Vec2::new(230.0, rect.height()));
                ui.painter()
                    .rect_filled(list, 0.0, Color32::from_rgb(28, 30, 36));
                let pane = Rect::from_min_max(
                    egui::pos2(list.right() + 24.0, rect.top() + 16.0),
                    rect.right_bottom(),
                );
                ui.scope_builder(
                    egui::UiBuilder::new().max_rect(list.shrink2(Vec2::new(8.0, 10.0))),
                    |ui| {
                        self.backstage_list(ui);
                    },
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(pane), |ui| {
                    ui.set_width(pane.width().min(360.0));
                    self.backstage_pane(ui);
                });
                if ctx.input(|i| i.key_pressed(Key::Escape)) {
                    self.ribbon.backstage = false;
                }
            });
    }

    /// The backstage's list of commands: the chart's or the score's.
    fn backstage_list(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.style_mut().spacing.button_padding = Vec2::new(10.0, 6.0);
        let mut list = BackstageList {
            page: self.ribbon.page,
            done: false,
        };
        if self.doc.chart.is_some() && !self.browse.show {
            self.chart_backstage_list(ui, &mut list);
        } else {
            self.score_backstage_list(ui, &mut list);
        }
        self.ribbon.page = list.page;
        if list.done {
            self.ribbon.backstage = false;
        }
    }

    /// The score's File commands.
    fn score_backstage_list(&mut self, ui: &mut Ui, list: &mut BackstageList) {
        let song = !self.browse.show;
        if list.run(ui, "New", true) {
            self.request(Pending::New);
            list.done = true;
        }
        if list.run(ui, "New Chord Chart", true) {
            self.request(Pending::NewChart);
            list.done = true;
        }
        list.show(ui, "New from Template", Page::Template, true);
        if list.run(ui, "Open...", true) {
            self.request(Pending::Open);
            list.done = true;
        }
        list.show(ui, "Open Recent", Page::Recent, true);
        if list.run(ui, "Browse", true) {
            self.browse.show = true;
            list.done = true;
        }
        ui.separator();
        if list.run(ui, "Save", song) {
            self.save(false);
            list.done = true;
        }
        if list.run(ui, "Save As...", song) {
            self.save(true);
            list.done = true;
        }
        if list.run(ui, "Save As Template...", song) {
            self.save_as_template();
            list.done = true;
        }
        if list.run(
            ui,
            "Open Containing Folder",
            song && self.doc.path.is_some(),
        ) {
            self.open_containing_folder();
            list.done = true;
        }
        if list.run(ui, "Close", song) {
            self.request(Pending::Close);
            list.done = true;
        }
        ui.separator();
        list.show(ui, "Import", Page::Import, true);
        list.show(ui, "Export", Page::Export, song);
        if list.run(ui, "Batch Converter...", true) {
            self.open_batch();
            list.done = true;
        }
        if list.run(ui, "Print...", song) {
            self.print_song();
            list.done = true;
        }
        ui.separator();
        if list.run(ui, "Stylesheet...", song) {
            self.open_stylesheet();
            list.done = true;
        }
        if list.run(ui, "Preferences...", true) {
            self.open_prefs();
            list.done = true;
        }
        if list.run(ui, "Quit", true) {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// The list beside the backstage's list: templates, recent files, or what can be imported
    /// or exported.
    fn backstage_pane(&mut self, ui: &mut Ui) {
        let page = self.ribbon.page;
        let title = match page {
            Page::Nothing => return,
            Page::Template => "New from Template",
            Page::Recent => "Open Recent",
            Page::Import => "Import",
            Page::Export => "Export",
        };
        ui.label(RichText::new(title).size(20.0));
        ui.add_space(8.0);
        ui.style_mut().visuals.button_frame = false;
        egui::ScrollArea::vertical().show(ui, |ui| match page {
            Page::Nothing => {}
            Page::Template => {
                for (i, name) in super::home::TEMPLATES.iter().enumerate() {
                    if ui.button(*name).clicked() {
                        self.request(Pending::Template(i));
                    }
                }
                ui.separator();
                for p in Self::user_templates() {
                    let name = p
                        .file_stem()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_default();
                    if ui.button(name).clicked() {
                        self.open_template_file(p);
                    }
                }
                if ui.button("Open My Templates Folder").clicked() {
                    self.open_templates_folder();
                }
            }
            Page::Recent => {
                if self.recent.is_empty() {
                    ui.label(RichText::new("No recent files").weak());
                }
                for p in self.recent.clone() {
                    let name = p
                        .file_name()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_default();
                    if ui
                        .button(name)
                        .on_hover_text(p.display().to_string())
                        .clicked()
                    {
                        self.open_path(p);
                    }
                }
            }
            Page::Import | Page::Export if self.doc.chart.is_some() && !self.browse.show => {
                self.chart_backstage_page(ui, page)
            }
            Page::Import => self.import_menu(ui),
            Page::Export => self.export_menu(ui),
        });
        // Choosing something is the end of the backstage: its window or dialog takes over.
        let clicked = ui.input(|i| i.pointer.any_released())
            && ui.rect_contains_pointer(ui.max_rect())
            && ui.ctx().input(|i| i.pointer.primary_released());
        if clicked {
            self.ribbon.backstage = false;
        }
    }
}

/// A tab name in the strip: lit while its tab is shown, joined to the body below it.
fn tab_label(ui: &mut Ui, name: &str, lit: bool) -> Response {
    let font = FontId::proportional(14.0);
    let galley = ui
        .painter()
        .layout_no_wrap(name.to_owned(), font.clone(), Color32::WHITE);
    let size = Vec2::new(galley.size().x + 22.0, 26.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if lit {
        ui.painter().rect_filled(
            rect,
            egui::CornerRadius {
                nw: 5,
                ne: 5,
                sw: 0,
                se: 0,
            },
            BODY_BG,
        );
    } else if resp.hovered() {
        ui.painter().rect_filled(
            rect.shrink2(Vec2::new(0.0, 2.0)),
            4.0,
            Color32::from_rgb(50, 54, 64),
        );
    }
    let color = if lit {
        Color32::WHITE
    } else {
        Color32::from_gray(200)
    };
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        name,
        font,
        color,
    );
    resp
}
