//! How much a file that is opened may ask of the program. A small file made to
//! unpack or repeat into something huge is refused before it takes the memory.
//! Real songs are far inside these.

use std::io::Read;

/// The most one packed file (or all those taken from one archive) may unpack to.
pub const MAX_UNPACKED: usize = 64 << 20;
/// The most bars a song may have, counting every track's.
pub const MAX_TRACK_BARS: usize = 200_000;
/// The most beats a score's bars may add up to, where bars may share them.
pub const MAX_BEATS: usize = 2_000_000;
/// The most strings (or notes together) a track can have.
pub const MAX_STRINGS: usize = 16;

pub fn too_large() -> String {
    "The file is too large, or unpacks to more than Adua will read.".into()
}

/// Everything `r` holds, if it is no more than `most` bytes.
pub fn read_capped(r: impl Read, most: usize) -> Result<Vec<u8>, String> {
    let mut out = vec![];
    r.take(most as u64 + 1).read_to_end(&mut out).map_err(|e| e.to_string())?;
    if out.len() > most {
        return Err(too_large());
    }
    Ok(out)
}

/// Everything `r` holds as text, within `MAX_UNPACKED`.
pub fn read_text(r: impl Read) -> Result<String, String> {
    String::from_utf8(read_capped(r, MAX_UNPACKED)?).map_err(|_| "The file's text isn't readable.".into())
}

/// Refuses a song of more bars, over all its tracks, than Adua will hold.
pub fn check_size(tracks: usize, bars: usize) -> Result<(), String> {
    if tracks.saturating_mul(bars) > MAX_TRACK_BARS {
        return Err("This score has more tracks and bars than Adua will read.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading_stops_at_the_limit() {
        assert_eq!(read_capped(&[1u8; 10][..], 10).unwrap().len(), 10);
        assert!(read_capped(&[1u8; 11][..], 10).is_err());
        // An endless source ends there too.
        assert!(read_capped(std::io::repeat(0), 1000).is_err());
        assert!(check_size(10, 20_000).is_ok());
        assert!(check_size(11, 20_000).is_err());
        assert!(check_size(usize::MAX, 2).is_err());
    }
}
