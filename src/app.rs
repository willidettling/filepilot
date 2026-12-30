use crate::{
    db,
    model::*,
    operations::{self, Action, Job},
    platform, scan,
};
use gpui::*;
use notify::Watcher;
use std::{
    cell::Cell,
    collections::{HashMap, HashSet, VecDeque},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
#[derive(Clone, Copy, PartialEq, Default)]
pub enum Page {
    #[default]
    Home,
    Files,
    Storage,
    Types,
    Settings,
    Review,
    Viewer,
    Preview,
    History,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Edit {
    Query,
    Minimum,
    Maximum,
    After,
    Before,
    Width,
    Rename,
    Folder,
    Ext,
}
#[derive(Clone, Copy)]
pub enum Pick {
    Add,
    Protect,
    Prefer,
    Include,
    Exclude,
    Copy,
    Move,
    ByDate,
    ByKind,
    ByExtension,
    Favorite,
}
pub type Cx<'a> = Context<'a, Pilot>;
pub type Picture = (usize, bool);
pub struct Pilot {
    pub s: Session,
    pub conn: Option<rusqlite::Connection>,
    pub focus: FocusHandle,
    pub page: Page,
    pub back: Vec<Page>,
    pub forward: Vec<Page>,
    pub items: Vec<Item>,
    pub groups: Groups,
    pub lookup: HashMap<PathBuf, usize>,
    pub visible: Vec<usize>,
    pub total: u64,
    pub chosen: u64,
    pub recover: u64,
    pub anchor: Option<usize>,
    pub current: Option<usize>,
    pub sort: usize,
    pub reverse: bool,
    pub details: bool,
    pub grid: bool,
    pub collapsed: bool,
    pub filters: bool,
    pub edit: Option<Edit>,
    pub rename: String,
    pub folder: String,
    pub ext: String,
    pub columns: [bool; 5],
    pub busy: bool,
    pub processing: bool,
    pub cancel: Arc<AtomicBool>,
    pub status: String,
    pub action: Action,
    pub jobs: Vec<Job>,
    pub watch: Option<notify::RecommendedWatcher>,
    pub scroll: UniformListScrollHandle,
    pub ids: Cell<usize>,
    pub zoom: f32,
    pub compare: Option<usize>,
    pub strip: bool,
    pub cache: HashMap<Picture, Option<Arc<RenderImage>>>,
    pub queue: VecDeque<Picture>,
    pub loading: HashSet<Picture>,
    pub generation: u64,
    pub accounts: Vec<PathBuf>,
    pub drives: Vec<PathBuf>,
    pub pan: Point<Pixels>,
    pub drag: Option<Point<Pixels>>,
    pub original: bool,
    pub advanced: bool,
}
impl Pilot {
    pub fn new(window: &mut Window, cx: &mut Cx) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let mut conn = db::open().ok();
        let s = conn
            .as_ref()
            .and_then(|c| db::load(c).ok())
            .unwrap_or_else(|| {
                conn = None;
                Session::default()
            });
        let mut this = Self {
            s,
            conn,
            focus,
            page: Page::Home,
            back: vec![],
            forward: vec![],
            items: vec![],
            groups: Groups::new(),
            lookup: HashMap::new(),
            visible: vec![],
            total: 0,
            chosen: 0,
            recover: 0,
            anchor: None,
            current: None,
            sort: 0,
            reverse: false,
            details: false,
            grid: false,
            collapsed: false,
            filters: false,
            edit: None,
            rename: String::new(),
            folder: String::new(),
            ext: String::new(),
            columns: [true, true, false, true, true],
            busy: false,
            processing: false,
            cancel: Arc::default(),
            status: String::new(),
            action: Action::Recycle,
            jobs: vec![],
            watch: None,
            scroll: UniformListScrollHandle::new(),
            ids: Cell::new(0),
            zoom: 1.,
            compare: None,
            strip: false,
            cache: HashMap::new(),
            queue: VecDeque::new(),
            loading: HashSet::new(),
            generation: 0,
            accounts: platform::accounts(),
            drives: vec![],
            pan: Point::default(),
            drag: None,
            original: false,
            advanced: false,
        };
        let mask = unsafe { windows::Win32::Storage::FileSystem::GetLogicalDrives() };
        this.drives = (0..26)
            .filter(|i| mask & (1 << i) != 0)
            .map(|i| PathBuf::from(format!("{}:\\", (b'A' + i) as char)))
            .collect();
        let args: Vec<_> = std::env::args_os()
            .skip(1)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute() && p.is_dir())
            .collect();
        if !args.is_empty() {
            this.add(args, cx)
        }
        this
    }
    pub fn t(&self, de: &'static str, en: &'static str) -> &'static str {
        if self.s.en { en } else { de }
    }
    pub fn save(&mut self) {
        if self
            .conn
            .as_ref()
            .is_none_or(|c| db::save(c, &self.s).is_err())
        {
            self.status = self
                .t(
                    "Sitzung konnte nicht gespeichert werden.",
                    "Could not save session.",
                )
                .into()
        }
    }
    pub fn nav(&mut self, p: Page) {
        if self.page != p {
            if self.page != Page::Preview {
                self.back.push(self.page)
            }
            self.forward.clear();
            self.page = p;
        }
        self.edit = None;
        self.compare = None;
        self.refresh()
    }
    pub fn refresh(&mut self) {
        self.anchor = None;
        self.visible = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, f)| {
                if self.page == Page::Review {
                    self.s.marked.contains_key(&f.path)
                } else {
                    self.s.filter.matches(f, &self.groups, &self.s)
                }
            })
            .map(|(i, _)| i)
            .collect();
        let items = &self.items;
        match self.sort {
            1 => self
                .visible
                .sort_unstable_by_key(|&i| std::cmp::Reverse(items[i].stamp.size)),
            2 => self
                .visible
                .sort_unstable_by_key(|&i| std::cmp::Reverse(items[i].stamp.modified)),
            3 => self.visible.sort_unstable_by_key(|&i| items[i].hash),
            4 => self
                .visible
                .sort_unstable_by(|&a, &b| items[a].path.cmp(&items[b].path)),
            _ => self
                .visible
                .sort_by_cached_key(|&i| items[i].name().to_lowercase()),
        }
        if self.reverse {
            self.visible.reverse()
        }
        self.total = self.visible.iter().map(|&i| items[i].stamp.size).sum();
        self.totals()
    }
    pub fn totals(&mut self) {
        self.chosen = self.s.marked.values().map(|(st, _)| st.size).sum();
        let remaining: HashSet<_> = self
            .groups
            .iter()
            .filter(|(_, v)| {
                v.iter()
                    .any(|&i| !self.s.marked.contains_key(&self.items[i].path))
            })
            .map(|(h, _)| *h)
            .collect();
        self.recover = self
            .s
            .marked
            .keys()
            .filter_map(|p| self.lookup.get(p))
            .map(|&i| &self.items[i])
            .filter(|f| {
                !f.folder
                    && !f.stamp.remote()
                    && f.stamp.links == 1
                    && !self.s.safe(&f.path)
                    && (!self.s.needs_copy.contains(&f.path)
                        || f.hash.is_some_and(|h| remaining.contains(&h)))
            })
            .map(|f| f.allocated)
            .sum();
    }
    pub fn add(&mut self, paths: Vec<PathBuf>, cx: &mut Cx) {
        if self.processing {
            return;
        }
        for p in paths {
            if !self.s.roots.contains(&p) {
                self.s.roots.push(p.clone())
            }
            self.s.recent.retain(|x| x != &p);
            self.s.recent.insert(0, p);
            self.s.recent.truncate(6);
        }
        self.nav(Page::Files);
        self.start(cx);
        self.save();
    }
    pub fn pick(&mut self, what: Pick, cx: &mut Cx) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: matches!(what, Pick::Add),
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(p) = paths.first().cloned()
            {
                let _ = this.update(cx, |a, cx| {
                    if a.processing || a.page == Page::Preview {
                        return;
                    }
                    match what {
                        Pick::Add => a.add(paths, cx),
                        Pick::Include => a.s.filter.under.push(p),
                        Pick::Exclude => a.s.filter.outside.push(p),
                        Pick::Protect => {
                            a.s.marked.retain(|k, _| !within(k, &p));
                            a.s.protected.insert(p);
                        }
                        Pick::Prefer => a.s.preferred = Some(p),
                        Pick::Favorite => {
                            a.s.favorites.insert(p);
                        }
                        _ => a.preview(
                            match what {
                                Pick::Copy => Action::Copy(p),
                                Pick::ByDate => Action::ByDate(p),
                                Pick::ByKind => Action::ByKind(p),
                                Pick::ByExtension => Action::ByExtension(p),
                                _ => Action::Move(p),
                            },
                            cx,
                        ),
                    }
                    a.refresh();
                    a.save();
                    cx.notify()
                });
            }
        })
        .detach()
    }
    pub fn start(&mut self, cx: &mut Cx) {
        self.cancel.store(true, Ordering::Relaxed);
        self.cancel = Arc::default();
        let cancel = self.cancel.clone();
        self.generation += 1;
        let gen_id = self.generation;
        self.items.clear();
        self.lookup.clear();
        self.groups.clear();
        self.visible.clear();
        self.current = None;
        self.anchor = None;
        self.cache.clear();
        self.queue.clear();
        self.loading.clear();
        self.watch = None;
        self.total = 0;
        self.busy = true;
        self.status = self.t("Suche läuft …", "Scanning …").into();
        let roots = self.s.roots.clone();
        let (tx, rx) = async_channel::bounded(12);
        std::thread::spawn(move || {
            scan::scan(roots, &cancel, |m| {
                let _ = tx.send_blocking(m);
            })
        });
        cx.spawn(async move |this, cx| {
            while let Ok(msg) = rx.recv().await {
                if !this
                    .update(cx, |a, cx| {
                        if gen_id != a.generation {
                            return false;
                        }
                        match msg {
                            scan::Update::Batch(v) => {
                                let base = a.items.len();
                                for (offset, f) in v.iter().enumerate() {
                                    if (a.page == Page::Review && a.s.marked.contains_key(&f.path))
                                        || (a.page != Page::Review
                                            && a.s.filter.matches(f, &a.groups, &a.s))
                                    {
                                        a.visible.push(base + offset);
                                        a.total += f.stamp.size
                                    }
                                    a.lookup.insert(f.path.clone(), base + offset);
                                }
                                a.items.extend(v);
                            }
                            scan::Update::Progress(n) => {
                                a.status = format!(
                                    "{} {n} / {}",
                                    a.t("Vergleiche", "Comparing"),
                                    a.items.len()
                                )
                            }
                            scan::Update::Done(v, n) => {
                                a.items = v;
                                a.busy = false;
                                a.groups = groups(&a.items);
                                for &i in a.groups.values().flatten() {
                                    let p = &a.items[i].path;
                                    if a.s.marked.contains_key(p) {
                                        a.s.needs_copy.insert(p.clone());
                                    }
                                }
                                a.save();
                                a.refresh();
                                a.status = if n > 0 {
                                    format!(
                                        "{} {n}",
                                        a.t("Nicht vollständig lesbar:", "Could not fully read:")
                                    )
                                } else {
                                    String::new()
                                };
                                a.monitor(cx);
                            }
                            scan::Update::Changed => {
                                a.status = a
                                    .t(
                                        "Dateien geändert · Bitte aktualisieren",
                                        "Files changed · Refresh to update",
                                    )
                                    .into()
                            }
                        }
                        cx.notify();
                        true
                    })
                    .unwrap_or(false)
                {
                    break;
                }
            }
        })
        .detach()
    }
    fn monitor(&mut self, cx: &mut Cx) {
        let (tx, rx) = async_channel::bounded(1);
        if let Ok(mut w) = notify::recommended_watcher(move |e: notify::Result<notify::Event>| {
            if e.is_ok_and(|e| !e.kind.is_access()) {
                let _ = tx.try_send(scan::Update::Changed);
            }
        }) {
            for p in &self.s.roots {
                let _ = w.watch(p, notify::RecursiveMode::Recursive);
            }
            self.watch = Some(w);
            let generation = self.generation;
            cx.spawn(async move |this, cx| {
                if rx.recv().await.is_ok() {
                    let _ = this.update(cx, |a, cx| {
                        if generation == a.generation && !a.processing {
                            a.status = a
                                .t(
                                    "Dateien geändert · Bitte aktualisieren",
                                    "Files changed · Refresh to update",
                                )
                                .into();
                            cx.notify()
                        }
                    });
                }
            })
            .detach()
        }
    }
    pub fn vote(&mut self, i: usize, reason: usize) {
        if let Some(f) = self.items.get(i) {
            if reason >= 3 && f.hash.is_some_and(|h| self.groups.contains_key(&h)) {
                self.s.needs_copy.insert(f.path.clone());
            }
            self.s.vote(f, reason);
        }
    }
    pub fn select(&mut self, n: usize, ctrl: bool, shift: bool) {
        let Some(&i) = self.visible.get(n) else {
            return;
        };
        self.current = Some(i);
        if shift {
            let start = self.anchor.unwrap_or(n);
            for j in start.min(n)..=start.max(n) {
                self.vote(self.visible[j], 4)
            }
        } else {
            if !ctrl
                && self.page != Page::Review
                && self.s.marked.len() == 1
                && let Some(previous) = self.anchor.and_then(|n| self.visible.get(n))
                && *previous != i
                && self
                    .s
                    .marked
                    .get(&self.items[*previous].path)
                    .is_some_and(|(_, r)| *r == 4)
            {
                self.s.marked.remove(&self.items[*previous].path);
            }
            self.vote(
                i,
                if self.s.marked.contains_key(&self.items[i].path) {
                    0
                } else {
                    4
                },
            );
            self.anchor = Some(n)
        }
        if self.page == Page::Review || self.s.filter.decision > 0 {
            self.refresh()
        } else {
            self.totals()
        }
    }
    pub fn preview(&mut self, action: Action, cx: &mut Cx) {
        if self.conn.is_none() {
            self.status = self
                .t(
                    "Schutzliste nicht verfügbar. Änderungen gesperrt.",
                    "Protection list unavailable. Changes disabled.",
                )
                .into();
            return;
        }
        if self.busy || self.processing {
            return;
        }
        let mut jobs = if let Action::Undo(ref d) = action {
            let Some((p, _, stamp)) = self.s.moves.last() else {
                return;
            };
            let Some(&i) = self.lookup.get(p) else {
                self.status = self
                    .t("Ordner erneut einlesen", "Rescan destination folder")
                    .into();
                return;
            };
            vec![Job {
                item: self.items[i].clone(),
                dest: Some(d.clone()),
                witness: None,
                blocked: self.s.safe(p)
                    || self.s.protected.iter().any(|r| within(d, r))
                    || self.items[i].stamp != *stamp,
            }]
        } else {
            operations::plan(&self.s, &self.items, &self.groups, &action)
        };
        self.processing = true;
        self.action = action;
        self.cancel = Arc::default();
        let cancel = self.cancel.clone();
        self.status = self.t("Prüfe Auswahl …", "Checking selection …").into();
        let task = cx.background_executor().spawn(async move {
            operations::validate(&mut jobs, &cancel);
            jobs
        });
        cx.spawn(async move |this, cx| {
            let jobs = task.await;
            let _ = this.update(cx, |a, cx| {
                a.processing = false;
                a.status.clear();
                if !a.cancel.load(Ordering::Relaxed) {
                    a.jobs = jobs;
                    a.nav(Page::Preview)
                }
                cx.notify()
            });
        })
        .detach()
    }
    pub fn commit(&mut self, cx: &mut Cx) {
        if self.processing || self.page != Page::Preview {
            return;
        }
        let jobs = std::mem::take(&mut self.jobs);
        let action = self.action.clone();
        let cancel = self.cancel.clone();
        self.processing = true;
        self.watch = None;
        self.status = self.t("In Arbeit …", "Working …").into();
        let (tx, rx) = async_channel::bounded(64);
        std::thread::spawn(move || {
            for j in jobs {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let r = operations::execute(&action, &j, &cancel);
                if tx.send_blocking((j, r)).is_err() {
                    break;
                }
            }
        });
        cx.spawn(async move |this, cx| {
            let (mut ok, mut skip, mut failed) = (0, 0, 0);
            while let Ok((j, r)) = rx.recv().await {
                if this
                    .update(cx, |a, cx| {
                        let p = j.item.path;
                        let label = match r {
                            Ok(stamp) => {
                                ok += 1;
                                if let (Some(st), Some(d)) = (stamp, &j.dest) {
                                    if matches!(a.action, Action::Undo(_)) {
                                        a.s.moves.pop();
                                    } else {
                                        a.s.moves.push((d.clone(), p.clone(), st))
                                    }
                                }
                                a.s.marked.remove(&p);
                                a.t("Erledigt", "Done")
                            }
                            Err(_) if j.blocked => {
                                skip += 1;
                                a.t("Übersprungen", "Skipped")
                            }
                            Err(_) => {
                                failed += 1;
                                a.t(
                                    "Fehlgeschlagen · Zugriff und Änderungen prüfen",
                                    "Failed · Check access and changes",
                                )
                            }
                        };
                        a.s.history
                            .push(format!("{label} · {:?} · {}", a.action, p.display()));
                        if a.s.history.len() > 10000 {
                            a.s.history.drain(..1000);
                        }
                        let n = ok + skip + failed;
                        if n % 100 == 0 {
                            a.status = format!("{} {n}", a.t("Bearbeitet", "Processed"));
                            a.save();
                            cx.notify()
                        }
                    })
                    .is_err()
                {
                    return;
                }
            }
            let _ = this.update(cx, |a, cx| {
                a.processing = false;
                a.s.undo.clear();
                a.nav(Page::History);
                a.start(cx);
                a.s.history.push(format!(
                    "{ok} ✓   {skip} ×   {failed} {}   {} {}",
                    a.t("fehlgeschlagen", "failed"),
                    a.s.marked.len(),
                    a.t("verbleibend", "remaining")
                ));
                a.save();
                cx.notify()
            });
        })
        .detach()
    }
    pub fn edit_value(&mut self, e: Edit) -> &mut String {
        let f = &mut self.s.filter;
        match e {
            Edit::Query => &mut f.query,
            Edit::Minimum => &mut f.min,
            Edit::Maximum => &mut f.max,
            Edit::After => &mut f.after,
            Edit::Before => &mut f.before,
            Edit::Width => &mut f.width,
            Edit::Rename => &mut self.rename,
            Edit::Folder => &mut self.folder,
            Edit::Ext => &mut self.ext,
        }
    }
    pub fn create_folder(&mut self, cx: &mut Cx) {
        let Some(root) = self.s.roots.first() else {
            return;
        };
        let name = Path::new(&self.folder);
        if name.file_name() != Some(name.as_os_str())
            || self.folder.contains(':')
            || self.conn.is_none()
            || self.s.safe(root)
            || platform::system(root)
            || !platform::inspect(root).is_ok_and(|(s, _)| !s.unsafe_link() && !s.remote())
            || std::fs::create_dir(root.join(name)).is_err()
        {
            self.status = self
                .t(
                    "Ordner konnte nicht erstellt werden",
                    "Could not create folder",
                )
                .into()
        } else {
            self.folder.clear();
            self.start(cx)
        }
    }
}
