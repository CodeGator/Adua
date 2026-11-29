//! Set lists: chord charts in the order they are played, kept as a small file of its own
//! (`.setlist`) that names the chart files. A chart in the set list's folder, or below it,
//! is named from there, so that the folder can be moved or copied as a whole.

use crate::chart::{self, ChartLook, ChordChart};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const EXT: &str = "setlist";
const FORMAT: &str = "Adua set list 1";

/// The songs in playing order, as full paths.
#[derive(Default, Clone, PartialEq, Debug)]
pub struct SetList {
    pub songs: Vec<PathBuf>,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Stored {
    format: String,
    songs: Vec<String>,
}

pub fn is_set_list_path(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case(EXT))
}

/// Whether a file can be a song of a set list: a chord chart or ChordPro.
pub fn is_song_path(p: &Path) -> bool {
    chart::is_chart_path(p) || crate::chordpro::is_chordpro_path(p)
}

/// Reads a song of a set list.
pub fn load_song(p: &Path) -> Result<ChordChart, String> {
    if crate::chordpro::is_chordpro_path(p) {
        crate::chordpro::load(p, ChartLook::standard())
    } else {
        ChordChart::load(p)
    }
}

impl SetList {
    pub fn load(path: &Path) -> Result<SetList, String> {
        let data = std::fs::read(path).map_err(|e| e.to_string())?;
        let stored: Stored = serde_json::from_slice(&data).map_err(|e| format!("Not a set list: {e}"))?;
        if stored.format != FORMAT {
            return Err("Not a set list.".into());
        }
        let folder = path.parent().unwrap_or(Path::new(""));
        // Joining a full path gives that path.
        Ok(SetList { songs: stored.songs.iter().map(|s| folder.join(s).components().collect()).collect() })
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let folder = path.parent().unwrap_or(Path::new(""));
        let songs = self
            .songs
            .iter()
            .map(|s| match s.strip_prefix(folder) {
                // "/" works on every system.
                Ok(below) => below.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"),
                Err(_) => s.to_string_lossy().to_string(),
            })
            .collect();
        if !folder.as_os_str().is_empty() {
            std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(&Stored { format: FORMAT.into(), songs }).map_err(|e| e.to_string())?;
        std::fs::write(path, json).map_err(|e| e.to_string())
    }

    /// Moves song `i` one place earlier (-1) or later (+1); returns where it now is.
    pub fn move_song(&mut self, i: usize, dir: i32) -> usize {
        let j = i as i64 + dir as i64;
        if i < self.songs.len() && (0..self.songs.len() as i64).contains(&j) {
            self.songs.swap(i, j as usize);
            j as usize
        } else {
            i
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn songs_beside_the_list_move_with_it() {
        let dir = std::env::temp_dir().join(format!("adua-setlist-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let near = dir.join("gig").join("charts").join("One.gcx");
        let far = dir.join("elsewhere").join("Two.cho");
        let list = SetList { songs: vec![near.clone(), far.clone()] };
        let file = dir.join("gig").join("Friday.setlist");
        list.save(&file).unwrap();
        assert!(std::fs::read_to_string(&file).unwrap().contains("\"charts/One.gcx\""));
        assert_eq!(SetList::load(&file).unwrap(), list);
        // The whole folder moved: the song beside the list is found, the other stays put.
        let moved = dir.join("moved");
        std::fs::rename(dir.join("gig"), &moved).unwrap();
        let back = SetList::load(&moved.join("Friday.setlist")).unwrap();
        assert_eq!(back.songs, [moved.join("charts").join("One.gcx"), far]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn songs_move_within_the_list_and_other_files_are_refused() {
        let mut list = SetList { songs: vec!["a.gcx".into(), "b.gcx".into()] };
        assert_eq!(list.move_song(0, -1), 0);
        assert_eq!(list.move_song(0, 1), 1);
        assert_eq!(list.songs, [PathBuf::from("b.gcx"), PathBuf::from("a.gcx")]);
        assert_eq!(list.move_song(1, 1), 1);
        let file = std::env::temp_dir().join(format!("adua-not-a-list-{}.setlist", std::process::id()));
        std::fs::write(&file, "{}").unwrap();
        assert!(SetList::load(&file).is_err());
        let _ = std::fs::remove_file(&file);
        assert!(is_song_path(Path::new("x.cho")) && is_song_path(Path::new("x.gcx")) && !is_song_path(Path::new("x.gp")));
    }
}
