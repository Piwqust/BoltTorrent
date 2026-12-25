//! The icon of a Windows program, read out of the program itself, so that it is there on every system and no
//! extension of a shell runs in here for it. The file is somebody's: a number in it is checked before it is used, and
//! no more of it is read than an icon can have.

use std::{
    fs::File,
    io::{Cursor, Read, Seek, SeekFrom},
    path::Path,
};

use image::{ImageFormat, ImageReader, Rgba, RgbaImage};

/// No drawing of an icon is larger, in bytes and at a side.
const PART_MOST: u32 = 4 << 20;
const SIDE_MOST: u32 = 1024;
/// No directory of a file worth reading has more entries.
const ENTRIES_MOST: usize = 4096;
/// Nor is an icon drawn in more sizes and colours.
const DRAWINGS_MOST: usize = 64;
/// The kinds of resources an icon is made of: the list of its drawings, and a drawing.
const GROUP: u32 = 14;
const DRAWING: u32 = 3;
/// In an entry: it is named by a word, or leads to another directory.
const HIGH: u32 = 1 << 31;
/// So begins a drawing that is a whole picture; any other is a bitmap without the head of its file.
const PNG: &[u8] = b"\x89PNG";

/// The first icon of the program at `path`, the one Explorer shows, as it is drawn for `side` px or the next size up.
pub fn icon(path: &Path, side: u32) -> Option<RgbaImage> {
    read(File::open(path).ok()?, side)
}

fn read<R: Read + Seek>(file: R, side: u32) -> Option<RgbaImage> {
    let mut exe = Exe::open(file)?;
    let root = exe.directory(0)?;
    let groups = exe.directory(under(&root, GROUP)?)?;
    let drawings = exe.directory(under(&root, DRAWING)?)?;
    // Those with a name come first, then by number: so does Explorer count them.
    let (at, n) = exe.leaf(groups.first()?.1)?;
    let group = exe.at(at, n)?;
    let mut all: Vec<_> = (listed(&group).into_iter())
        .filter_map(|(wide, number)| {
            let to = drawings.iter().find(|e| e.0 == number)?.1;
            let (at, n) = exe.leaf(to)?;
            // Just large enough and of full colours first. The list may promise those of a drawing in sixteen.
            let pale = depth(&exe.at(at, n.min(16))?) < 24;
            Some((wide < side, pale, wide.abs_diff(side), at, n))
        })
        .collect();
    all.sort_unstable();
    all.into_iter().find_map(|(.., at, n)| decode(&exe.at(at, n)?))
}

/// The drawings in the list of an icon: how wide each is, and its number.
fn listed(group: &[u8]) -> Vec<(u32, u32)> {
    let n = usize::from(u16_at(group, 4).unwrap_or(0)).min(DRAWINGS_MOST);
    let entries = group.get(6..).unwrap_or_default().as_chunks::<14>().0;
    // A nought is 256.
    let wide = |b: u8| if b == 0 { 256 } else { u32::from(b) };
    entries.iter().take(n).filter_map(|e| Some((wide(e[0]), u32::from(u16_at(e, 12)?)))).collect()
}

/// How many bits a pixel of a drawing that begins so has.
fn depth(head: &[u8]) -> u16 {
    if head.starts_with(PNG) { 32 } else { u16_at(head, 14).unwrap_or(0) }
}

/// An entry of a directory of resources: its number, and where it leads.
type Entry = (u32, u32);

fn under(dir: &[Entry], kind: u32) -> Option<u32> {
    dir.iter().find(|e| e.0 == kind).map(|e| e.1).filter(|to| to & HIGH != 0).map(|to| to & !HIGH)
}

struct Section {
    /// Where it is in memory, and how much of it the file has, from where.
    rva: u32,
    raw: u32,
    at: u32,
}

struct Exe<R> {
    file: R,
    sections: Vec<Section>,
    /// Where the resources are in memory: every place inside them is counted from there.
    resources: u32,
}

impl<R: Read + Seek> Exe<R> {
    fn open(mut file: R) -> Option<Self> {
        let dos = bytes(&mut file, 0, 64)?;
        if &dos[..2] != b"MZ" {
            return None;
        }
        let pe = u64::from(u32_at(&dos, 0x3c)?);
        let head = bytes(&mut file, pe, 24)?;
        if &head[..4] != b"PE\0\0" {
            return None;
        }
        let (count, optional) = (usize::from(u16_at(&head, 6)?), usize::from(u16_at(&head, 20)?));
        let opt = bytes(&mut file, pe + 24, optional)?;
        // The table of directories, after what 32 and 64 bits have each their own of.
        let dirs = match u16_at(&opt, 0)? {
            0x10b => 96,
            0x20b => 112,
            _ => return None,
        };
        let resources = u32_at(&opt, dirs + 2 * 8).filter(|rva| *rva != 0)?;
        let table = bytes(&mut file, pe + 24 + optional as u64, count.min(96) * 40)?;
        let sections = (table.as_chunks::<40>().0.iter())
            .filter_map(|s| Some(Section { rva: u32_at(s, 12)?, raw: u32_at(s, 16)?, at: u32_at(s, 20)? }))
            .collect();
        Some(Exe { file, sections, resources })
    }

    /// `n` bytes that lie at `rva` in memory.
    fn at(&mut self, rva: u32, n: usize) -> Option<Vec<u8>> {
        let s = self.sections.iter().find(|s| rva >= s.rva && rva - s.rva < s.raw)?;
        bytes(&mut self.file, u64::from(s.at) + u64::from(rva - s.rva), n)
    }

    /// The entries of the directory at `place` in the resources.
    fn directory(&mut self, place: u32) -> Option<Vec<Entry>> {
        let rva = self.resources.checked_add(place)?;
        let head = self.at(rva, 16)?;
        let n = usize::from(u16_at(&head, 12)?) + usize::from(u16_at(&head, 14)?);
        let all = self.at(rva.checked_add(16)?, n.min(ENTRIES_MOST) * 8)?;
        Some(all.as_chunks::<8>().0.iter().filter_map(|e| Some((u32_at(e, 0)?, u32_at(e, 4)?))).collect())
    }

    /// What an entry leads to, in the first language it is there in: where it lies in memory, and its length.
    fn leaf(&mut self, mut to: u32) -> Option<(u32, usize)> {
        for _ in 0..3 {
            if to & HIGH == 0 {
                break;
            }
            to = self.directory(to & !HIGH)?.first()?.1;
        }
        if to & HIGH != 0 {
            return None;
        }
        let data = self.at(self.resources.checked_add(to)?, 16)?;
        let (rva, size) = (u32_at(&data, 0)?, u32_at(&data, 4)?);
        (size <= PART_MOST).then_some((rva, size as usize))
    }
}

fn bytes(file: &mut (impl Read + Seek), at: u64, n: usize) -> Option<Vec<u8>> {
    file.seek(SeekFrom::Start(at)).ok()?;
    let mut out = vec![0; n];
    file.read_exact(&mut out).ok()?;
    Some(out)
}

fn u16_at(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

/// A drawing: a PNG, or a bitmap without the head of its file.
fn decode(b: &[u8]) -> Option<RgbaImage> {
    if b.starts_with(PNG) {
        let mut png = ImageReader::with_format(Cursor::new(b), ImageFormat::Png);
        let mut limits = image::Limits::default();
        (limits.max_image_width, limits.max_image_height) = (Some(SIDE_MOST), Some(SIDE_MOST));
        png.limits(limits);
        return Some(png.decode().ok()?.into_rgba8());
    }
    bitmap(b)
}

/// A bitmap of an icon: the colours, then a mask of a bit for each pixel, both from the lowest row up.
fn bitmap(b: &[u8]) -> Option<RgbaImage> {
    let (head, w, h2) = (u32_at(b, 0)? as usize, u32_at(b, 4)?, u32_at(b, 8)?);
    let (depth, packed) = (usize::from(u16_at(b, 14)?), u32_at(b, 16)?);
    // Its height counts the mask as well.
    let h = h2 / 2;
    if head < 40 || packed != 0 || !(1..=SIDE_MOST).contains(&w) || !(1..=SIDE_MOST).contains(&h) {
        return None;
    }
    let (w, h) = (w as usize, h as usize);
    let colours = match depth {
        1 | 4 | 8 => match u32_at(b, 32)? as usize {
            0 => 1 << depth,
            n => n.min(1 << depth),
        },
        24 | 32 => 0,
        _ => return None,
    };
    let palette = b.get(head..head + colours * 4)?;
    let row = |bits: usize| (w * bits).div_ceil(32) * 4;
    let pixels = b.get(head + colours * 4..)?;
    // Some leave the mask out where every pixel tells how much of it is seen.
    let mask = pixels.get(row(depth) * h..);
    let pixels = pixels.get(..row(depth) * h)?;
    let line = |y: usize| &pixels[(h - 1 - y) * row(depth)..][..row(depth)];
    let told = depth == 32 && pixels.as_chunks::<4>().0.iter().any(|p| p[3] != 0);
    let seen = |x: usize, y: usize| {
        let at = (h - 1 - y) * row(1) + x / 8;
        let bit = mask.and_then(|m| m.get(at)).map_or(0, |byte| byte >> (7 - x % 8) & 1);
        if bit == 0 { 255 } else { 0 }
    };
    let mut out = RgbaImage::new(w as u32, h as u32);
    for y in 0..h {
        let line = line(y);
        for x in 0..w {
            let bgr = match depth {
                32 => &line[x * 4..x * 4 + 3],
                24 => &line[x * 3..x * 3 + 3],
                _ => {
                    let first = x * depth;
                    let i = usize::from(line[first / 8] >> (8 - depth - first % 8)) & ((1 << depth) - 1);
                    palette.get(i * 4..i * 4 + 3).unwrap_or(&[0, 0, 0])
                }
            };
            let alpha = if told { line[x * 4 + 3] } else { seen(x, y) };
            out.put_pixel(x as u32, y as u32, Rgba([bgr[2], bgr[1], bgr[0], alpha]));
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A program of nothing but an icon with these drawings: their side, their depth and their bytes.
    fn program(drawings: &[(u8, u16, Vec<u8>)]) -> Vec<u8> {
        const AT: u32 = 0x400;
        const RVA: u32 = 0x3000;
        let mut rsrc: Vec<u8> = Vec::new();
        let dir = |entries: &[(u32, u32)]| {
            let mut d = vec![0; 14];
            d.extend((entries.len() as u16).to_le_bytes());
            entries.iter().for_each(|e| {
                d.extend(e.0.to_le_bytes());
                d.extend(e.1.to_le_bytes());
            });
            d
        };
        let n = drawings.len() as u32;
        // The root, the two kinds, a language for each leaf, then where the leaves are, then they themselves.
        let (kinds, icons) = (32, 32 + 24);
        let langs = icons + 16 + 8 * n;
        let leaves = langs + 24 * (n + 1);
        let mut data = leaves + 16 * (n + 1);
        rsrc.extend(dir(&[(DRAWING, HIGH | icons), (GROUP, HIGH | kinds)]));
        rsrc.extend(dir(&[(1, HIGH | langs)]));
        let of: Vec<(u32, u32)> = (0..n).map(|i| (i + 1, HIGH | (langs + 24 * (i + 1)))).collect();
        rsrc.extend(dir(&of));
        (0..=n).for_each(|i| rsrc.extend(dir(&[(1033, leaves + 16 * i)])));
        let mut group = vec![0, 0, 1, 0, n as u8, 0];
        for (i, (side, depth, bytes)) in drawings.iter().enumerate() {
            group.extend([*side, *side, 0, 0, 1, 0]);
            group.extend(depth.to_le_bytes());
            group.extend((bytes.len() as u32).to_le_bytes());
            group.extend((i as u16 + 1).to_le_bytes());
        }
        let parts: Vec<&[u8]> = std::iter::once(&group[..]).chain(drawings.iter().map(|d| &d.2[..])).collect();
        for part in &parts {
            rsrc.extend((RVA + data).to_le_bytes());
            rsrc.extend((part.len() as u32).to_le_bytes());
            rsrc.extend([0; 8]);
            data += part.len() as u32;
        }
        parts.iter().for_each(|p| rsrc.extend(*p));

        let mut out = vec![0; AT as usize];
        out[..2].copy_from_slice(b"MZ");
        out[0x3c] = 0x80;
        out[0x80..0x84].copy_from_slice(b"PE\0\0");
        (out[0x86], out[0x94]) = (1, 240);
        let opt = 0x98;
        out[opt..opt + 2].copy_from_slice(&0x20bu16.to_le_bytes());
        out[opt + 112 + 16..opt + 112 + 20].copy_from_slice(&RVA.to_le_bytes());
        let section = opt + 240;
        for (at, v) in [(8, rsrc.len() as u32), (12, RVA), (16, rsrc.len() as u32), (20, AT)] {
            out[section + at..section + at + 4].copy_from_slice(&v.to_le_bytes());
        }
        out.extend(rsrc);
        out
    }

    /// A bitmap of an icon, `side` wide, each row of `pixels` from the top.
    fn dib(side: u32, depth: u16, palette: &[[u8; 4]], rows: &[Vec<u8>], mask: &[Vec<u8>]) -> Vec<u8> {
        let mut b = vec![0; 40];
        b[..4].copy_from_slice(&40u32.to_le_bytes());
        b[4..8].copy_from_slice(&side.to_le_bytes());
        b[8..12].copy_from_slice(&(side * 2).to_le_bytes());
        b[14..16].copy_from_slice(&depth.to_le_bytes());
        b[32..36].copy_from_slice(&(palette.len() as u32).to_le_bytes());
        palette.iter().for_each(|c| b.extend(c));
        for rows in [rows, mask] {
            for row in rows.iter().rev() {
                b.extend(row);
                b.resize(b.len().next_multiple_of(4), 0);
            }
        }
        b
    }

    fn red_corner(side: u32) -> Vec<u8> {
        // The first pixel of the first row is red, the rest is green and half seen.
        let row = |y: u32| (0..side).flat_map(|x| if (x, y) == (0, 0) { [0, 0, 255, 255] } else { [0, 255, 0, 128] }).collect();
        let rows: Vec<Vec<u8>> = (0..side).map(row).collect();
        dib(side, 32, &[], &rows, &[])
    }

    #[test]
    fn the_drawing_next_in_size_is_taken_the_right_way_up() {
        let exe = program(&[(16, 32, red_corner(16)), (64, 32, red_corner(64)), (32, 32, red_corner(32))]);
        for (side, got) in [(16, 16), (20, 32), (48, 64), (200, 64)] {
            let icon = read(Cursor::new(&exe), side).unwrap();
            assert_eq!(icon.dimensions(), (got, got), "for {side}");
            assert_eq!((icon[(0, 0)].0, icon[(1, 0)].0), ([255, 0, 0, 255], [0, 255, 0, 128]));
        }
    }

    fn png(side: u32) -> Vec<u8> {
        let mut png = Vec::new();
        let image = RgbaImage::from_pixel(side, side, Rgba([1, 2, 3, 4]));
        image.write_to(&mut Cursor::new(&mut png), ImageFormat::Png).unwrap();
        png
    }

    /// The installer of TouchDesigner 2025.33550: its list calls every drawing one of full colours, and those up to
    /// 48 px have sixteen, dotted.
    #[test]
    fn a_drawing_of_few_colours_is_known_whatever_the_list_says() {
        let few = |side: u32| dib(side, 4, &[[0; 4]; 16], &vec![vec![0; side as usize / 2]; side as usize], &[]);
        let exe = program(&[(16, 32, few(16)), (48, 32, few(48)), (0, 32, png(256))]);
        assert_eq!(read(Cursor::new(&exe), 48).unwrap().dimensions(), (256, 256));
        // Where there is nothing better, it will do.
        let exe = program(&[(16, 32, few(16)), (48, 32, few(48))]);
        assert_eq!(read(Cursor::new(&exe), 48).unwrap().dimensions(), (48, 48));
    }

    #[test]
    fn a_png_and_the_old_drawings_are_read_too() {
        let icon = read(Cursor::new(program(&[(48, 32, png(48))])), 48).unwrap();
        assert_eq!((icon.dimensions(), icon[(9, 9)].0), ((48, 48), [1, 2, 3, 4]));
        // Sixteen colours, and a mask: the second pixel is the second colour, the first is not there.
        let palette: Vec<[u8; 4]> = (0..16).map(|i| [i * 10, 0, 200, 0]).collect();
        let rows = vec![vec![0x01, 0x23, 0x45, 0x67]; 8];
        let mask = vec![vec![0b1000_0000]; 8];
        let icon = decode(&dib(8, 4, &palette, &rows, &mask)).unwrap();
        assert_eq!((icon[(0, 0)].0, icon[(1, 0)].0), ([200, 0, 0, 0], [200, 0, 10, 255]));
        assert_eq!(icon[(7, 7)].0, [200, 0, 70, 255]);
        // Of full colours without a word about what is seen: the mask tells.
        let rows = vec![vec![7u8; 24]; 8];
        let icon = decode(&dib(8, 24, &[], &rows, &mask)).unwrap();
        assert_eq!((icon[(0, 3)].0[3], icon[(1, 3)].0), (0, [7, 7, 7, 255]));
    }

    /// A file out of a torrent may be anything: cut short anywhere and with any byte changed it gives a picture or
    /// none, and never more than that.
    #[test]
    fn a_broken_program_breaks_nothing() {
        let exe = program(&[(16, 32, red_corner(16)), (8, 4, dib(8, 4, &[[0; 4]; 16], &vec![vec![0; 4]; 8], &[]))]);
        for n in 0..exe.len() {
            let _ = read(Cursor::new(&exe[..n]), 32);
        }
        let mut seed = 7u64;
        let mut next = |n: usize| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as usize % n
        };
        for _ in 0..20_000 {
            let mut bad = exe.clone();
            for _ in 0..1 + next(4) {
                // Mostly in what is read as numbers.
                let at = if next(3) > 0 { 0x80 + next(0x600.min(exe.len() - 0x80)) } else { next(exe.len()) };
                bad[at] = [0, 1, 0x7f, 0x80, 0xff, next(256) as u8][next(6)];
            }
            let _ = read(Cursor::new(&bad), 48);
        }
        assert!(read(Cursor::new(b"not a program"), 32).is_none());
    }
}
