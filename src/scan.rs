use crate::{db, model::*, platform::*};
use anyhow::{Result, ensure};
use image::{DynamicImage, ImageDecoder, ImageReader};
use std::{
    collections::{HashMap, HashSet},
    fs::{self, File},
    io::{BufReader, Read, Seek},
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
};

pub enum Update {
    Batch(Vec<Item>),
    Progress(usize),
    Hashing(usize),
    Done(Vec<Item>, usize),
    Changed,
}
pub fn digest(file: &mut File, cancel: &AtomicBool) -> Result<[u8; 32]> {
    digest_buffered(file, cancel, &mut vec![0; 256 * 1024])
}
fn digest_buffered(file: &mut File, cancel: &AtomicBool, buf: &mut [u8]) -> Result<[u8; 32]> {
    let mut h = blake3::Hasher::new();
    loop {
        ensure!(!cancel.load(Ordering::Relaxed), "cancelled");
        let n = file.read(buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(*h.finalize().as_bytes())
}
fn system_codec(f: &Item) -> bool {
    matches!(
        f.ext.as_str(),
        "heic" | "heif" | "avif" | "raw" | "dng" | "cr2" | "cr3" | "arw" | "nef"
    )
}
pub fn decode(f: &Item) -> Result<DynamicImage> {
    let file = local(&f.path, &f.stamp)?;
    if system_codec(f) {
        return wic_decode(&file);
    }
    let mut decoder = ImageReader::new(BufReader::new(file))
        .with_guessed_format()?
        .into_decoder()?;
    let (w, h) = decoder.dimensions();
    ensure!(
        w as u64 * h as u64 <= 64_000_000 && decoder.total_bytes() <= 300_000_000,
        "image too large"
    );
    let rotation = decoder.orientation().ok();
    let mut img = DynamicImage::from_decoder(decoder)?;
    if let Some(r) = rotation {
        img.apply_orientation(r)
    }
    Ok(img)
}
fn photo_headers(f: &mut Item) -> Result<()> {
    let mut reader = BufReader::new(local(&f.path, &f.stamp)?);
    if let Ok(ex) = exif::Reader::new().read_from_container(&mut reader)
        && let Some(field) = ex.get_field(exif::Tag::DateTimeOriginal, exif::In::PRIMARY)
        && let exif::Value::Ascii(v) = &field.value
        && let Some(bytes) = v.first().and_then(|v| v.get(..10))
    {
        f.taken = String::from_utf8_lossy(bytes).replace(':', "-");
    }
    if chrono::NaiveDate::parse_from_str(&f.taken, "%Y-%m-%d").is_err() {
        f.taken.clear()
    }
    reader.rewind()?;
    f.resolution = if system_codec(f) {
        wic(reader.get_ref(), |_, w, h| Ok((w, h)))?
    } else {
        let mut decoder = ImageReader::new(reader)
            .with_guessed_format()?
            .into_decoder()?;
        let (w, h) = decoder.dimensions();
        if decoder.orientation().is_ok_and(|o| o.to_exif() >= 5) {
            (h, w)
        } else {
            (w, h)
        }
    };
    Ok(())
}
fn analyze(f: &mut Item) -> Result<()> {
    let img = decode(f)?;
    let tiny = img
        .resize_exact(9, 8, image::imageops::FilterType::Triangle)
        .to_luma8();
    let mut bits = 0;
    for y in 0..8 {
        for x in 0..8 {
            bits = (bits << 1) | u64::from(tiny[(x, y)][0] > tiny[(x + 1, y)][0]);
        }
    }
    f.visual = Some(bits);
    Ok(())
}
// A BK tree prunes branches outside the maximum Hamming radius.
#[derive(Default)]
struct Node {
    bits: u64,
    index: usize,
    children: HashMap<u32, usize>,
}
pub fn similarity(items: &mut [Item], cancel: &AtomicBool) {
    let mut nodes: Vec<Node> = vec![];
    for i in 0..items.len() {
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        let Some(bits) = items[i].visual else {
            continue;
        };
        if !nodes.is_empty() {
            let mut todo = vec![0usize];
            while let Some(n) = todo.pop() {
                let node = &nodes[n];
                let d = (bits ^ node.bits).count_ones();
                let j = node.index;
                if d <= 10 && (items[i].hash.is_none() || items[i].hash != items[j].hash) {
                    for (a, b) in [(i, j), (j, i)] {
                        if items[a].similar.is_none_or(|(_, old)| d < old) {
                            items[a].similar = Some((b, d))
                        }
                    }
                }
                for (&edge, &child) in &node.children {
                    if edge.abs_diff(d) <= 10 {
                        todo.push(child)
                    }
                }
            }
            let mut n = 0;
            let next = nodes.len();
            loop {
                let d = (bits ^ nodes[n].bits).count_ones();
                if d == 0 {
                    break;
                }
                if let Some(&child) = nodes[n].children.get(&d) {
                    n = child
                } else {
                    nodes[n].children.insert(d, next);
                    break;
                }
            }
            if nodes[n].bits == bits {
                continue;
            }
        }
        nodes.push(Node {
            bits,
            index: i,
            ..Default::default()
        });
    }
}
pub fn scan(roots: Vec<PathBuf>, cancel: &AtomicBool, send: impl Fn(Update)) {
    let mut items = vec![];
    let mut errors = 0;
    let mut stack: Vec<_> = roots.into_iter().filter(|root| !system(root)).collect();
    let mut seen = HashSet::new();
    let accounts = accounts();
    let mut sent = 0;
    while let Some(path) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        if path.to_str().is_none() {
            continue;
        }
        let Ok((stamp, allocated)) = inspect(&path) else {
            errors += 1;
            continue;
        };
        if stamp.unsafe_link()
            || (stamp.attrs & 4 != 0 && path.parent().is_some())
            || stamp.id.1 == 0
            || !seen.insert(stamp.id)
        {
            continue;
        }
        let folder = stamp.attrs & 16 != 0;
        if folder {
            if system(&path) {
                continue;
            }
            if stamp.remote() && !stamp.cloud() {
                errors += 1;
                continue;
            }
            let Ok(entries) = fs::read_dir(&path) else {
                errors += 1;
                continue;
            };
            let mut empty = true;
            for e in entries {
                empty = false;
                if cancel.load(Ordering::Relaxed) {
                    return;
                }
                match e {
                    Ok(x) => stack.push(x.path()),
                    Err(_) => errors += 1,
                }
            }
            if !empty {
                continue;
            }
        }
        let cloud = stamp.cloud() || accounts.iter().any(|p| path.starts_with(p));
        let ext = path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();
        let kind = TYPES
            .iter()
            .position(|t| t.2.split_whitespace().any(|s| s == ext))
            .unwrap_or(6);
        items.push(Item {
            path,
            ext,
            kind,
            stamp,
            allocated,
            folder,
            cloud,
            ..Default::default()
        });
        if items.len() - sent >= 2048 || items.len() == 100 {
            send(Update::Batch(items[sent..].to_vec()));
            sent = items.len()
        }
    }
    if sent < items.len() {
        send(Update::Batch(items[sent..].to_vec()))
    }
    let mut cache = db::open().ok();
    let mut sizes = HashMap::new();
    for f in &items {
        if !f.folder && !f.stamp.remote() {
            *sizes.entry(f.stamp.size).or_insert(0) += 1
        }
    }
    let mut prefixes = HashMap::new();
    let mut dirty = vec![false; items.len()];
    let mut buffer = vec![0; 256 * 1024];
    for (i, f) in items.iter_mut().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        if i % 1024 == 0 {
            send(Update::Progress(i))
        }
        if f.folder || f.stamp.remote() {
            continue;
        }
        f.unique = true;
        let candidate = sizes[&f.stamp.size] > 1;
        // No database query or content read for a unique-size non-photo.
        if !candidate && f.kind != 0 {
            continue;
        }
        if let Some(old) = cache.as_ref().and_then(|c| db::cached(c, f)) {
            f.visual = old.visual;
            f.taken = old.taken;
            f.resolution = old.resolution;
            if candidate {
                f.hash = old.hash;
                f.prefix = old.prefix;
            }
        } else if f.kind == 0 {
            if photo_headers(f).is_err() {
                errors += 1
            } else {
                dirty[i] = true
            }
        }
        if !candidate {
            continue;
        }
        if f.stamp.size > 65536 && f.prefix.is_none() {
            let block = &mut buffer[..8192];
            if local(&f.path, &f.stamp)
                .and_then(|mut file| Ok(file.read_exact(block)?))
                .is_err()
            {
                errors += 1;
                f.unique = false;
                f.hash = None;
                continue;
            }
            f.prefix = Some(*blake3::hash(block).as_bytes());
            dirty[i] = true;
        }
        if let Some(prefix) = f.prefix {
            *prefixes.entry((f.stamp.size, prefix)).or_insert(0usize) += 1;
        }
    }
    // Walk in directory order rather than seeking between random hash buckets.
    let mut progress = std::time::Instant::now();
    for (i, f) in items.iter_mut().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        if !f.unique
            || sizes[&f.stamp.size] < 2
            || f.prefix
                .is_some_and(|prefix| prefixes[&(f.stamp.size, prefix)] < 2)
        {
            continue;
        }
        if f.hash.is_none() {
            if progress.elapsed().as_millis() >= 250 {
                send(Update::Hashing(i));
                progress = std::time::Instant::now();
            }
            f.hash = local(&f.path, &f.stamp)
                .and_then(|mut file| digest_buffered(&mut file, cancel, &mut buffer))
                .ok();
            if f.hash.is_none() {
                f.unique = false;
                errors += 1
            } else {
                dirty[i] = true
            }
        }
    }
    if cancel.load(Ordering::Relaxed) {
        return;
    }
    if let Some(ref mut c) = cache
        && dirty.iter().any(|changed| *changed)
        && db::index(
            c,
            items
                .iter()
                .zip(dirty)
                .filter_map(|(f, changed)| changed.then_some(f)),
        )
        .is_err()
    {
        errors += 1
    }
    send(Update::Done(items, errors))
}

/// Only run after a visual similarity search is requested. Indices in this
/// worker refer to the photo subset until the caller maps them back.
pub fn compare_photos(photos: &mut [Item], cancel: &AtomicBool) {
    let mut changed = Vec::new();
    for f in photos.iter_mut() {
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        if f.visual.is_none() && analyze(f).is_ok() {
            changed.push(&*f)
        }
    }
    if !changed.is_empty()
        && let Ok(mut c) = db::open()
    {
        let _ = db::index(&mut c, changed.into_iter());
    }
    if !cancel.load(Ordering::Relaxed) {
        similarity(photos, cancel)
    }
}
