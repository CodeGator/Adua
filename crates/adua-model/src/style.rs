//! The stylesheet: how a score looks on the page and on screen (page size and
//! margins, spacing, staves, header and footer texts, fonts and notation
//! choices). Every song carries one; it is saved with the song. Ready-made
//! styles (Rock, Classic, Jazz) can be applied, and styles can be saved to and
//! loaded from files.

use serde::{Deserialize, Serialize};

/// Page units per millimetre (an A4 page is 820 units wide).
pub const MM: f32 = 820.0 / 210.0;
/// Page units per typographic point.
pub const PT: f32 = MM * 25.4 / 72.0;
/// Staff space (mm) at which the score is drawn at its natural size.
pub const BASE_PROPORTION: f32 = 1.9;

/// Fonts offered in the font lists: the name shown and the files for regular,
/// bold, italic and bold italic. Missing files fall back to the interface font.
pub const FONTS: [(&str, [&str; 4]); 9] = [
    (
        "Times New Roman",
        ["times.ttf", "timesbd.ttf", "timesi.ttf", "timesbi.ttf"],
    ),
    (
        "Arial",
        ["arial.ttf", "arialbd.ttf", "ariali.ttf", "arialbi.ttf"],
    ),
    (
        "Segoe UI",
        [
            "segoeui.ttf",
            "segoeuib.ttf",
            "segoeuii.ttf",
            "segoeuiz.ttf",
        ],
    ),
    (
        "Georgia",
        [
            "georgia.ttf",
            "georgiab.ttf",
            "georgiai.ttf",
            "georgiaz.ttf",
        ],
    ),
    (
        "Verdana",
        [
            "verdana.ttf",
            "verdanab.ttf",
            "verdanai.ttf",
            "verdanaz.ttf",
        ],
    ),
    (
        "Courier New",
        ["cour.ttf", "courbd.ttf", "couri.ttf", "courbi.ttf"],
    ),
    (
        "Comic Sans MS",
        ["comic.ttf", "comicbd.ttf", "comici.ttf", "comicz.ttf"],
    ),
    (
        "Segoe Print",
        ["segoepr.ttf", "segoeprb.ttf", "segoepr.ttf", "segoeprb.ttf"],
    ),
    (
        "Ink Free",
        ["Inkfree.ttf", "Inkfree.ttf", "Inkfree.ttf", "Inkfree.ttf"],
    ),
];

/// The handwritten font standing in for Guitar Pro's own jazz font.
pub const JAZZ_FONT: &str = "Ink Free";

/// The names of the four font styles, in the order of `FontSpec::style_index`.
pub const STYLE_NAMES: [&str; 4] = ["Regular", "Bold", "Italic", "Bold Italic"];

/// A font as the stylesheet gives it.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct FontSpec {
    /// The font family's name.
    pub family: String,
    /// Size in points.
    pub size: f32,
    /// Bold.
    pub bold: bool,
    /// Italic.
    pub italic: bool,
}

impl Default for FontSpec {
    fn default() -> Self {
        FontSpec::new("Times New Roman", 10.0, false, false)
    }
}

impl FontSpec {
    /// A font of a family, size and style.
    pub fn new(family: &str, size: f32, bold: bool, italic: bool) -> FontSpec {
        FontSpec {
            family: family.into(),
            size,
            bold,
            italic,
        }
    }
    /// The style's place in `STYLE_NAMES`.
    pub fn style_index(&self) -> usize {
        self.bold as usize + 2 * self.italic as usize
    }
    /// Sets bold and italic from a place in `STYLE_NAMES`.
    pub fn set_style_index(&mut self, k: usize) {
        self.bold = k & 1 != 0;
        self.italic = k & 2 != 0;
    }
}

/// One line of the header or footer: shown or not, its text with tokens such as
/// %TITLE%, where it sits and its font.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct HeaderItem {
    /// What the line is called in the stylesheet window.
    pub name: String,
    /// Whether it is shown.
    pub on: bool,
    /// Its text, which may hold tokens.
    pub text: String,
    /// 0 left, 1 centre, 2 right.
    pub align: u8,
    /// Its font.
    pub font: FontSpec,
}

impl Default for HeaderItem {
    fn default() -> Self {
        HeaderItem {
            name: String::new(),
            on: false,
            text: String::new(),
            align: 1,
            font: FontSpec::default(),
        }
    }
}

fn hi(name: &str, on: bool, text: &str, align: u8, font: FontSpec) -> HeaderItem {
    HeaderItem {
        name: name.into(),
        on,
        text: text.into(),
        align,
        font,
    }
}

/// A playing-technique label: its words and font.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
#[derive(Default)]
pub struct SymbolLabel {
    /// The technique.
    pub name: String,
    /// The words written on the score.
    pub text: String,
    /// Their font.
    pub font: FontSpec,
}

/// Symbol labels, in the order of `Stylesheet::symbols`.
pub const SYM_LET_RING: usize = 0;
/// The place of the palm mute label.
pub const SYM_PALM_MUTE: usize = 1;
/// The place of the slide label.
pub const SYM_SLIDE: usize = 2;
/// The place of the hammer-on label.
pub const SYM_HAMMER: usize = 3;
/// The place of the pull-off label.
pub const SYM_PULL: usize = 4;
/// The place of the slap label.
pub const SYM_SLAP: usize = 5;
/// The place of the pop label.
pub const SYM_POP: usize = 6;
/// The place of the pick scrape label.
pub const SYM_SCRAPE: usize = 7;
/// The place of the rasgueado label.
pub const SYM_RASG: usize = 8;
/// The place of the whammy bar label.
pub const SYM_WHAMMY: usize = 9;

/// Page formats: name and size in millimetres (portrait).
pub const PAGE_FORMATS: [(&str, f32, f32); 12] = [
    ("A4", 210.0, 297.0),
    ("A3", 297.0, 420.0),
    ("A5", 148.0, 210.0),
    ("B4", 250.0, 353.0),
    ("B5", 176.0, 250.0),
    ("Letter", 215.9, 279.4),
    ("Legal", 215.9, 355.6),
    ("Tabloid", 279.4, 431.8),
    ("Executive", 184.2, 266.7),
    ("Statement", 139.7, 215.9),
    ("Folio", 210.0, 330.0),
    ("Quarto", 215.0, 275.0),
];

/// How the score looks on the page: its format, spacing, fonts and what is shown.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Stylesheet {
    // ---- Page & score format
    /// Index into PAGE_FORMATS, or PAGE_FORMATS.len() for a custom size.
    pub page_format: usize,
    /// A custom page's width in millimetres.
    pub page_w: f32,
    /// A custom page's height in millimetres.
    pub page_h: f32,
    /// The page is turned on its side.
    pub landscape: bool,
    /// Top margin in millimetres.
    pub margin_top: f32,
    /// Bottom margin in millimetres.
    pub margin_bottom: f32,
    /// Left margin in millimetres.
    pub margin_left: f32,
    /// Right margin in millimetres.
    pub margin_right: f32,
    /// Staff space in millimetres: the size of the music on the page.
    pub proportion: f32,
    /// The size of texts and chord diagrams follows the proportion.
    pub scale_fonts: bool,
    /// Extra room given to longer notes (0 = all notes equally spaced, 1 = very proportional).
    pub rhythm_spacing: f32,
    /// The tuning is shown.
    pub tuning_show: bool,
    /// 0 on top of the score, 1 before each track.
    pub tuning_pos: u8,
    /// 0 name only, 1 name and notes, 2 only strings tuned differently from standard.
    pub tuning_mode: u8,
    /// On top of the score: 0 two columns, 1 on one line.
    pub tuning_cols: u8,
    /// The tuning has a frame round it.
    pub tuning_framed: bool,
    /// 0 Classic, 1 Jazz, 2 Rock.
    pub chord_style: u8,
    /// Chord diagrams are shown at the top of the score.
    pub chords_top: bool,
    /// The size of those diagrams.
    pub chords_top_size: f32,
    /// The space between them, in millimetres.
    pub chords_top_spacing: f32,
    /// Chord diagrams are shown above the staff.
    pub chords_in_score: bool,
    /// The size of those diagrams.
    pub chords_in_score_size: f32,

    // ---- Systems & staves
    /// Staff line thickness in staff spaces.
    pub staff_line: f32,
    /// Extra space between systems, in millimetres.
    pub system_gap: f32,
    /// The first system is indented.
    pub indent_on: bool,
    /// How far, in millimetres.
    pub indent: f32,
    /// Stave lines are shown in slash notation.
    pub slash_lines: bool,
    /// Bar lines are shown in slash notation.
    pub slash_barlines: bool,
    /// Bar lines run through the whole system.
    pub extended_barlines: bool,
    /// The clef is repeated on every system.
    pub clef_each_system: bool,
    /// The time signature is repeated on every system.
    pub time_each_system: bool,
    /// The time signature is shown where a section starts.
    pub time_each_section: bool,
    /// The capo and shifted tunings change the standard notation.
    pub capo_affects_std: bool,
    /// 0 no brackets, 1 join each track's notation and tablature, 2 group similar instruments.
    pub brackets: u8,
    /// Systems are separated by a // sign.
    pub separator: bool,
    /// A single track's name is shown.
    pub name_single: bool,
    /// 0 first system, 1 first system of each page, 2 every system.
    pub name_single_policy: u8,
    /// Track names are shown when there are several.
    pub name_multi: bool,
    /// On which systems, as `name_single_policy`.
    pub name_multi_policy: u8,
    /// 0 full name, 1 short name.
    pub name_first_mode: u8,
    /// 0 vertical, 1 horizontal.
    pub name_first_orient: u8,
    /// On later systems: 0 full name, 1 short name.
    pub name_other_mode: u8,

    // ---- Header & footer
    /// The first page's header.
    pub first_header: Vec<HeaderItem>,
    /// The first page's footer.
    pub first_footer: Vec<HeaderItem>,
    /// The other pages' header.
    pub other_header: Vec<HeaderItem>,
    /// The other pages' footer.
    pub other_footer: Vec<HeaderItem>,

    // ---- Texts & styles
    /// The font of fret numbers.
    pub font_fret: FontSpec,
    /// The font of grace notes.
    pub font_grace: FontSpec,
    /// The font of text.
    pub font_text: FontSpec,
    /// The font of chord names.
    pub font_chord: FontSpec,
    /// The font of the tuning.
    pub font_tuning: FontSpec,
    /// The font of section names.
    pub font_section: FontSpec,
    /// The font of tempo marks.
    pub font_tempo: FontSpec,
    /// The tempo is shown with its decimals.
    pub tempo_decimal: bool,
    /// The font of the timer.
    pub font_timer: FontSpec,
    /// The font of the capo.
    pub font_capo: FontSpec,
    /// The font of barre marks.
    pub font_barre: FontSpec,
    /// The font of a track name written across.
    pub font_track_h: FontSpec,
    /// The font of a track name written upwards.
    pub font_track_v: FontSpec,
    /// The font of lyrics.
    pub font_lyrics: FontSpec,
    /// 0 below the staff, 1 above, 2 hidden.
    pub lyrics_pos: u8,
    /// The font of bar numbers.
    pub font_bar_number: FontSpec,
    /// 0 every bar, 1 first bar of each system, 2 hidden.
    pub bar_numbers: u8,
    /// 0 Classic, 1 Jazz (handwritten look).
    pub symbol_style: u8,
    /// The labels of playing techniques, in the order of the `SYM_*` places.
    pub symbols: Vec<SymbolLabel>,
    /// Technique lines carry on over rests.
    pub lines_over_rests: bool,

    // ---- Notation
    /// Rhythm is left off the tablature when standard notation is shown.
    pub rhythm_hide_with_std: bool,
    /// Rhythm stems run inside the tablature.
    pub rhythm_extend: bool,
    /// Beams cross rests in the tablature.
    pub beams_on_rests: bool,
    /// Half and whole notes are circled in the tablature.
    pub circle_half_whole: bool,
    /// Beams are level in standard notation.
    pub horizontal_beams: bool,
    /// Beams are level in drum notation.
    pub horizontal_beams_drums: bool,
    /// Rhythm in the tablature for voices 1-4: 0 above, 1 below, 2 hidden.
    pub rhythm_voice: [u8; 4],
    /// The tablature shows where an artificial harmonic is touched.
    pub harmonic_string: bool,
    /// An artificial octave harmonic is shown as "." in the tablature.
    pub harmonic_dot: bool,
    /// 4/4 and 2/2 are shown as "C".
    pub common_time_c: bool,
    /// Standard notation shows the pitch a bend reaches.
    pub bend_real_pitch: bool,
    /// Arpeggios have an arrow.
    pub arpeggio_arrow: bool,
    /// A trill's second note is shown.
    pub trill_second: bool,
    /// Tied notes are always shown on the tablature.
    pub tied_in_tab: bool,
    /// Extra space is added for a coda.
    pub coda_space_on: bool,
    /// How much, in millimetres.
    pub coda_space: f32,
    /// Hammer-ons and pull-offs are marked H and P.
    pub hopo_letters: bool,
    /// Their slurs in the tablature avoid the notes.
    pub hopo_avoid: bool,
    /// Their slurs are drawn only on the outer notes of a chord.
    pub hopo_outer: bool,
    /// One slur covers a run of them.
    pub hopo_single: bool,
    /// Slides are marked "sl.".
    pub slide_sl: bool,
    /// Fret numbers of voices 2 to 4 are colored.
    pub color_voices: bool,
    /// Needless rests are left off the standard notation.
    pub hide_useless_rests: bool,
    /// Quarter rests are shown as "-".
    pub dash_quarter_rest: bool,
    /// Dynamics are not shown.
    pub hide_dynamics: bool,
    /// Single notes in slash notation show their fret and string.
    pub slash_fret_string: bool,
    /// Tuplets have brackets.
    pub tuplet_brackets: bool,
    /// The grid spacing of scale diagrams.
    pub scale_grid: f32,
    /// Fingering marks: 0 "T1234", 1 "P1234" (left hand); 0 pimac, 1 pimax, 2 pimae, 3 timao (right hand).
    pub lh_type: u8,
    /// The size of left hand fingering.
    pub lh_scale: f32,
    /// In the staff: 0 above, 1 before the note, 2 below. In the tablature: 0 above, 1 below.
    pub lh_staff: u8,
    /// Left hand fingering in the tablature: 0 above, 1 below.
    pub lh_tab: u8,
    /// Right hand letters: 0 pimac, 1 pimax, 2 pimae, 3 timao.
    pub rh_type: u8,
    /// The size of right hand fingering.
    pub rh_scale: f32,
    /// Right hand fingering in the staff: 0 above, 1 before the note, 2 below.
    pub rh_staff: u8,
    /// Right hand fingering in the tablature: 0 above, 1 below.
    pub rh_tab: u8,
}

impl Default for Stylesheet {
    fn default() -> Self {
        Stylesheet::standard()
    }
}

fn times(size: f32) -> FontSpec {
    FontSpec::new("Times New Roman", size, false, false)
}
fn times_b(size: f32) -> FontSpec {
    FontSpec::new("Times New Roman", size, true, false)
}
fn arial(size: f32) -> FontSpec {
    FontSpec::new("Arial", size, false, false)
}

/// Header items of the first page, in their usual order (Guitar Pro 8's starting values).
fn first_header() -> Vec<HeaderItem> {
    vec![
        hi("Title", true, "%TITLE%", 1, times(25.0)),
        hi("Subtitle", true, "%SUBTITLE%", 1, times(12.0)),
        hi("Artist", true, "%ARTIST%", 1, times_b(12.0)),
        hi("Album", true, "%ALBUM%", 1, times(12.0)),
        hi("Words", true, "Words by %WORDS%", 0, times(10.0)),
        hi("Music", true, "Music by %MUSIC%", 2, times(10.0)),
        hi(
            "Words & Music",
            true,
            "Words & Music by %MUSIC%",
            2,
            times(10.0),
        ),
        hi("Transcriber", false, "Tabbed by %TABBER%", 2, times(10.0)),
    ]
}

fn footer() -> Vec<HeaderItem> {
    vec![
        hi("Copyright", true, "%COPYRIGHT%", 1, times(7.0)),
        hi(
            "Copyright (second line)",
            true,
            "All Rights Reserved - International Copyright Secured",
            1,
            times(7.0),
        ),
        hi("Page number", true, "%PAGE%/%PAGES%", 2, times(8.0)),
    ]
}

/// The following pages: a small "title by artist" line on top.
fn other_header() -> Vec<HeaderItem> {
    let mut v = first_header();
    for it in &mut v {
        it.on = false;
    }
    v[0].on = true;
    v[0].text = "%TITLE% by %ARTIST%".into();
    v[0].font = times(7.0);
    v[0].align = 1;
    v
}

fn symbols(family: &str) -> Vec<SymbolLabel> {
    let s = |name: &str, text: &str, f: FontSpec| SymbolLabel {
        name: name.into(),
        text: text.into(),
        font: f,
    };
    let f = |size: f32, bold: bool, italic: bool| FontSpec::new(family, size, bold, italic);
    vec![
        s("Let Ring", "let ring", f(8.0, false, true)),
        s("Palm Mute", "P.M.", f(8.0, true, false)),
        s("Slide", "sl.", f(6.0, false, true)),
        s("Hammer-On", "H", f(6.0, false, false)),
        s("Pull-Off", "P", f(6.0, false, false)),
        s("Slap", "S", f(6.3, false, false)),
        s("Pop", "P", f(6.3, false, false)),
        s("Pick Scrape", "P.S.", f(8.0, false, false)),
        s("Rasgueado", "rasg.", f(8.0, false, true)),
        s("Whammy Bar Indication", "w/bar", f(8.0, false, false)),
    ]
}

impl Stylesheet {
    /// The look new songs start with: Guitar Pro 8's own starting values.
    pub fn standard() -> Stylesheet {
        Stylesheet {
            page_format: 0,
            page_w: 210.0,
            page_h: 297.0,
            landscape: false,
            margin_top: 15.0,
            margin_bottom: 10.0,
            margin_left: 10.0,
            margin_right: 10.0,
            proportion: BASE_PROPORTION,
            scale_fonts: true,
            rhythm_spacing: 0.5,
            tuning_show: true,
            tuning_pos: 0,
            tuning_mode: 2,
            tuning_cols: 0,
            tuning_framed: false,
            chord_style: 2,
            chords_top: true,
            chords_top_size: 10.0,
            chords_top_spacing: 3.0,
            chords_in_score: false,
            chords_in_score_size: 9.7,
            staff_line: 0.13,
            system_gap: 4.0,
            indent_on: false,
            indent: 0.0,
            slash_lines: true,
            slash_barlines: true,
            extended_barlines: false,
            clef_each_system: true,
            time_each_system: false,
            time_each_section: false,
            capo_affects_std: true,
            brackets: 0,
            separator: false,
            name_single: true,
            name_single_policy: 0,
            name_multi: true,
            name_multi_policy: 1,
            name_first_mode: 1,
            name_first_orient: 0,
            name_other_mode: 1,
            first_header: first_header(),
            first_footer: footer(),
            other_header: other_header(),
            other_footer: footer(),
            font_fret: arial(7.0),
            font_grace: arial(5.0),
            font_text: arial(7.0),
            font_chord: times_b(10.0),
            font_tuning: times(8.0),
            font_section: times_b(10.0),
            font_tempo: times_b(10.0),
            tempo_decimal: false,
            font_timer: FontSpec::new("Arial", 8.0, false, false),
            font_capo: times(8.0),
            font_barre: times_b(8.0),
            font_track_h: times_b(10.0),
            font_track_v: times(8.0),
            font_lyrics: times(6.0),
            lyrics_pos: 0,
            font_bar_number: times(6.0),
            bar_numbers: 0,
            symbol_style: 0,
            symbols: symbols("Times New Roman"),
            lines_over_rests: true,
            rhythm_hide_with_std: true,
            rhythm_extend: true,
            beams_on_rests: false,
            circle_half_whole: true,
            horizontal_beams: false,
            horizontal_beams_drums: true,
            rhythm_voice: [1, 1, 2, 2],
            harmonic_string: true,
            harmonic_dot: false,
            common_time_c: false,
            bend_real_pitch: true,
            arpeggio_arrow: true,
            trill_second: true,
            tied_in_tab: false,
            coda_space_on: true,
            coda_space: 6.0,
            hopo_letters: true,
            hopo_avoid: true,
            hopo_outer: true,
            hopo_single: true,
            slide_sl: true,
            color_voices: false,
            hide_useless_rests: true,
            dash_quarter_rest: false,
            hide_dynamics: false,
            slash_fret_string: false,
            tuplet_brackets: true,
            scale_grid: 2.0,
            lh_type: 0,
            lh_scale: 1.0,
            lh_staff: 1,
            lh_tab: 1,
            rh_type: 0,
            rh_scale: 1.0,
            rh_staff: 1,
            rh_tab: 0,
        }
    }

    // The ready-made styles, as the user guide describes them: the chord
    // diagram notation (Classic, Jazz or Rock) and the musical symbols (Classic
    // or Jazz). Everything else stays as Guitar Pro 8 starts a new file.

    /// Rock: Rock chord diagrams with Classic symbols (Guitar Pro 8's starting look).
    pub fn rock() -> Stylesheet {
        let mut s = Stylesheet::standard();
        s.chord_style = 2;
        s.symbol_style = 0;
        s
    }

    /// Classic, as Guitar Pro 8 sets it (the person's pictures 43-46 of the
    /// Stylesheet window after Options > Apply Classic style).
    pub fn classic() -> Stylesheet {
        let mut s = Stylesheet::standard();
        s.chord_style = 0;
        s.symbol_style = 0;
        // Systems & Staves.
        s.indent_on = true;
        s.indent = 10.0;
        s.brackets = 2;
        s.separator = true;
        // Header: bigger title lines; the words line is just the name; transcriber shown.
        let sizes = [36.0, 21.0, 24.0, 15.0, 15.0, 12.0, 11.0, 11.0];
        for (it, size) in s.first_header.iter_mut().zip(sizes) {
            it.font = times(size);
        }
        s.first_header[4].text = "%WORDS%".into();
        s.first_header[4].align = 1;
        s.first_header[7].on = true;
        // Texts & Styles.
        s.font_fret = arial(7.0);
        s.font_grace = arial(5.0);
        s.font_text = arial(8.0);
        s.font_chord = times(9.0);
        s.font_tuning = times(9.0);
        s.font_section = times_b(14.0);
        s.font_tempo = times(11.0);
        s.font_timer = arial(9.0);
        s.font_capo = times(9.0);
        s.font_barre = times(9.0);
        s.font_track_h = times(12.0);
        s.font_track_v = times(9.0);
        s.font_lyrics = times(9.0);
        s.font_bar_number = times(7.0);
        s.lines_over_rests = true;
        // Notation.
        s.rhythm_hide_with_std = true;
        s.rhythm_extend = true;
        s.beams_on_rests = false;
        s.circle_half_whole = false;
        s.horizontal_beams = true;
        s.horizontal_beams_drums = true;
        s.rhythm_voice = [1, 0, 2, 2];
        s.harmonic_string = false;
        s.harmonic_dot = false;
        s.common_time_c = true;
        s.bend_real_pitch = false;
        s.arpeggio_arrow = true;
        s.trill_second = true;
        s.tied_in_tab = false;
        s.coda_space_on = true;
        s.coda_space = 6.0;
        s.hopo_letters = false;
        s.hopo_avoid = true;
        s.hopo_outer = true;
        s.hopo_single = true;
        s.slide_sl = false;
        s.color_voices = false;
        s.hide_useless_rests = true;
        s.dash_quarter_rest = false;
        s.hide_dynamics = false;
        s.slash_fret_string = false;
        s.tuplet_brackets = true;
        s.scale_grid = 2.0;
        s.lh_type = 1;
        s.lh_scale = 1.0;
        s.lh_staff = 1;
        s.lh_tab = 0;
        s.rh_type = 0;
        s.rh_scale = 1.0;
        s.rh_staff = 0;
        s.rh_tab = 1;
        s
    }

    /// Jazz, as Guitar Pro 8 sets it (the person's pictures 47-50 after
    /// Options > Apply Jazz style). Guitar Pro uses its own handwritten font
    /// there, which isn't on this computer; Windows' "Ink Free" stands in.
    pub fn jazz() -> Stylesheet {
        let mut s = Stylesheet::standard();
        let hand = |size: f32| FontSpec::new(JAZZ_FONT, size, false, false);
        s.chord_style = 1;
        s.symbol_style = 1;
        // Systems & Staves.
        s.indent_on = false;
        s.clef_each_system = false;
        s.capo_affects_std = false;
        s.brackets = 0;
        s.separator = false;
        s.name_first_mode = 1;
        s.name_first_orient = 1;
        s.name_other_mode = 1;
        // Header & footer, all in the handwritten font.
        let sizes = [36.0, 16.0, 16.0, 14.0, 11.0, 11.0, 11.0, 11.0];
        for (it, size) in s.first_header.iter_mut().zip(sizes) {
            it.font = hand(size);
        }
        for (it, size) in s.first_footer.iter_mut().zip([6.0, 6.0, 7.0]) {
            it.font = hand(size);
        }
        for it in s.other_header.iter_mut().chain(s.other_footer.iter_mut()) {
            it.font.family = JAZZ_FONT.into();
            it.font.bold = false;
            it.font.italic = false;
        }
        // Texts & Styles.
        s.font_fret = hand(7.5);
        s.font_grace = hand(6.0);
        s.font_text = hand(10.0);
        s.font_chord = hand(14.0);
        s.font_tuning = hand(10.0);
        s.font_section = FontSpec::new(JAZZ_FONT, 14.0, true, false);
        s.font_tempo = hand(13.0);
        s.font_timer = hand(10.0);
        s.font_capo = hand(12.0);
        s.font_barre = hand(12.0);
        s.font_track_h = hand(8.0);
        s.font_track_v = hand(8.0);
        s.font_lyrics = hand(7.0);
        s.font_bar_number = hand(7.0);
        s.symbols = symbols(JAZZ_FONT);
        s.lines_over_rests = true;
        // Notation.
        s.rhythm_hide_with_std = true;
        s.rhythm_extend = true;
        s.beams_on_rests = false;
        s.circle_half_whole = false;
        s.horizontal_beams = false;
        s.horizontal_beams_drums = true;
        s.rhythm_voice = [1, 1, 2, 2];
        s.harmonic_string = true;
        s.harmonic_dot = false;
        s.common_time_c = true;
        s.bend_real_pitch = false;
        s.arpeggio_arrow = false;
        s.trill_second = true;
        s.tied_in_tab = false;
        s.coda_space_on = true;
        s.coda_space = 6.0;
        s.hopo_letters = false;
        s.hopo_avoid = true;
        s.hopo_outer = true;
        s.hopo_single = true;
        s.slide_sl = false;
        s.color_voices = false;
        s.hide_useless_rests = true;
        s.dash_quarter_rest = false;
        s.hide_dynamics = true;
        s.slash_fret_string = false;
        s.tuplet_brackets = true;
        s.scale_grid = 2.0;
        s.lh_type = 0;
        s.lh_scale = 1.0;
        s.lh_staff = 1;
        s.lh_tab = 1;
        s.rh_type = 0;
        s.rh_scale = 1.0;
        s.rh_staff = 1;
        s.rh_tab = 0;
        s
    }

    /// Page size in millimetres, turned for landscape.
    pub fn page_mm(&self) -> (f32, f32) {
        let (w, h) = (self.page_w.max(50.0), self.page_h.max(50.0));
        if self.landscape {
            (w.max(h), w.min(h))
        } else {
            (w.min(h), w.max(h))
        }
    }

    /// How much bigger than its natural size the music is drawn.
    pub fn music_scale(&self) -> f32 {
        (self.proportion / BASE_PROPORTION).clamp(0.4, 3.0)
    }

    /// Every text's font.
    fn fonts_mut(&mut self) -> impl Iterator<Item = &mut FontSpec> {
        let named = [
            &mut self.font_fret,
            &mut self.font_grace,
            &mut self.font_text,
            &mut self.font_chord,
            &mut self.font_tuning,
            &mut self.font_section,
            &mut self.font_tempo,
            &mut self.font_timer,
            &mut self.font_capo,
            &mut self.font_barre,
            &mut self.font_track_h,
            &mut self.font_track_v,
            &mut self.font_lyrics,
            &mut self.font_bar_number,
        ];
        let headers = [
            &mut self.first_header,
            &mut self.first_footer,
            &mut self.other_header,
            &mut self.other_footer,
        ];
        named
            .into_iter()
            .chain(headers.into_iter().flatten().map(|h| &mut h.font))
            .chain(self.symbols.iter_mut().map(|s| &mut s.font))
    }

    /// Makes a stylesheet read from a file safe to use (lists of the right length, sane numbers).
    pub fn fixed(mut self) -> Stylesheet {
        let d = Stylesheet::standard();
        // Items a style saved earlier doesn't have yet are added in their usual place.
        let fix = |v: &mut Vec<HeaderItem>, d: &Vec<HeaderItem>| {
            for (k, it) in d.iter().enumerate() {
                if !v.iter().any(|x| x.name == it.name) {
                    v.insert(k.min(v.len()), it.clone());
                }
            }
            v.retain(|x| d.iter().any(|it| it.name == x.name));
        };
        fix(&mut self.first_header, &d.first_header);
        fix(&mut self.first_footer, &d.first_footer);
        fix(&mut self.other_header, &d.other_header);
        fix(&mut self.other_footer, &d.other_footer);
        if self.symbols.len() != d.symbols.len() {
            self.symbols = d.symbols.clone();
        }
        if !self.proportion.is_finite() || self.proportion <= 0.0 {
            self.proportion = d.proportion;
        }
        // Numbers that would ask for an enormous page or text, or none at all.
        let held = |v: &mut f32, usual: f32, least: f32, most: f32| {
            *v = if v.is_finite() {
                v.clamp(least, most)
            } else {
                usual
            }
        };
        held(&mut self.proportion, d.proportion, 0.2, 20.0);
        held(&mut self.page_w, d.page_w, 50.0, 2000.0);
        held(&mut self.page_h, d.page_h, 50.0, 2000.0);
        // Margins leave at least a third of the page.
        let (w, h) = (self.page_w.min(self.page_h), self.page_w.max(self.page_h));
        let (side, end) = if self.landscape {
            (h / 3.0, w / 3.0)
        } else {
            (w / 3.0, h / 3.0)
        };
        held(&mut self.margin_top, d.margin_top, 0.0, end);
        held(&mut self.margin_bottom, d.margin_bottom, 0.0, end);
        held(&mut self.margin_left, d.margin_left, 0.0, side);
        held(&mut self.margin_right, d.margin_right, 0.0, side);
        held(&mut self.rhythm_spacing, d.rhythm_spacing, 0.0, 1.0);
        held(&mut self.chords_top_size, d.chords_top_size, 1.0, 100.0);
        held(
            &mut self.chords_top_spacing,
            d.chords_top_spacing,
            0.0,
            100.0,
        );
        held(
            &mut self.chords_in_score_size,
            d.chords_in_score_size,
            1.0,
            100.0,
        );
        held(&mut self.staff_line, d.staff_line, 0.01, 2.0);
        held(&mut self.system_gap, d.system_gap, 0.0, 200.0);
        held(&mut self.indent, d.indent, 0.0, side);
        held(&mut self.coda_space, d.coda_space, 0.0, 200.0);
        held(&mut self.scale_grid, d.scale_grid, 0.1, 20.0);
        held(&mut self.lh_scale, d.lh_scale, 0.1, 10.0);
        held(&mut self.rh_scale, d.rh_scale, 0.1, 10.0);
        for font in self.fonts_mut() {
            held(&mut font.size, 10.0, 1.0, 200.0);
        }
        self.page_format = self.page_format.min(PAGE_FORMATS.len());
        self
    }
}

/// Song details the header and footer tokens stand for.
pub struct Tokens<'a> {
    /// The title.
    pub title: &'a str,
    /// The subtitle.
    pub subtitle: &'a str,
    /// The artist.
    pub artist: &'a str,
    /// The album.
    pub album: &'a str,
    /// Who wrote the words.
    pub words: &'a str,
    /// Who wrote the music.
    pub music: &'a str,
    /// Who made the tablature.
    pub tabber: &'a str,
    /// The copyright notice.
    pub copyright: &'a str,
    /// The page's number, from 1.
    pub page: usize,
    /// How many pages there are.
    pub pages: usize,
}

/// The placeholders a header or footer may hold.
pub const TOKENS: [&str; 10] = [
    "%TITLE%",
    "%SUBTITLE%",
    "%ARTIST%",
    "%ALBUM%",
    "%WORDS%",
    "%MUSIC%",
    "%TABBER%",
    "%COPYRIGHT%",
    "%PAGE%",
    "%PAGES%",
];

impl Tokens<'_> {
    fn value(&self, tok: &str) -> String {
        match tok {
            "%TITLE%" => self.title.into(),
            "%SUBTITLE%" => self.subtitle.into(),
            "%ARTIST%" => self.artist.into(),
            "%ALBUM%" => self.album.into(),
            "%WORDS%" => self.words.into(),
            "%MUSIC%" => self.music.into(),
            "%TABBER%" => self.tabber.into(),
            "%COPYRIGHT%" => self.copyright.into(),
            "%PAGE%" => self.page.to_string(),
            "%PAGES%" => self.pages.to_string(),
            _ => String::new(),
        }
    }
    /// The text with its tokens filled in; None when a token it uses is empty
    /// (so "Music by" isn't printed without a name).
    pub fn fill(&self, text: &str) -> Option<String> {
        let mut out = text.to_string();
        for tok in TOKENS {
            if out.contains(tok) {
                let v = self.value(tok);
                if v.trim().is_empty() {
                    return None;
                }
                out = out.replace(tok, v.trim());
            }
        }
        (!out.trim().is_empty()).then_some(out)
    }
}

#[cfg(test)]
mod limit_tests {
    use super::*;

    #[test]
    fn sizes_from_a_file_are_held_to_what_can_be_drawn() {
        let mut s = Stylesheet::standard();
        s.page_w = 1e30;
        s.page_h = f32::NAN;
        s.margin_left = 1e9;
        s.font_fret.size = f32::INFINITY;
        s.symbols[0].font.size = 1e12;
        let s = s.fixed();
        assert_eq!((s.page_w, s.page_h), (2000.0, 297.0));
        assert!(s.margin_left <= 100.0, "{}", s.margin_left);
        assert!(s.font_fret.size <= 200.0 && s.symbols[0].font.size <= 200.0);
        // The ready-made styles stay as they are.
        for style in [
            Stylesheet::standard(),
            Stylesheet::rock(),
            Stylesheet::classic(),
            Stylesheet::jazz(),
        ] {
            assert!(style.clone().fixed() == style);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toks<'a>(music: &'a str) -> Tokens<'a> {
        Tokens {
            title: "Song",
            subtitle: "",
            artist: "Band",
            album: "",
            words: "",
            music,
            tabber: "",
            copyright: "",
            page: 2,
            pages: 5,
        }
    }

    #[test]
    fn tokens_fill_and_skip_empty() {
        let t = toks("Ann");
        assert_eq!(t.fill("Music by %MUSIC%").as_deref(), Some("Music by Ann"));
        assert_eq!(t.fill("%PAGE%/%PAGES%").as_deref(), Some("2/5"));
        assert_eq!(t.fill("Words by %WORDS%"), None);
    }

    #[test]
    fn presets_differ_and_survive_json() {
        let r = Stylesheet::jazz();
        // Rock is Guitar Pro 8's starting look; Classic and Jazz differ from it.
        assert_eq!(Stylesheet::rock(), Stylesheet::standard());
        assert_ne!(Stylesheet::classic(), Stylesheet::standard());
        assert_ne!(Stylesheet::classic(), Stylesheet::jazz());
        let back: Stylesheet = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
        assert_eq!(back, r);
        // Older files without a stylesheet get the standard one.
        let empty: Stylesheet = serde_json::from_str("{}").unwrap();
        assert_eq!(empty, Stylesheet::standard());
    }

    #[test]
    fn older_styles_gain_new_footer_lines() {
        let mut old = Stylesheet::standard();
        old.first_footer
            .retain(|x| x.name != "Copyright (second line)");
        old.first_footer[0].text = "(c) %COPYRIGHT%".into();
        let fixed = old.fixed();
        assert_eq!(fixed.first_footer.len(), 3);
        assert_eq!(fixed.first_footer[1].name, "Copyright (second line)");
        assert_eq!(fixed.first_footer[0].text, "(c) %COPYRIGHT%");
    }

    #[test]
    fn landscape_turns_the_page() {
        let mut s = Stylesheet::standard();
        s.landscape = true;
        assert_eq!(s.page_mm(), (297.0, 210.0));
    }
}
