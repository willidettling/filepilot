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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skip {
    Changed,
    Protected,
    Folder,
    HardLink,
    ReadOnly,
    Online,
    Sync,
    AllSelected,
    MissingCopy,
    Conflict,
    Access,
}

#[derive(Clone)]
pub struct Job {
    pub item: Item,
    pub dest: Option<PathBuf>,
    pub witness: Option<Item>,
    pub blocked: Option<Skip>,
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
        let copy = matches!(action, Action::Copy(_));
        let mut blocked = if stamp != &f.stamp {
            Some(Skip::Changed)
        } else if f.folder {
            Some(Skip::Folder)
        } else if system(&f.path) || f.stamp.unsafe_link() || (!copy && s.safe(&f.path)) {
            Some(Skip::Protected)
        } else if !copy && f.stamp.links != 1 {
            Some(Skip::HardLink)
        } else if !copy && f.stamp.attrs & 1 != 0 {
            Some(Skip::ReadOnly)
        } else if f.stamp.remote() && *action != Action::Pin {
            Some(Skip::Online)
        } else if (matches!(action, Action::Pin | Action::Release) && !f.stamp.cloud())
            || (f.stamp.cloud()
                && !copy
                && *action != Action::Pin
                && sync_status(&f.stamp) != Some(true))
        {
            Some(Skip::Sync)
        } else {
            None
        };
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
            if witness.is_none() {
                blocked.get_or_insert(Skip::AllSelected);
            }
        } else if *action == Action::Recycle && s.needs_copy.contains(&f.path) {
            blocked.get_or_insert(Skip::MissingCopy);
        }
        let dest = destination(action, f, jobs.len() + 1);
        if !matches!(action, Action::Recycle | Action::Pin | Action::Release)
            && dest
                .as_ref()
                .is_none_or(|d| !valid_target(d) || s.protected.iter().any(|p| within(d, p)))
        {
            blocked.get_or_insert(Skip::Conflict);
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
/// Resolve only fully selected groups from the current preview. Removing the
/// chosen paths from the selection never changes their contents or protection.
pub fn keep_one_per_group(s: &mut Session, items: &[Item], groups: &Groups, jobs: &[Job]) {
    let hashes: std::collections::HashSet<_> = jobs
        .iter()
        .filter(|j| j.blocked == Some(Skip::AllSelected))
        .filter_map(|j| j.item.hash)
        .collect();
    for h in hashes {
        if let Some(group) = groups.get(&h)
            && group.iter().all(|&i| s.marked.contains_key(&items[i].path))
            && let Some(i) = s.winner(items, group)
        {
            s.deselect(&items[i].path);
        }
    }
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
fn verified(job: &Job, cancel: &AtomicBool) -> Result<Option<File>, Skip> {
    let f = &job.item;
    if let Some(reason) = job.blocked {
        return Err(reason);
    }
    if inspect(&f.path).map_err(|_| Skip::Access)?.0 != f.stamp {
        return Err(Skip::Changed);
    }
    if !f
        .path
        .ancestors()
        .skip(1)
        .all(|d| inspect(d).is_ok_and(|(s, _)| !s.unsafe_link()))
    {
        return Err(Skip::Protected);
    }
    if let Some(d) = &job.dest
        && !valid_target(d)
    {
        return Err(Skip::Conflict);
    }
    if job.dest.is_none() && !f.stamp.remote() && !f.stamp.cloud() {
        check_delete_access(&f.path).map_err(|_| Skip::Access)?;
    }
    if let Some(w) = &job.witness {
        let mut source = local(&f.path, &f.stamp).map_err(|_| Skip::Access)?;
        let mut other = local(&w.path, &w.stamp).map_err(|_| Skip::MissingCopy)?;
        let mut a = [0; 32768];
        let mut b = [0; 32768];
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(Skip::Access);
            }
            let n = source.read(&mut a).map_err(|_| Skip::Access)?;
            if n == 0 {
                break;
            }
            other
                .read_exact(&mut b[..n])
                .map_err(|_| Skip::MissingCopy)?;
            if a[..n] != b[..n] {
                return Err(Skip::MissingCopy);
            }
        }
        if other.read(&mut b).map_err(|_| Skip::MissingCopy)? != 0 {
            return Err(Skip::MissingCopy);
        }
        return Ok(Some(other));
    }
    Ok(None)
}
pub fn validate(jobs: &mut [Job], cancel: &AtomicBool) {
    let mut targets = std::collections::HashSet::new();
    for j in jobs {
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        if let Err(reason) = verified(j, cancel) {
            j.blocked = Some(reason);
        } else if j
            .dest
            .as_ref()
            .is_some_and(|p| !targets.insert(p.to_string_lossy().to_lowercase()))
        {
            j.blocked = Some(Skip::Conflict);
        }
    }
}
pub fn execute(action: &Action, j: &Job, cancel: &AtomicBool) -> Result<Option<Stamp>> {
    let _guard = verified(j, cancel).map_err(|reason| anyhow::anyhow!("{reason:?}"))?;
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
