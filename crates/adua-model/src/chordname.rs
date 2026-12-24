//! Reading a chord's name: its root, what follows it and its bass note.

/// A note's name at its start ("C#m7" gives (1, 2): C sharp, two characters).
pub fn note_at(s: &str) -> Option<(i32, usize)> {
    let mut it = s.chars();
    let base = match it.next()? {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    match it.next() {
        Some('#') | Some('\u{266F}') => Some((
            (base + 1) % 12,
            1 + s.chars().nth(1).map(|c| c.len_utf8()).unwrap_or(1),
        )),
        Some('b') | Some('\u{266D}') => Some((
            (base + 11) % 12,
            1 + s.chars().nth(1).map(|c| c.len_utf8()).unwrap_or(1),
        )),
        _ => Some((base, 1)),
    }
}

/// A chord name split into root, the rest ("m7", "sus4") and a bass note
/// after a slash ("D/F#"). None when it isn't a chord name.
pub fn split_chord(name: &str) -> Option<(i32, String, Option<i32>)> {
    let n = name.trim();
    let (root, len) = note_at(n)?;
    let rest = &n[len..];
    if let Some(k) = rest.rfind('/')
        && let Some((bass, blen)) = note_at(&rest[k + 1..])
        && k + 1 + blen == rest.len()
    {
        return Some((root, rest[..k].to_string(), Some(bass)));
    }
    // Only letters, digits and the usual signs may follow a root.
    if !rest.chars().all(|c| {
        c.is_ascii_alphanumeric() || "#b+-()/\u{00B0}\u{00F8}\u{0394}\u{266F}\u{266D}".contains(c)
    }) {
        return None;
    }
    Some((root, rest.to_string(), None))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chord_names_are_split_into_root_quality_and_bass() {
        assert_eq!(split_chord("C#m7"), Some((1, "m7".into(), None)));
        assert_eq!(split_chord("D/F#"), Some((2, "".into(), Some(6))));
        assert_eq!(
            split_chord("B\u{266D}maj7"),
            Some((10, "maj7".into(), None))
        );
        assert_eq!(split_chord("N.C."), None);
        assert_eq!(note_at("Gb"), Some((6, 2)));
    }
}
