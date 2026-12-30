use crate::{model::*, platform::*, scan::digest};
use anyhow::{Result, ensure};
use std::{
    fs::{self, File},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Recycle,
    Copy(PathBuf),
    Move(PathBuf),
    ByExtension(PathBuf),
    ByDate(PathBuf),
    ByKind(PathBuf),
    Rename(String),
    Trim,
    DateName,
    Undo(PathBuf),
    Pin,
    Release,
}
#[derive(Clone)]
pub struct Job {
    pub item: Item,
    pub dest: Option<PathBuf>,
    pub witness: Option<Item>,
    pub blocked: bool,
}

fn destination(action: &Action, f: &Item, n: usize) -> Option<PathBuf> {
    let p = &f.path;
    let name = p.file_name()?;
    let date = if f.taken.is_empty() {
        f.date(0)
    } else {
        f.taken.clone()
    };
    let rename = |stem: String| {
        let mut new = stem;
        if let Some(e) = p.extension() {
            new.push('.');
            new.push_str(&e.to_string_lossy())
        }
        p.with_file_name(new)
    };
    Some(match action {
        Action::Copy(d) | Action::Move(d) => d.join(name),
        Action::ByExtension(d) => d
            .join(if f.ext.is_empty() { "_" } else { &f.ext })
            .join(name),
        Action::ByKind(d) => d.join(TYPES[f.kind].1).join(name),
        Action::ByDate(d) => d.join(date.get(..4)?).join(date.get(5..7)?).join(name),
        Action::Rename(prefix) if !prefix.is_empty() && !prefix.contains(['/', '\\', ':']) => {
            rename(format!("{prefix}-{n:04}"))
        }
        Action::DateName => rename(format!("{date}-{n:04}")),
        Action::Trim => {
            let stem = p.file_stem()?.to_str()?;
            let (base, suffix) = stem.strip_suffix(')')?.rsplit_once(" (")?;
            suffix.parse::<u32>().ok()?;
            rename(base.to_owned())
        }
        Action::Undo(d) => d.clone(),
        _ => return None,
    })
}
pub fn plan(s: &Session, items: &[Item], groups: &Groups, action: &Action) -> Vec<Job> {
    let mut jobs = vec![];
    let mut remaining = std::collections::HashMap::new();
    for f in items {
        let Some((stamp, _)) = s.marked.get(&f.path) else {
            continue;
        };
        let mut blocked = stamp != &f.stamp || f.folder || system(&f.path) || f.stamp.unsafe_link();
        if !matches!(action, Action::Copy(_)) {
            blocked |= s.safe(&f.path) || f.stamp.links != 1 || f.stamp.attrs & 1 != 0;
        }
        if matches!(action, Action::Pin | Action::Release) {
            blocked |= !f.stamp.cloud()
                || (*action == Action::Release
                    && (sync_status(&f.stamp) != Some(true) || f.stamp.remote()));
        } else {
            blocked |= f.stamp.remote();
        }
        if f.stamp.cloud() && !matches!(action, Action::Copy(_) | Action::Pin) {
            blocked |= sync_status(&f.stamp) != Some(true)
        }
        let mut witness = None;
        if matches!(action, Action::Recycle)
            && let Some(v) = f.hash.and_then(|h| groups.get(&h))
        {
            witness = remaining
                .entry(f.hash)
                .or_insert_with(|| {
                    v.iter()
                        .map(|&j| &items[j])
                        .find(|other| {
                            !s.marked.contains_key(&other.path) && other.stamp.id != f.stamp.id
                        })
                        .cloned()
                })
                .clone();
            blocked |= witness.is_none();
        }
        if *action == Action::Recycle && s.needs_copy.contains(&f.path) {
            blocked |= witness.is_none()
        }
        let dest = destination(action, f, jobs.len() + 1);
        if !matches!(action, Action::Recycle | Action::Pin | Action::Release) {
            blocked |= dest
                .as_ref()
                .is_none_or(|d| !valid_target(d) || s.protected.iter().any(|p| within(d, p)));
        }
        jobs.push(Job {
            item: f.clone(),
            dest,
            witness,
            blocked,
        })
    }
    jobs
}
fn valid_target(p: &Path) -> bool {
    p.is_absolute()
        && !p.try_exists().unwrap_or(true)
        && !system(p)
        && p.components().skip(2).all(|c| {
            matches!(c, std::path::Component::Normal(_))
                && !c.as_os_str().to_string_lossy().contains(':')
        })
        && p.ancestors()
            .skip(1)
            .filter(|d| d.exists())
            .all(|d| inspect(d).is_ok_and(|(s, _)| !s.unsafe_link() && !s.remote()))
}
fn verified(job: &Job, cancel: &AtomicBool) -> Result<Option<File>> {
    let f = &job.item;
    ensure!(
        !job.blocked && inspect(&f.path)?.0 == f.stamp,
        "changed or protected"
    );
    ensure!(
        f.path
            .ancestors()
            .skip(1)
            .all(|d| inspect(d).is_ok_and(|(s, _)| !s.unsafe_link())),
        "link"
    );
    if let Some(d) = &job.dest {
        ensure!(valid_target(d), "conflict")
    }
    if job.dest.is_none() && !f.stamp.remote() && !f.stamp.cloud() {
        check_delete_access(&f.path)?;
    }
    if let Some(w) = &job.witness {
        let mut source = local(&f.path, &f.stamp)?;
        let mut other = local(&w.path, &w.stamp)?;
        let mut a = [0; 32768];
        let mut b = [0; 32768];
        loop {
            ensure!(!cancel.load(Ordering::Relaxed), "cancelled");
            let n = source.read(&mut a)?;
            if n == 0 {
                break;
            }
            other.read_exact(&mut b[..n])?;
            ensure!(a[..n] == b[..n], "different")
        }
        ensure!(other.read(&mut b)? == 0, "different");
        return Ok(Some(other));
    }
    Ok(None)
}
pub fn validate(jobs: &mut [Job], cancel: &AtomicBool) {
    let mut targets = std::collections::HashSet::new();
    for j in jobs {
        j.blocked |= verified(j, cancel).is_err()
            || j.dest
                .as_ref()
                .is_some_and(|p| !targets.insert(p.to_string_lossy().to_lowercase()));
    }
}
pub fn execute(action: &Action, j: &Job, cancel: &AtomicBool) -> Result<Option<Stamp>> {
    let _guard = verified(j, cancel)?;
    ensure!(!cancel.load(Ordering::Relaxed), "cancelled");
    let f = &j.item;
    let p = &f.path;
    match action {
        Action::Recycle => recycle(p, &f.stamp)?,
        Action::Pin | Action::Release => pin(p, *action == Action::Pin)?,
        _ => {
            let d = j
                .dest
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("missing destination"))?;
            fs::create_dir_all(d.parent().ok_or_else(|| anyhow::anyhow!("invalid path"))?)?;
            ensure!(valid_target(d), "conflict");
            if matches!(action, Action::Copy(_)) {
                let mut source = local(p, &f.stamp)?;
                let hash = digest(&mut source, cancel)?;
                use std::io::Seek;
                source.rewind()?;
                let mut target = File::create_new(d)?;
                std::io::copy(&mut source, &mut target)?;
                target.flush()?;
                drop(target);
                ensure!(
                    digest(&mut File::open(d)?, cancel)? == hash,
                    "incomplete copy"
                )
            } else {
                ensure!(inspect(p)?.0 == f.stamp, "changed");
                // MoveFileW fails if the destination exists. Restrict moves to the same volume.
                ensure!(
                    inspect(d.parent().unwrap_or(d))?.0.id.0 == f.stamp.id.0,
                    "different volume"
                );
                unsafe {
                    windows::Win32::Storage::FileSystem::MoveFileW(
                        &windows::core::HSTRING::from(p.as_os_str()),
                        &windows::core::HSTRING::from(d.as_os_str()),
                    )?;
                }
                return Ok(Some(inspect(d)?.0));
            }
        }
    }
    Ok(None)
}
