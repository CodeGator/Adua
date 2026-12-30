//! A sound's effect pedals in a `.gp` file: the `<EffectChain>` in its `<RSE>`. Adua has four of
//! Guitar Pro 8's effects (see `PEDALS`), whose numbers (each 0 to 1) are the pedal's knobs in
//! order: its studio reverb "Ambience" (Dry, Wet, Time, Colour, Decay; matched in Guitar Pro 8
//! on `tests/fixtures/gp8/Sound change.gp`), its "Tape Delay" (D-Time, Regen, Tape, Mix), its
//! "G-EQ" (100 Hz to 6.4 kHz and Level) and its "Classic" compressor (Gain, Ratio, Level).
//! `<Bypass />` means switched off (the master chain spells it `<ByPass />`, which Guitar Pro 8
//! ignores on a sound). Every other effect is left as the file had it, where it was.

use adua_model::effects::{EFFECT_KNOBS, Effect, EffectKind};
use adua_model::model::Track;
use adua_model::num;
use roxmltree::Node;
use std::ops::Range;

const AMBIENCE: &str = "M04_StudioReverbRoomAmbience";
const TAPE_DELAY: &str = "M11_DelayTapeDelay";
const G_EQ: &str = "E30_EqGEq";
const CLASSIC: &str = "M07_DynamicClassicDynamic";

/// Adua's pedals: the kind, Guitar Pro's id for it and how many numbers it has.
const PEDALS: [(EffectKind, &str, usize); 4] = [
    (EffectKind::Reverb, AMBIENCE, 5),
    (EffectKind::Delay, TAPE_DELAY, 4),
    (EffectKind::GraphicEq, G_EQ, 8),
    (EffectKind::Compressor, CLASSIC, 3),
];

fn child<'a>(n: Node<'a, 'a>, tag: &str) -> Option<Node<'a, 'a>> {
    n.children().find(|c| c.has_tag_name(tag))
}

/// The elements of a `<Sound>`'s chain that are Adua's pedals, in order: the first of each.
fn ours<'a>(sound: Node<'a, 'a>) -> Vec<(Node<'a, 'a>, EffectKind)> {
    let mut found: Vec<(Node, EffectKind)> = vec![];
    let chain = child(sound, "RSE").and_then(|r| child(r, "EffectChain"));
    for e in chain.into_iter().flat_map(|c| c.children()) {
        let pedal = PEDALS.iter().find(|p| e.attribute("id") == Some(p.1));
        if let Some(p) = pedal
            && !found.iter().any(|f| f.1 == p.0)
        {
            found.push((e, p.0));
        }
    }
    found
}

fn numbers<'a>(effect: Node<'a, 'a>) -> &'a str {
    child(effect, "Parameters")
        .and_then(|p| p.text())
        .unwrap_or("")
}

/// A number of the file's as a knob's place.
fn knob(value: &str) -> Option<u8> {
    let v: f32 = value.parse().ok()?;
    Some(num::whole::<u8>((v.clamp(0.0, 1.0) * 100.0).round()))
}

/// The pedals of a `<Sound>` that Adua has, in the chain's order.
pub(crate) fn read(sound: Node) -> Vec<Effect> {
    ours(sound)
        .into_iter()
        .map(|(e, kind)| {
            let mut effect = Effect::new(kind);
            effect.on = child(e, "Bypass").is_none();
            for (place, value) in effect.knobs.iter_mut().zip(numbers(e).split_whitespace()) {
                *place = knob(value).unwrap_or(*place);
            }
            effect
        })
        .collect()
}

/// The effect's element, keeping the file's own numbers for the knobs that haven't moved.
fn element(effect: &Effect, had: &str) -> String {
    let had: Vec<&str> = had.split_whitespace().collect();
    let (_, id, count) = PEDALS
        .iter()
        .find(|p| p.0 == effect.kind)
        .copied()
        .unwrap_or(PEDALS[0]);
    let numbers: Vec<String> = (0..count.min(EFFECT_KNOBS))
        .map(|i| match had.get(i) {
            Some(v) if knob(v) == Some(effect.knobs[i]) => (*v).to_string(),
            _ => (f32::from(effect.knobs[i]) / 100.0).to_string(),
        })
        .collect();
    let off = if effect.on { "" } else { "<Bypass />\n" };
    format!(
        "<Effect id=\"{id}\">\n{off}<Parameters>{}</Parameters>\n</Effect>",
        numbers.join(" ")
    )
}

/// Where to put something inside the element at `range`, and what to put: `inner` before its
/// closing tag, or the element opened up when it is empty (`<Tag />`).
fn inside(xml: &str, range: Range<usize>, tag: &str, inner: &str) -> (Range<usize>, String) {
    let close = format!("</{tag}>");
    match xml[range.clone()].rfind(&close) {
        Some(at) => (range.start + at..range.start + at, inner.to_string()),
        None => (range, format!("<{tag}>{inner}{close}")),
    }
}

/// A `<Sound>` element with its pedals as they are now, in their order. The places the file's
/// chain had for pedals are filled with them; any more follow at its end.
pub(crate) fn write(sound: &str, effects: &[Effect]) -> String {
    let Ok(doc) = roxmltree::Document::parse(sound) else {
        return sound.to_string();
    };
    let root = doc.root_element();
    if read(root) == effects {
        return sound.to_string();
    }
    let had = ours(root);
    let new: Vec<String> = effects
        .iter()
        .map(|effect| {
            let old = had.iter().find(|h| h.1 == effect.kind);
            element(effect, old.map_or("", |h| numbers(h.0)))
        })
        .collect();
    let more = new.get(had.len()..).map(<[String]>::concat);
    let mut out = sound.to_string();
    // Back to front, so that the places before stay: first what is added at the end.
    if let Some(more) = more.filter(|m| !m.is_empty()) {
        let (at, text) = match child(root, "RSE") {
            None => inside(
                sound,
                root.range(),
                "Sound",
                &format!("<RSE><EffectChain>{more}</EffectChain></RSE>"),
            ),
            Some(rse) => match child(rse, "EffectChain") {
                None => inside(
                    sound,
                    rse.range(),
                    "RSE",
                    &format!("<EffectChain>{more}</EffectChain>"),
                ),
                Some(chain) => inside(sound, chain.range(), "EffectChain", &more),
            },
        };
        out.replace_range(at, &text);
    }
    for (i, (old, _)) in had.iter().enumerate().rev() {
        out.replace_range(old.range(), new.get(i).map_or("", String::as_str));
    }
    out
}

/// Guitar Pro's sound, and a soundbank for it, in the place of one of ours named "Midi/...".
/// Guitar Pro 8 doesn't know those names: it puts its own sound there, with its own pedals. So a
/// sound with pedals is given one of its names. None for a sound we have no name for. The paths
/// are those in Guitar Pro 8's program and the banks those in its sound library; the steel
/// guitar's was checked in Guitar Pro 8. It has one electric guitar: overdrive and distortion
/// there are pedals and amps.
fn guitar_pros(path: &str, program: u8) -> Option<(&'static str, &'static str)> {
    const BANJO: (&str, &str) = ("Stringed/Other Stringed Instruments/Banjo", "5-Banjo");
    Some(match (path, program) {
        ("Midi/Mandolin", _) => (
            "Stringed/Other Stringed Instruments/Mandolin",
            "American-Mandolin",
        ),
        ("Midi/Ukulele", _) => ("Stringed/Other Stringed Instruments/Ukulele", "CC-Ukulele"),
        (_, 105) => BANJO,
        (_, 24) => ("Stringed/Acoustic Guitars/Nylon Guitar", "Concerto-Nylon"),
        (_, 25) => ("Stringed/Acoustic Guitars/Steel Guitar", "D-Steel"),
        (_, 26..=31) => ("Stringed/Electric Guitars/Clean Guitar", "Strat-Guitar"),
        (_, 33..=37) => ("Stringed/Basses/Clean Bass", "Pre-Bass"),
        _ => return None,
    })
}

/// A `<Sound>` named as Guitar Pro knows it, with the new path; None when it needs no other
/// name or we have none for it.
pub(crate) fn renamed_for_pedals(
    sound: &str,
    effects: &[Effect],
) -> Option<(String, &'static str)> {
    if effects.is_empty() {
        return None;
    }
    let doc = roxmltree::Document::parse(sound).ok()?;
    let root = doc.root_element();
    let path = child(root, "Path")?;
    let had = path.text().filter(|p| p.starts_with("Midi/"))?;
    let program = child(child(root, "MIDI")?, "Program")?
        .text()?
        .parse()
        .ok()?;
    let (new, bank) = guitar_pros(had, program)?;
    let bank = format!("<SoundbankPatch>{bank}</SoundbankPatch>");
    let (at, text) = match child(root, "RSE") {
        Some(rse) => inside(sound, rse.range(), "RSE", ""),
        None => inside(sound, root.range(), "Sound", "<RSE></RSE>"),
    };
    let mut out = sound.to_string();
    out.replace_range(at, &text);
    // The bank comes first in `<RSE>`.
    out = out.replacen("<RSE>", &format!("<RSE>{bank}"), 1);
    out = out.replacen(
        &format!("<Path>{had}</Path>"),
        &format!("<Path>{new}</Path>"),
        1,
    );
    Some((out, new))
}

/// The pedals to start sound number `k` of a track with, when the first is put on it: Guitar
/// Pro's own two for its steel guitar, so that what is saved for it is what is heard. None for
/// another sound, or one a file already names as Guitar Pro does.
pub fn usual_pedals(t: &Track, k: usize) -> Vec<Effect> {
    let pitched = crate::gpinstr::pitched(t.instrument);
    let (element, ..) = crate::gpifwrite::sounds_element(t, crate::gpkeep::of_track(t), &pitched);
    let Ok(doc) = roxmltree::Document::parse(&element) else {
        return vec![];
    };
    let steel = doc
        .root_element()
        .children()
        .filter(|c| c.has_tag_name("Sound"))
        .nth(k)
        .is_some_and(|sound| {
            let text = |n: Option<Node>| n.and_then(|n| n.text()).unwrap_or("").to_string();
            let path = text(child(sound, "Path"));
            let program = text(child(sound, "MIDI").and_then(|m| child(m, "Program")));
            path.starts_with("Midi/") && path != "Midi/Mandolin" && program == "25"
        });
    if steel {
        Effect::steel_guitars().to_vec()
    } else {
        vec![]
    }
}

/// One place in a sound's chain as it is saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChainSlot {
    /// One of Adua's pedals: its place among the sound's effects.
    Pedal(usize),
    /// An effect of Guitar Pro's that Adua keeps but doesn't play, by a name for it.
    NotPlayed(String),
}

/// A name to show for an effect Adua doesn't play: the two seen on Guitar Pro 8's screen, or else
/// the words of the id the file holds, such as "Graphic EQ 10 Band" for `M08_GraphicEQ10Band`.
fn name_of(id: &str) -> String {
    match id {
        "E30_EqGEq" => return "G-EQ".to_string(),
        "M07_DynamicClassicDynamic" => return "Classic".to_string(),
        _ => {}
    }
    let word: Vec<char> = id.split_once('_').map_or(id, |(_, w)| w).chars().collect();
    let mut name = String::new();
    for (i, &c) in word.iter().enumerate() {
        if i > 0 {
            let before = word[i - 1];
            let capital = c.is_uppercase()
                && (before.is_lowercase()
                    || before.is_ascii_digit()
                    || word.get(i + 1).is_some_and(|n| n.is_lowercase()));
            if capital || (c.is_ascii_digit() && !before.is_ascii_digit()) {
                name.push(' ');
            }
        }
        name.push(c);
    }
    name
}

/// The chain of each of a track's sounds as it would be saved, in order.
pub fn chains(t: &Track) -> Vec<Vec<ChainSlot>> {
    let pitched = crate::gpinstr::pitched(t.instrument);
    let (element, ..) = crate::gpifwrite::sounds_element(t, crate::gpkeep::of_track(t), &pitched);
    let Ok(doc) = roxmltree::Document::parse(&element) else {
        return vec![];
    };
    doc.root_element()
        .children()
        .filter(|c| c.has_tag_name("Sound"))
        .map(|sound| {
            let Some(chain) = child(sound, "RSE").and_then(|r| child(r, "EffectChain")) else {
                return vec![];
            };
            let ours = ours(sound);
            chain
                .children()
                .filter_map(|e| Some((e, e.attribute("id")?)))
                .map(|(e, id)| match ours.iter().position(|o| o.0 == e) {
                    Some(i) => ChainSlot::Pedal(i),
                    None => ChainSlot::NotPlayed(name_of(id)),
                })
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(xml: &str) -> Vec<Effect> {
        read(roxmltree::Document::parse(xml).unwrap().root_element())
    }

    #[test]
    fn a_reverb_is_written_wherever_the_sound_has_room_for_it_and_read_back() {
        let reverb = Effect {
            on: false,
            knobs: [90, 30, 40, 50, 20, 0, 0, 0],
            ..Effect::new(EffectKind::Reverb)
        };
        for sound in [
            "<Sound><Name>a</Name></Sound>",
            "<Sound><RSE /></Sound>",
            "<Sound><RSE><SoundbankPatch>x</SoundbankPatch></RSE></Sound>",
            "<Sound><RSE><EffectChain /></RSE></Sound>",
            "<Sound><RSE><EffectChain><Effect id=\"E01_Other\"/></EffectChain></RSE></Sound>",
        ] {
            let written = write(sound, &[reverb]);
            assert_eq!(of(&written), [reverb], "{written}");
            // Guitar Pro 8's own spelling on a sound; any other leaves the pedal playing.
            assert!(written.contains("<Bypass />"), "{written}");
            assert!(of(&write(&written, &[])).is_empty());
            assert_eq!(written.contains("E01_Other"), sound.contains("E01_Other"));
        }
    }

    #[test]
    fn a_steel_guitar_gets_guitar_pros_name_and_keeps_the_chain_it_has() {
        let [eq, compressor] = Effect::steel_guitars();
        let effects = [eq, compressor, Effect::new(EffectKind::Reverb)];
        let ours =
            "<Sound><Path>Midi/Steel Guitar</Path><MIDI><Program>25</Program></MIDI></Sound>";
        let (new, path) = renamed_for_pedals(&write(ours, &effects), &effects).unwrap();
        assert_eq!(path, "Stringed/Acoustic Guitars/Steel Guitar");
        assert_eq!(of(&new), effects);
        // Taken off, they stay off.
        let reverb = [Effect::new(EffectKind::Reverb)];
        let (new, _) = renamed_for_pedals(&write(ours, &reverb), &reverb).unwrap();
        assert_eq!(of(&new), reverb);
    }

    #[test]
    fn only_a_steel_guitar_starts_with_the_usual_pedals() {
        let mut song = adua_model::model::Song::demo();
        let t = &mut song.tracks[0];
        t.set_instrument(adua_model::model::Instrument::SteelGuitar);
        assert_eq!(usual_pedals(t, 0), Effect::steel_guitars());
        assert_eq!(usual_pedals(&song.tracks[1], 0), []);
    }

    #[test]
    fn guitar_pros_other_effects_are_listed_where_they_are() {
        use ChainSlot::{NotPlayed, Pedal};
        let song = crate::gpif::import_gp(&crate::fixture("gp8/Sound change.gp")).unwrap();
        let found = chains(&song.tracks[0]);
        assert_eq!(found[0], [Pedal(0), Pedal(1), Pedal(2)]);
        let ten = NotPlayed("Graphic EQ 10 Band".to_string());
        assert_eq!(found[1], [ten, Pedal(0)]);
        assert_eq!(song.tracks[0].effects[0].kind, EffectKind::GraphicEq);
        assert_eq!(name_of("M08_GraphicEQ10Band"), "Graphic EQ 10 Band");
        assert_eq!(name_of("Something"), "Something");
    }

    #[test]
    fn pedals_are_written_in_their_order_around_the_others() {
        let reverb = Effect::new(EffectKind::Reverb);
        let delay = Effect::new(EffectKind::Delay);
        let sound =
            "<Sound><RSE><EffectChain><Effect id=\"E01_Other\"/></EffectChain></RSE></Sound>";
        let first = write(sound, &[reverb, delay]);
        assert_eq!(of(&first), [reverb, delay]);
        let swapped = write(&first, &[delay, reverb]);
        assert_eq!(of(&swapped), [delay, reverb], "{swapped}");
        let at = |id: &str| swapped.find(id).unwrap();
        assert!(at("E01_Other") < at(TAPE_DELAY) && at(TAPE_DELAY) < at(AMBIENCE));
        assert_eq!(of(&write(&swapped, &[reverb])), [reverb]);
        assert!(of(&write(&swapped, &[])).is_empty());
    }

    #[test]
    fn the_files_own_numbers_stay_until_a_knob_is_moved() {
        let sound = format!(
            "<Sound><RSE><EffectChain><Effect id=\"{AMBIENCE}\"><Parameters>1 0.29523 0.4 0.5 0.2</Parameters></Effect></EffectChain></RSE></Sound>"
        );
        let mut effects = of(&sound);
        assert_eq!(effects[0].knobs, [100, 30, 40, 50, 20, 0, 0, 0]);
        assert_eq!(write(&sound, &effects), sound);
        effects[0].knobs[2] = 70;
        let written = write(&sound, &effects);
        assert!(written.contains("1 0.29523 0.7 0.5 0.2"), "{written}");
    }
}
