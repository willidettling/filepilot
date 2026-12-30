use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    path::{Path, PathBuf},
};

pub fn within(p: &Path, root: &Path) -> bool {
    p.starts_with(root)
        || Path::new(&p.to_string_lossy().to_lowercase())
            .starts_with(root.to_string_lossy().to_lowercase())
}
pub const TYPES: [(&str, &str, &str); 7] = [
    (
        "Bilder",
        "Images",
        "jpg jpeg png webp bmp gif tif tiff heic heif avif raw dng cr2 cr3 arw nef",
    ),
    ("Videos", "Videos", "mp4 mkv mov avi m4v webm wmv mpg"),
    (
        "Dokumente",
        "Documents",
        "doc docx pdf ppt pptx xls xlsx txt md odt csv rtf",
    ),
    ("Audio", "Audio", "wav mp3 m4a ogg flac aac"),
    ("Archive", "Archives", "zip rar 7z tar gz bz2"),
    ("Programme", "Apps", "exe dll msi bat cmd"),
    ("Andere", "Other", ""),
];

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stamp {
    pub id: (u32, u64),
    pub size: u64,
    pub modified: u64,
    pub created: u64,
    pub links: u32,
    pub attrs: u32,
    pub tag: u32,
}
impl Stamp {
    pub fn remote(&self) -> bool {
        self.attrs & (0x1000 | 0x40000 | 0x400000) != 0
    }
    pub fn cloud(&self) -> bool {
        self.tag & 0xffff0fff == 0x9000001a
    }
    pub fn unsafe_link(&self) -> bool {
        self.attrs & 0x400 != 0 && !self.cloud()
    }
}
#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct Item {
    pub path: PathBuf,
    pub ext: String,
    pub kind: usize,
    pub stamp: Stamp,
    pub allocated: u64,
    pub folder: bool,
    pub taken: String,
    pub resolution: (u32, u32),
    pub visual: Option<u64>,
    pub similar: Option<(usize, u32)>,
    pub hash: Option<[u8; 32]>,
    #[serde(default)]
    pub prefix: Option<[u8; 32]>,
    pub cloud: bool,
    #[serde(default)]
    pub unique: bool,
}
impl Item {
    pub fn name(&self) -> String {
        self.path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }
    pub fn date(&self, i: usize) -> String {
        if i == 2 {
            return self.taken.clone();
        }
        let ft = if i == 0 {
            self.stamp.modified
        } else {
            self.stamp.created
        };
        DateTime::from_timestamp((ft / 10000000) as i64 - 11644473600, 0)
            .map(|t| t.with_timezone(&Local).format("%Y-%m-%d").to_string())
            .unwrap_or_default()
    }
}
pub fn bytes(n: u64) -> String {
    let mut v = n as f64;
    for unit in ["B", "KB", "MB", "GB"] {
        if v < 1000. {
            return if unit == "B" {
                format!("{n} B")
            } else {
                format!("{v:.1} {unit}")
            };
        }
        v /= 1000.;
    }
    format!("{v:.1} TB")
}
pub type Groups = HashMap<[u8; 32], Vec<usize>>;
pub fn groups(items: &[Item]) -> Groups {
    let mut g = Groups::new();
    for (i, f) in items.iter().enumerate() {
        if let Some(h) = f.hash {
            g.entry(h).or_default().push(i)
        }
    }
    g.retain(|_, v| v.len() > 1);
    g
}
#[derive(Default, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Filter {
    pub clauses: Vec<(bool, Filter)>,
    pub query: String,
    pub name_mode: usize,
    pub kinds: BTreeSet<usize>,
    pub extensions: BTreeSet<String>,
    pub exclude: bool,
    pub min: String,
    pub max: String,
    pub after: String,
    pub before: String,
    pub date: usize,
    pub under: Vec<PathBuf>,
    pub outside: Vec<PathBuf>,
    pub duplicate: usize,
    pub scope: crate::duplicates::Scope,
    pub availability: usize,
    pub decision: usize,
    pub orientation: usize,
    pub width: String,
    pub empty: usize,
}
fn bound(s: &str, n: u64, lower: bool) -> bool {
    s.is_empty()
        || s.parse::<f64>().is_ok_and(|v| {
            if lower {
                n as f64 > v * 1e6
            } else {
                (n as f64) < v * 1e6
            }
        })
}
impl Filter {
    pub fn matches(&self, f: &Item, g: &Groups, s: &Session) -> bool {
        let basic = self.basic(f, g, s);
        self.clauses.iter().fold(basic, |value, (any, next)| {
            if *any {
                value || next.basic(f, g, s)
            } else {
                value && next.basic(f, g, s)
            }
        })
    }
    fn basic(&self, f: &Item, g: &Groups, s: &Session) -> bool {
        let exact = f.hash.is_some_and(|h| g.contains_key(&h));
        let (w, h) = f.resolution;
        let p = &f.path;
        (self.kinds.is_empty() || self.kinds.contains(&f.kind))
            && (self.extensions.is_empty() || self.extensions.contains(&f.ext) != self.exclude)
            && bound(&self.min, f.stamp.size, true)
            && bound(&self.max, f.stamp.size, false)
            && (self.under.is_empty() || self.under.iter().any(|r| within(p, r)))
            && !self.outside.iter().any(|r| within(p, r))
            && (match self.duplicate {
                1 => exact,
                2 => f
                    .similar
                    .is_some_and(|(_, d)| d <= [2, 6, 10][s.sensitivity]),
                3 => !exact && !f.stamp.remote() && !f.folder && f.unique,
                _ => true,
            })
            && (match self.availability {
                1 => f.cloud,
                2 => f.stamp.remote(),
                3 => !f.stamp.remote(),
                4 => f.cloud && !f.stamp.remote(),
                _ => true,
            })
            && (match self.decision {
                1 => s.marked.contains_key(p),
                2 => s.safe(p),
                3 => !s.marked.contains_key(p) && !s.safe(p),
                _ => true,
            })
            && (match self.orientation {
                1 => w > h,
                2 => h > w,
                3 => w == h && w > 0,
                _ => true,
            })
            && (self.width.is_empty() || self.width.parse::<u32>().is_ok_and(|v| w >= v))
            && (match self.empty {
                1 => !f.folder && f.stamp.size == 0,
                2 => f.folder,
                _ => true,
            })
            && ((self.before.is_empty() && self.after.is_empty()) || {
                let d = f.date(self.date);
                !d.is_empty()
                    && (self.before.is_empty() || d < self.before)
                    && (self.after.is_empty() || d > self.after)
            })
            && (self.query.is_empty() || {
                let n = f.name().to_lowercase();
                let q = self.query.to_lowercase();
                match self.name_mode {
                    1 => n.starts_with(&q),
                    2 => n.ends_with(&q),
                    _ => n.contains(&q),
                }
            })
    }
}
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub en: bool,
    pub dark: bool,
    pub large: bool,
    pub big_tiles: bool,
    pub roots: Vec<PathBuf>,
    pub recent: Vec<PathBuf>,
    pub favorites: BTreeSet<PathBuf>,
    pub protected: BTreeSet<PathBuf>,
    pub preferred: Option<PathBuf>,
    pub saved: Vec<Filter>,
    pub filter: Filter,
    pub needs_copy: BTreeSet<PathBuf>,
    pub marked: BTreeMap<PathBuf, (Stamp, usize)>,
    pub keep: BTreeSet<PathBuf>,
    pub photos: Vec<PathBuf>,
    pub cursor: usize,
    pub undo: Vec<Decision>,
    pub sensitivity: usize,
    pub rule: usize,
    pub history: Vec<String>,
    pub moves: Vec<(PathBuf, PathBuf, Stamp)>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Decision {
    path: PathBuf,
    mark: Option<(Stamp, usize)>,
    kept: bool,
    cursor: usize,
}
impl Session {
    pub fn deselect(&mut self, p: &Path) {
        if let Some(mark) = self.marked.remove(p) {
            self.undo.push(Decision {
                path: p.to_owned(),
                mark: Some(mark),
                kept: self.keep.contains(p),
                cursor: self.cursor,
            });
        }
    }
    pub fn safe(&self, p: &Path) -> bool {
        self.keep.contains(p) || self.protected.iter().any(|r| within(p, r))
    }
    pub fn vote(&mut self, f: &Item, reason: usize) {
        let p = &f.path;
        if reason == 5 {
            self.needs_copy.insert(p.clone());
        }
        self.undo.push(Decision {
            path: p.clone(),
            mark: self.marked.get(p).cloned(),
            kept: self.keep.contains(p),
            cursor: self.cursor,
        });
        match reason {
            0 => {
                self.marked.remove(p);
                self.keep.remove(p);
            }
            1 => {
                self.marked.remove(p);
                self.keep.insert(p.clone());
            }
            2 => {}
            _ if !self.safe(p) => {
                self.marked.insert(p.clone(), (f.stamp.clone(), reason));
            }
            _ => {}
        }
    }
    pub fn undo(&mut self) {
        if let Some(d) = self.undo.pop() {
            self.cursor = d.cursor;
            self.marked.remove(&d.path);
            self.keep.remove(&d.path);
            if d.kept {
                self.keep.insert(d.path.clone());
            }
            if let Some(v) = d.mark {
                self.marked.insert(d.path, v);
            }
        }
    }
    pub fn winner(&self, items: &[Item], group: &[usize]) -> Option<usize> {
        group.iter().copied().min_by_key(|i| {
            let f = &items[*i];
            (
                !self.safe(&f.path),
                !self.preferred.as_ref().is_some_and(|p| within(&f.path, p)),
                match self.rule {
                    1 => u64::MAX - f.stamp.modified,
                    2 => f.name().len() as u64,
                    _ => f.stamp.modified,
                },
            )
        })
    }
    pub fn redundant(&self, items: &[Item], g: &Groups, visible: &[usize]) -> Vec<usize> {
        let mut winners = HashMap::new();
        visible
            .iter()
            .copied()
            .filter(|&i| {
                let f = &items[i];
                f.hash
                    .and_then(|h| {
                        g.get(&h).map(|v| {
                            *winners.entry(h).or_insert_with(|| self.winner(items, v)) != Some(i)
                        })
                    })
                    .unwrap_or(false)
                    && !self.safe(&f.path)
            })
            .collect()
    }
}
