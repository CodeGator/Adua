//! Guitar Pro 6 files (.gpx), for File > Export > GPX. A .gpx file is a small
//! file system in 4096-byte sectors ("BCFS"), compressed with Guitar Pro's own
//! scheme ("BCFZ"). Laid out as in a .gpx file Guitar Pro 8 saved for the
//! person (tests/fixtures/gp8/Morning Walk - GP8.gpx):
//!
//! - sector 0: a map of the sectors in use, one bit per sector after it
//!   (lowest bit first; 0 = in use, 1 = free);
//! - sector 1: the root folder "/", whose data lists its files' entry sectors;
//! - for each file, an entry sector (type 2, name, size, its data sectors)
//!   followed by the data, the folder's list coming right after the first entry;
//! - the files: score.gpif, PartConfiguration, LayoutConfiguration,
//!   BinaryStylesheet and misc.xml, in that order.
//!
//! The compression here uses only literal runs (no back-references): plain to
//! write, and read like any other. The layout mirrors what `gpif::import_gpx` reads.

use crate::model::Song;
use crate::num;

const SECTOR: usize = 0x1000;
/// How many data sectors an entry sector can list (a zero ends the list).
const LISTED: usize = (SECTOR - 0x94) / 4 - 1;
/// The largest file one entry sector can describe.
const MAX_FILE: usize = LISTED * SECTOR;

fn put(s: &mut [u8], at: usize, v: u32) {
    s[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

/// An entry sector: type (1 folder, 2 file), name, size and data sectors.
fn entry(name: &str, size: usize, sectors: &[usize], kind: u32) -> Vec<u8> {
    let mut e = vec![0u8; SECTOR];
    put(&mut e, 0, kind);
    let n = name.as_bytes();
    let len = n.len().min(126);
    e[4..4 + len].copy_from_slice(&n[..len]);
    put(&mut e, 0x88, 1);
    put(&mut e, 0x8C, num::fit::<u32>(size));
    for (k, s) in sectors.iter().take(LISTED).enumerate() {
        put(&mut e, 0x94 + 4 * k, num::fit::<u32>(*s));
    }
    e
}

/// The file system, without its "BCFS" mark.
fn bcfs(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let sectors_of = |len: usize| len.div_ceil(SECTOR).max(1);
    // Where everything goes: 0 map, 1 folder, then each file's entry and data
    // (the folder's list right after the first entry, as Guitar Pro does it).
    let mut next = 2;
    let mut entry_at = vec![];
    let mut data_at: Vec<Vec<usize>> = vec![];
    let mut folder_data = 0;
    for (k, (_, d)) in files.iter().enumerate() {
        entry_at.push(next);
        next += 1;
        if k == 0 {
            folder_data = next;
            next += 1;
        }
        let n = sectors_of(d.len());
        data_at.push((next..next + n).collect());
        next += n;
    }
    if files.is_empty() {
        folder_data = next;
        next += 1;
    }
    let total = next;
    let mut fs = vec![0u8; total * SECTOR];
    // The map of sectors in use: bit k stands for sector k + 1.
    for k in 0..SECTOR * 8 {
        if k + 1 >= total {
            fs[k / 8] |= 1 << (k % 8);
        }
    }
    let list: Vec<u8> = entry_at
        .iter()
        .flat_map(|s| num::fit::<u32>(*s).to_le_bytes())
        .collect();
    fs[SECTOR..2 * SECTOR].copy_from_slice(&entry("/", list.len(), &[folder_data], 1));
    fs[folder_data * SECTOR..folder_data * SECTOR + list.len()].copy_from_slice(&list);
    for (k, (name, d)) in files.iter().enumerate() {
        let at = entry_at[k] * SECTOR;
        fs[at..at + SECTOR].copy_from_slice(&entry(name, d.len(), &data_at[k], 2));
        let start = data_at[k][0] * SECTOR;
        fs[start..start + d.len()].copy_from_slice(d);
    }
    fs
}

/// Bits written most significant first.
struct BitWriter {
    out: Vec<u8>,
    n: u32,
}

impl BitWriter {
    fn bit(&mut self, b: u32) {
        if self.n == 0 {
            self.out.push(0);
        }
        if b != 0 {
            let last = self.out.len() - 1;
            self.out[last] |= 1 << (7 - self.n);
        }
        self.n = (self.n + 1) % 8;
    }
    fn bits(&mut self, v: u32, n: u32) {
        for i in 0..n {
            self.bit((v >> (n - 1 - i)) & 1);
        }
    }
    fn bits_rev(&mut self, v: u32, n: u32) {
        for i in 0..n {
            self.bit((v >> i) & 1);
        }
    }
}

/// "BCFZ", the length when expanded, then runs of up to three literal bytes.
fn bcfz(data: &[u8]) -> Vec<u8> {
    let mut w = BitWriter { out: vec![], n: 0 };
    for chunk in data.chunks(3) {
        w.bit(0);
        w.bits_rev(num::fit::<u32>(chunk.len()), 2);
        for &b in chunk {
            w.bits(b as u32, 8);
        }
    }
    let mut out = b"BCFZ".to_vec();
    out.extend_from_slice(&num::fit::<i32>(data.len()).to_le_bytes());
    out.extend(w.out);
    out
}

/// A .gpx file holding these files.
pub fn pack(files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut stream = b"BCFS".to_vec();
    stream.extend(bcfs(files));
    bcfz(&stream)
}

/// The files a .gpx file holds, as Guitar Pro 8 writes them.
pub fn files(song: &Song) -> Vec<(&'static str, Vec<u8>)> {
    // Settings kept from a .gp file are for that format; a .gpx file is the older one.
    let mut older = song.clone();
    older.forget_kept();
    // Nor has it numbered notation (Guitar Pro 8.1's).
    for t in &mut older.tracks {
        t.show_num = false;
    }
    let song = &older;
    let xml = crate::gpifwrite::gpif_xml_with(song, crate::gpifwrite::GpOptions::safe(song));
    let misc = format!(
        "<MISC>\t<TracksView>\t\t<PreferredTrackCount>{}</PreferredTrackCount>\t</TracksView></MISC>",
        song.tracks.len().max(1)
    );
    vec![
        ("score.gpif", xml.into_bytes()),
        (
            "PartConfiguration",
            crate::gpifwrite::part_configuration(song),
        ),
        (
            "LayoutConfiguration",
            crate::gpifwrite::LAYOUT_CONFIGURATION.to_vec(),
        ),
        ("BinaryStylesheet", crate::gpstyle::write(&song.style)),
        ("misc.xml", misc.into_bytes()),
    ]
}

/// The whole .gpx file. A song too large for the format as Adua writes it is
/// refused: written, it couldn't be read back whole.
///
/// # Errors
///
/// The song is too large for a .gpx file.
pub fn export_gpx(song: &Song) -> Result<Vec<u8>, crate::error::FormatError> {
    let files = files(song);
    if files.iter().any(|(_, data)| data.len() > MAX_FILE) {
        return Err(crate::error::FormatError::TooLarge(
            "This song is too large for a .gpx file. Save it as .gp instead.".into(),
        ));
    }
    Ok(pack(&files))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpx_reads_back() {
        let song = crate::model::Song::demo();
        let data = export_gpx(&song).unwrap();
        assert!(data.starts_with(b"BCFZ"));
        let back = crate::gpif::import_gpx(&data).unwrap();
        assert_eq!(back.title, song.title);
        assert_eq!(back.tracks.len(), song.tracks.len());
        assert_eq!(back.bar_count(), song.bar_count());
        assert_eq!(
            back.tracks[0].bars[0].beats[0].notes,
            song.tracks[0].bars[0].beats[0].notes
        );
        // Every file comes back out, under the folder, as Guitar Pro lays them out.
        let names: Vec<String> = crate::gpif::gpx_files(&data)
            .unwrap()
            .into_iter()
            .map(|f| f.0)
            .collect();
        assert_eq!(
            names,
            [
                "score.gpif",
                "PartConfiguration",
                "LayoutConfiguration",
                "BinaryStylesheet",
                "misc.xml"
            ]
        );
    }

    /// The demo song with its bars repeated to this many.
    fn long_song(bars: usize) -> Song {
        let mut song = Song::demo();
        let n = song.bar_count();
        song.master = (0..bars).map(|i| song.master[i % n].clone()).collect();
        for t in &mut song.tracks {
            let was = t.bars.clone();
            t.bars = (0..bars).map(|i| was[i % was.len()].clone()).collect();
        }
        song.normalize();
        song
    }

    #[test]
    fn a_file_claiming_to_be_enormous_is_refused() {
        // Twelve bytes that say they unpack to two gigabytes.
        let mut d = b"BCFZ".to_vec();
        d.extend_from_slice(&i32::MAX.to_le_bytes());
        d.extend_from_slice(&[0; 4]);
        let why = crate::gpif::import_gpx(&d).err().unwrap();
        assert!(
            matches!(&why, crate::FormatError::TooLarge(m) if m.contains("too large")),
            "{why}"
        );
        // Entries naming one sector over and over, each claiming a huge size.
        let mut fs = vec![0u8; 64 * SECTOR];
        for k in 1..64 {
            let at = k * SECTOR;
            put(&mut fs, at, 2);
            put(&mut fs, at + 0x8C, u32::MAX / 2);
            for s in 0..LISTED {
                put(&mut fs, at + 0x94 + 4 * s, 1);
            }
        }
        let mut data = b"BCFS".to_vec();
        data.extend(fs);
        assert!(crate::gpif::gpx_files(&data).unwrap().is_empty());
    }

    #[test]
    fn a_song_too_large_for_the_format_is_refused() {
        // 200 bars fit and come back whole; 600 don't fit.
        let song = long_song(200);
        let back = crate::gpif::import_gpx(&export_gpx(&song).unwrap()).unwrap();
        assert_eq!(back.bar_count(), 200);
        let why = export_gpx(&long_song(600)).unwrap_err();
        assert!(
            matches!(&why, crate::FormatError::TooLarge(m) if m.contains(".gp instead")),
            "{why}"
        );
    }

    #[test]
    fn layout_matches_guitar_pro() {
        // Small files: the same sectors as in the person's Guitar Pro 8 file
        // (folder at 1, first entry at 2, the folder's list at 3, data from 4).
        let fs = bcfs(&[("a", vec![1; 10]), ("b", vec![2; 5000])]);
        let int = |at: usize| u32::from_le_bytes(fs[at..at + 4].try_into().unwrap());
        assert_eq!(fs.len(), 8 * SECTOR);
        assert_eq!(int(SECTOR), 1);
        assert_eq!(&fs[SECTOR + 4..SECTOR + 6], b"/\0");
        assert_eq!(int(SECTOR + 0x8C), 8);
        assert_eq!(int(SECTOR + 0x94), 3);
        assert_eq!((int(3 * SECTOR), int(3 * SECTOR + 4)), (2, 5));
        assert_eq!(
            (
                int(2 * SECTOR),
                int(2 * SECTOR + 0x88),
                int(2 * SECTOR + 0x94)
            ),
            (2, 1, 4)
        );
        assert_eq!((int(5 * SECTOR + 0x94), int(5 * SECTOR + 0x98)), (6, 7));
        // The map: sectors 1 to 7 in use, the rest free.
        assert_eq!(&fs[..2], &[0x80, 0xff]);
    }
}
