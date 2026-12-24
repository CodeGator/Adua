//! `cargo xtask icons`: renders assets/app-icon/icon.svg to the app's PNG and ICO files.

use resvg::{tiny_skia, usvg};
use std::fs;
use std::path::Path;

const ICO_SIZES: [u32; 9] = [16, 20, 24, 32, 40, 48, 64, 128, 256];

pub fn generate(dir: &Path) -> Result<(), String> {
    let source = dir.join("icon.svg");
    let svg = fs::read(&source).map_err(|e| format!("couldn't read {}: {e}", source.display()))?;
    let tree = parse(&svg)?;
    let write = |name: &str, data: &[u8]| {
        let path = dir.join(name);
        fs::write(&path, data).map_err(|e| format!("couldn't write {}: {e}", path.display()))?;
        println!("wrote {}", path.display());
        Ok::<_, String>(())
    };
    for size in [1024, 256] {
        write(&format!("adua-{size}.png"), &render(&tree, size)?)?;
    }
    write("adua.ico", &ico_of(&tree)?)
}

fn parse(svg: &[u8]) -> Result<usvg::Tree, String> {
    usvg::Tree::from_data(svg, &usvg::Options::default()).map_err(|e| format!("bad SVG: {e}"))
}

/// A square PNG of the drawing.
fn render(tree: &usvg::Tree, size: u32) -> Result<Vec<u8>, String> {
    let mut pixmap = tiny_skia::Pixmap::new(size, size).ok_or("bad icon size")?;
    let scale = tiny_skia::Transform::from_scale(
        size as f32 / tree.size().width(),
        size as f32 / tree.size().height(),
    );
    resvg::render(tree, scale, &mut pixmap.as_mut());
    pixmap
        .encode_png()
        .map_err(|e| format!("couldn't make a PNG: {e}"))
}

/// An .ico file of PNG images: a header, a 16-byte entry for each image, then the images.
fn ico_of(tree: &usvg::Tree) -> Result<Vec<u8>, String> {
    let mut entries = vec![0, 0, 1, 0]; // reserved; type 1 = icon
    entries.extend(
        u16::try_from(ICO_SIZES.len())
            .expect("a handful of sizes")
            .to_le_bytes(),
    );
    let mut images = vec![];
    let first = 6 + 16 * ICO_SIZES.len();
    for size in ICO_SIZES {
        let png = render(tree, size)?;
        let side = size.to_le_bytes()[0]; // 256 is written as 0
        entries.extend([side, side, 0, 0, 1, 0, 32, 0]); // one plane, 32 bits a pixel
        entries.extend(
            u32::try_from(png.len())
                .expect("an icon is small")
                .to_le_bytes(),
        );
        entries.extend(
            u32::try_from(first + images.len())
                .expect("an icon file is small")
                .to_le_bytes(),
        );
        images.extend(png);
    }
    entries.extend(images);
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Checks that an .ico holds an RGBA PNG of each size, as its entries say.
    fn check_ico(ico: &[u8]) {
        let number = |at: usize, len: usize| {
            ico[at..at + len]
                .iter()
                .rev()
                .fold(0, |n, &b| n << 8 | b as usize)
        };
        assert_eq!((number(0, 2), number(2, 2)), (0, 1));
        let mut sizes = vec![];
        for entry in (0..number(4, 2)).map(|i| 6 + 16 * i) {
            let size = match ico[entry] {
                0 => 256,
                n => n as u32,
            };
            assert_eq!(ico[entry + 1], ico[entry]);
            let (length, start) = (number(entry + 8, 4), number(entry + 12, 4));
            let png = &ico[start..start + length];
            assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n", "size {size}");
            // The IHDR chunk: width, height, bit depth 8, colour type 6 (RGBA).
            assert_eq!(png[16..20], size.to_be_bytes());
            assert_eq!(png[20..24], size.to_be_bytes());
            assert_eq!(png[24..26], [8, 6]);
            sizes.push(size);
        }
        sizes.sort();
        assert_eq!(sizes, ICO_SIZES);
    }

    #[test]
    fn committed_ico_has_every_size() {
        check_ico(&fs::read(crate::repository().join("assets/app-icon/adua.ico")).unwrap());
    }

    #[test]
    fn writes_the_three_files() {
        let dir = std::env::temp_dir().join(format!("adua-xtask-icons-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let source = crate::repository().join("assets/app-icon/icon.svg");
        fs::copy(source, dir.join("icon.svg")).unwrap();
        generate(&dir).unwrap();
        check_ico(&fs::read(dir.join("adua.ico")).unwrap());
        for size in [1024u32, 256] {
            let png = fs::read(dir.join(format!("adua-{size}.png"))).unwrap();
            assert_eq!(png[16..20], size.to_be_bytes());
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
