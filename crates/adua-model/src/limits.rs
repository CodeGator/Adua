//! How much a file that is opened may ask of the program. A small file made to
//! unpack or repeat into something huge is refused before it takes the memory.
//! Real songs are far inside these.

use std::io::Read;

/// The most one packed file (or all those taken from one archive) may unpack to.
pub const MAX_UNPACKED: usize = 64 << 20;
/// The most a song file itself may be. It is larger than `MAX_UNPACKED` because a .gp file
/// can carry an audio track.
pub const MAX_FILE: usize = 256 << 20;
/// The most bars a song may have, counting every track's.
pub const MAX_TRACK_BARS: usize = 200_000;
/// The most beats a score's bars may add up to, where bars may share them.
pub const MAX_BEATS: usize = 2_000_000;
/// The most strings (or notes together) a track can have.
pub const MAX_STRINGS: usize = 16;

/// What was asked for was more than Adua will read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooLarge(pub &'static str);

impl TooLarge {
    /// A file that unpacks to more than `MAX_UNPACKED`.
    pub const UNPACKED: TooLarge =
        TooLarge("The file is too large, or unpacks to more than Adua will read.");
    /// A score with more tracks and bars than `MAX_TRACK_BARS`.
    pub const SCORE: TooLarge =
        TooLarge("This score has more tracks and bars than Adua will read.");
}

impl std::fmt::Display for TooLarge {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for TooLarge {}

/// Everything `r` holds, if it is no more than `most` bytes. Too much is an error of kind
/// `FileTooLarge`.
///
/// # Errors
///
/// Reading fails, or there is more than `most` bytes.
pub fn read_capped(r: impl Read, most: usize) -> std::io::Result<Vec<u8>> {
    let mut out = vec![];
    r.take(most as u64 + 1).read_to_end(&mut out)?;
    if out.len() > most {
        return Err(std::io::Error::new(
            std::io::ErrorKind::FileTooLarge,
            TooLarge::UNPACKED,
        ));
    }
    Ok(out)
}

/// The whole of the file at `path`, if it is no more than `most` bytes: `std::fs::read` with
/// an end to it.
///
/// # Errors
///
/// The file can't be read, or holds more than `most` bytes.
pub fn read_file(path: &std::path::Path, most: usize) -> std::io::Result<Vec<u8>> {
    read_capped(std::fs::File::open(path)?, most)
}

/// Everything `r` holds as text, within `MAX_UNPACKED`. What isn't text is an error of kind
/// `InvalidData`.
///
/// # Errors
///
/// Reading fails, there is too much or it isn't text.
pub fn read_text(r: impl Read) -> std::io::Result<String> {
    String::from_utf8(read_capped(r, MAX_UNPACKED)?).map_err(|_| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "The file's text isn't readable.",
        )
    })
}

/// Refuses a song of more bars, over all its tracks, than Adua will hold.
///
/// # Errors
///
/// The song has more bars, over all its tracks, than Adua will hold.
pub fn check_size(tracks: usize, bars: usize) -> Result<(), TooLarge> {
    if tracks.saturating_mul(bars) > MAX_TRACK_BARS {
        return Err(TooLarge::SCORE);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading_stops_at_the_limit() {
        assert_eq!(read_capped(&[1u8; 10][..], 10).unwrap().len(), 10);
        let big = read_capped(&[1u8; 11][..], 10).unwrap_err();
        assert_eq!(big.kind(), std::io::ErrorKind::FileTooLarge);
        assert_eq!(
            read_text(&[0xffu8, 0xfe][..]).unwrap_err().kind(),
            std::io::ErrorKind::InvalidData
        );
        // An endless source ends there too.
        assert!(read_capped(std::io::repeat(0), 1000).is_err());
        assert!(check_size(10, 20_000).is_ok());
        assert_eq!(check_size(11, 20_000), Err(TooLarge::SCORE));
        assert!(check_size(usize::MAX, 2).is_err());
    }
}
