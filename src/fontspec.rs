//! Putting a stylesheet's fonts into egui: registering the fonts it can choose, and turning a
//! font of the stylesheet into the egui font to draw with.

use crate::style::{FONTS, FontSpec, PT};
use egui::{FontData, FontDefinitions, FontFamily, FontId};
use std::sync::Arc;

/// Adds every font of the list to egui, each style as its own family
/// ("Name|0" .. "Name|3"), falling back to `fallback` for missing glyphs.
pub fn register_fonts(
    fonts: &mut FontDefinitions,
    fallback: &[String],
    read: impl Fn(&str) -> Option<Vec<u8>>,
) {
    for (name, files) in FONTS {
        for (k, file) in files.iter().enumerate() {
            let key = format!("{name}|{k}");
            let mut fam = vec![];
            if let Some(d) = read(file) {
                fonts
                    .font_data
                    .insert(key.clone(), Arc::new(FontData::from_owned(d)));
                fam.push(key.clone());
            }
            fam.extend(fallback.iter().cloned());
            fonts.families.insert(FontFamily::Name(key.into()), fam);
        }
    }
}

/// What a `FontSpec` can't say without egui.
pub trait FontSpecExt {
    /// The egui font at a zoom (page units to screen pixels).
    fn id(&self, zoom: f32) -> FontId;
}

impl FontSpecExt for FontSpec {
    fn id(&self, zoom: f32) -> FontId {
        let fam = if FONTS.iter().any(|f| f.0 == self.family) {
            self.family.as_str()
        } else {
            "Times New Roman"
        };
        FontId::new(
            (self.size * PT * zoom).max(1.0),
            FontFamily::Name(format!("{fam}|{}", self.style_index()).into()),
        )
    }
}
