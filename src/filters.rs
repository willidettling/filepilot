use crate::{
    app::*,
    model::*,
    operations::{self, Action, Skip},
    ui::*,
};
use gpui::{prelude::*, *};
use std::collections::BTreeMap;
impl Pilot {
    pub fn chips(&self, cx: &Cx) -> Div {
        let f = &self.s.filter;
        let mut d = col();
        let mut bar = row().flex_wrap();
        macro_rules! chip {
            ($condition:expr,$text:expr,$change:expr) => {
                if $condition {
                    bar = bar.child(
                        self.btn(cx, format!("{} ×", $text), 0, move |a, _, _| {
                            ($change)(&mut a.s.filter);
                            a.refresh()
                        })
                        .bg(self.active()),
                    )
                }
            };
        }
        for &i in &f.kinds {
            chip!(
                true,
                self.t(TYPES[i].0, TYPES[i].1),
                move |f: &mut Filter| {
                    f.kinds.remove(&i);
                }
            )
        }
        for e in &f.extensions {
            let e = e.clone();
            chip!(
                true,
                format!("{}.{e}", if f.exclude { "−" } else { "" }),
                |f: &mut Filter| {
                    f.extensions.remove(&e);
                }
            )
        }
        let dup = [
            self.t("Alle Dateien", "All files"),
            self.t("Duplikate", "Duplicates"),
            self.t("Ähnlich", "Similar"),
            self.t("Einmalig", "Unique"),
        ];
        let cloud = [
            self.t("Verfügbarkeit", "Availability"),
            "Cloud",
            "Online",
            self.t("Lokal", "Local"),
            self.t("Cloud lokal", "Cloud local"),
        ];
        let decision = [
            self.t("Status", "Decision"),
            self.t("Ausgewählt", "Selected"),
            self.t("Geschützt", "Protected"),
            self.t("Offen", "Unreviewed"),
        ];
        let orientation = [
            self.t("Format", "Shape"),
            self.t("Quer", "Landscape"),
            self.t("Hoch", "Portrait"),
            "1:1",
        ];
        let empty = [
            self.t("Leere Elemente", "Empty items"),
            self.t("Leere Dateien", "Empty files"),
            self.t("Leere Ordner", "Empty folders"),
        ];
        let date = [
            self.t("Geändert", "Modified"),
            self.t("Erstellt", "Created"),
            self.t("Aufnahme", "Taken"),
        ];
        let names = [
            self.t("Enthält", "Contains"),
            self.t("Beginnt", "Starts"),
            self.t("Endet", "Ends"),
        ];
        chip!(
            !f.query.is_empty(),
            format!("{} {}", names[f.name_mode], f.query),
            |f: &mut Filter| f.query.clear()
        );
        chip!(f.duplicate != 0, dup[f.duplicate], |f: &mut Filter| f
            .duplicate =
            0);
        chip!(
            f.availability != 0,
            cloud[f.availability],
            |f: &mut Filter| f.availability = 0
        );
        chip!(f.decision != 0, decision[f.decision], |f: &mut Filter| f
            .decision =
            0);
        chip!(
            f.orientation != 0,
            orientation[f.orientation],
            |f: &mut Filter| f.orientation = 0
        );
        chip!(f.empty != 0, empty[f.empty], |f: &mut Filter| f.empty = 0);
        chip!(
            !f.min.is_empty(),
            format!("> {} MB", f.min),
            |f: &mut Filter| f.min.clear()
        );
        chip!(
            !f.max.is_empty(),
            format!("< {} MB", f.max),
            |f: &mut Filter| f.max.clear()
        );
        chip!(
            !f.width.is_empty(),
            format!("≥ {} px", f.width),
            |f: &mut Filter| f.width.clear()
        );
        chip!(
            !f.after.is_empty(),
            format!("{} > {}", date[f.date], f.after),
            |f: &mut Filter| f.after.clear()
        );
        chip!(
            !f.before.is_empty(),
            format!("{} < {}", date[f.date], f.before),
            |f: &mut Filter| f.before.clear()
        );
        for (i, p) in f.under.iter().enumerate() {
            chip!(true, p.display(), move |f: &mut Filter| {
                f.under.remove(i);
            })
        }
        for (i, p) in f.outside.iter().enumerate() {
            chip!(
                true,
                format!("− {}", p.display()),
                move |f: &mut Filter| {
                    f.outside.remove(i);
                }
            )
        }
        bar = bar
            .child(self.btn(
                cx,
                if self.filters {
                    self.t("Fertig", "Done")
                } else {
                    "+ Filter"
                },
                0,
                |a, _, _| a.filters = !a.filters,
            ))
            .child(self.btn(cx, self.t("Zurücksetzen", "Reset"), 0, |a, _, _| {
                a.s.filter = Filter::default();
                a.refresh()
            }));
        for (i, (any, _)) in f.clauses.iter().enumerate() {
            chip!(
                true,
                format!(
                    "{} {}",
                    if *any {
                        self.t("ODER", "OR")
                    } else {
                        self.t("UND", "AND")
                    },
                    i + 1
                ),
                move |f: &mut Filter| {
                    f.clauses.remove(i);
                }
            );
        }
        d = d.child(bar.id("chips").max_h(px(96.)).overflow_y_scroll());
        if self.filters {
            let mut r = row().flex_wrap();
            for (i, &(de, en, _)) in TYPES.iter().enumerate() {
                r = r.child(self.btn(
                    cx,
                    self.t(de, en),
                    if f.kinds.contains(&i) { ACCENT } else { 0 },
                    move |a, _, _| {
                        if !a.s.filter.kinds.remove(&i) {
                            a.s.filter.kinds.insert(i);
                        }
                        a.refresh()
                    },
                ))
            }
            macro_rules! cycle {
                ($field:ident,$labels:ident) => {
                    r = r.child(self.btn(
                        cx,
                        format!("{} ▾", $labels[f.$field]),
                        0,
                        move |a, _, _| {
                            a.s.filter.$field = (a.s.filter.$field + 1) % $labels.len();
                            if a.s.filter.duplicate == 1 {
                                a.sort = 3
                            }
                            a.refresh()
                        },
                    ))
                };
            }
            cycle!(duplicate, dup);
            cycle!(availability, cloud);
            cycle!(decision, decision);
            cycle!(orientation, orientation);
            cycle!(empty, empty);
            cycle!(name_mode, names);
            r = r
                .child(self.btn(
                    cx,
                    self.t("Endungen …", "Extensions …"),
                    0,
                    |a, _, _| a.nav(Page::Types),
                ))
                .child(self.field(cx, Edit::Minimum, "> MB", &f.min))
                .child(self.field(cx, Edit::Maximum, "< MB", &f.max))
                .child(self.field(cx, Edit::Width, "≥ px", &f.width));
            cycle!(date, date);
            r = r
                .child(self.field(
                    cx,
                    Edit::After,
                    self.t("Nach J-M-T", "After Y-M-D"),
                    &f.after,
                ))
                .child(self.field(
                    cx,
                    Edit::Before,
                    self.t("Vor J-M-T", "Before Y-M-D"),
                    &f.before,
                ))
                .child(self.btn(cx, "< 2020", 0, |a, _, _| {
                    a.s.filter.before = "2020-01-01".into();
                    a.refresh()
                }))
                .child(self.pick_btn(cx, self.t("+ Ort", "+ Location"), Pick::Include))
                .child(self.pick_btn(cx, self.t("− Ort", "− Location"), Pick::Exclude))
                .child(
                    self.btn(cx, self.t("Speichern", "Save filter"), 0, |a, _, _| {
                        if !a.s.saved.contains(&a.s.filter) {
                            a.s.saved.push(a.s.filter.clone())
                        }
                    }),
                );
            for (i, _) in self.s.saved.iter().enumerate() {
                r = r
                    .child(self.btn(cx, format!("★ {}", i + 1), 0, move |a, _, _| {
                        a.s.filter = a.s.saved[i].clone();
                        a.refresh()
                    }))
                    .child(self.btn(cx, self.t("UND", "AND"), 0, move |a, _, _| {
                        let mut next = a.s.saved[i].clone();
                        next.clauses.clear();
                        a.s.filter.clauses.push((false, next));
                        a.refresh()
                    }))
                    .child(self.btn(cx, self.t("ODER", "OR"), 0, move |a, _, _| {
                        let mut next = a.s.saved[i].clone();
                        next.clauses.clear();
                        a.s.filter.clauses.push((true, next));
                        a.refresh()
                    }))
                    .child(self.btn(cx, "×", 0, move |a, _, _| {
                        a.s.saved.remove(i);
                    }));
            }
            d = d.child(r.id("filter-panel").max_h(px(190.)).overflow_y_scroll());
        }
        if f.duplicate == 1 && !self.busy {
            d = d.child(self.scope_controls(cx));
            let rule = [
                self.t("Älteste behalten", "Keep oldest"),
                self.t("Neueste behalten", "Keep newest"),
                self.t("Kürzester Name", "Shortest name"),
            ][self.s.rule];
            d = d.child(
                row()
                    .flex_wrap()
                    .child(self.btn(cx, rule, 0, |a, _, _| a.s.rule = (a.s.rule + 1) % 3))
                    .child(self.pick_btn(
                        cx,
                        self.t("Ordner bevorzugen", "Prefer folder"),
                        Pick::Prefer,
                    ))
                    .child(self.btn(
                        cx,
                        self.t("Kopien vormerken", "Mark extra copies"),
                        ACCENT,
                        |a, _, cx| a.mark_exact(cx),
                    )),
            );
        }
        if f.duplicate == 2 {
            d = d.child(self.btn(
                cx,
                [
                    self.t("Fast identisch", "Almost identical"),
                    self.t("Sehr ähnlich", "Very similar"),
                    self.t("Ähnlich", "Similar"),
                ][self.s.sensitivity],
                0,
                |a, _, _| {
                    a.s.sensitivity = (a.s.sensitivity + 1) % 3;
                    a.refresh()
                },
            ))
        }
        d
    }
    fn counts(&self) -> BTreeMap<String, (usize, u64, usize)> {
        let mut out = BTreeMap::new();
        for f in &self.items {
            if !f.folder {
                let v = out.entry(f.ext.clone()).or_insert((0, 0, f.kind));
                v.0 += 1;
                v.1 += f.stamp.size;
            }
        }
        out
    }
    pub fn types(&self, cx: &Cx) -> Div {
        let mut d = col()
            .child(title(self.t("Dateitypen", "File types")))
            .child(self.t(
                "Die Dateinamen bleiben unverändert.",
                "This leaves file names unchanged.",
            ))
            .child(
                row()
                    .flex_wrap()
                    .child(self.field(cx, Edit::Ext, self.t("Endung", "Extension"), &self.ext))
                    .child(self.btn(
                        cx,
                        if self.s.filter.exclude {
                            self.t("Ausschließen", "Exclude")
                        } else {
                            self.t("Einschließen", "Include")
                        },
                        0,
                        |a, _, _| a.s.filter.exclude = !a.s.filter.exclude,
                    ))
                    .child(self.btn(
                        cx,
                        self.t("Treffer anzeigen", "Show matches"),
                        ACCENT,
                        |a, _, _| a.nav(Page::Files),
                    )),
            );
        let counts = self.counts();
        let total = counts.values().map(|x| x.1).sum::<u64>().max(1);
        for (ext, (count, size, k)) in counts {
            if !ext.contains(self.ext.trim_start_matches('.')) {
                continue;
            }
            let check = self.s.filter.extensions.contains(&ext);
            d = d.child(self.btn(
                cx,
                format!(
                    "{}  .{}      {}   ·   {}   ·   {}   ·   {:.1} %",
                    if check { "☑" } else { "☐" },
                    ext,
                    self.t(TYPES[k].0, TYPES[k].1),
                    count,
                    bytes(size),
                    size as f64 * 100. / total as f64
                ),
                if check { ACCENT } else { 0 },
                move |a, _, _| {
                    if !a.s.filter.extensions.remove(&ext) {
                        a.s.filter.extensions.insert(ext.clone());
                    }
                },
            ))
        }
        d
    }
    pub fn storage(&self, cx: &Cx) -> Div {
        let mut d = col().child(title(self.t("Speicher", "Storage")));
        let mut folders = BTreeMap::new();
        for f in &self.items {
            if let Some(parent) = f.path.parent() {
                *folders.entry(parent).or_insert(0u64) += f.allocated
            }
        }
        let mut dirs = folders.into_iter().collect::<Vec<_>>();
        dirs.sort_by_key(|v| std::cmp::Reverse(v.1));
        let total = dirs.iter().map(|(_, s)| s).sum::<u64>().max(1);
        for (path, n) in dirs.into_iter().take(5) {
            let path = path.to_owned();
            d = d
                .child(self.btn(
                    cx,
                    format!("{}    {}", bytes(n), path.display()),
                    0,
                    move |a, _, _| {
                        a.s.filter = Filter {
                            under: vec![path.clone()],
                            ..Default::default()
                        };
                        a.nav(Page::Files)
                    },
                ))
                .child(
                    div()
                        .h(px(5.))
                        .rounded_md()
                        .bg(rgb(ACCENT))
                        .w(relative(n as f32 / total as f32)),
                )
        }
        let mut r = row().flex_wrap();
        for (i, l) in [
            self.t("Größte Dateien", "Largest files"),
            self.t("Duplikate", "Duplicates"),
            self.t("Videos > 500 MB", "Videos > 500 MB"),
            self.t("Alte Downloads", "Old downloads"),
            self.t("Leere Dateien", "Empty files"),
            self.t("Leere Ordner", "Empty folders"),
            self.t("Archive", "Archives"),
            ".tmp",
            self.t("Dateitypen", "File types"),
        ]
        .into_iter()
        .enumerate()
        {
            r = r.child(self.btn(cx, l, 0, move |a, _, _| {
                let mut f = Filter::default();
                a.sort = 1;
                match i {
                    1 => {
                        f.duplicate = 1;
                        a.sort = 3
                    }
                    2 => {
                        f.kinds.insert(1);
                        f.min = "500".into()
                    }
                    3 => {
                        if let Some(p) = std::env::var_os("USERPROFILE") {
                            f.under.push(std::path::PathBuf::from(p).join("Downloads"))
                        }
                        f.before =
                            (chrono::Local::now().date_naive() - chrono::Months::new(6)).to_string()
                    }
                    4 | 5 => f.empty = i - 3,
                    6 => {
                        f.kinds.insert(4);
                    }
                    7 => {
                        f.extensions.insert("tmp".into());
                    }
                    8 => {
                        a.nav(Page::Types);
                        return;
                    }
                    _ => {}
                }
                a.s.filter = f;
                a.nav(Page::Files)
            }))
        }
        d.child(r).child(
            row()
                .child(self.field(
                    cx,
                    Edit::Folder,
                    self.t("Neuer Ordner am ersten Ort", "New folder in first location"),
                    &self.folder,
                ))
                .child(self.btn(cx, self.t("Erstellen", "Create"), 0, |a, _, cx| {
                    a.create_folder(cx)
                })),
        )
    }
    pub fn actions(&self, cx: &Cx) -> Div {
        let mut d = col().child(
            row()
                .flex_wrap()
                .child(title(self.t("Auswahl prüfen", "Review selection")))
                .child(format!(
                    "{} · {}  /  ≈ {} {}",
                    self.s.marked.len(),
                    bytes(self.chosen),
                    bytes(self.recover),
                    self.t("lokal", "on disk")
                ))
                .child(self.btn(cx, self.t("Leeren", "Clear"), 0, |a, _, _| {
                    a.s.marked.clear();
                    a.refresh()
                }))
                .child(self.btn(cx, self.t("↶ Zurück", "↶ Undo"), 0, |a, _, _| {
                    a.s.undo();
                    a.refresh()
                })),
        );
        if self.busy && !self.s.marked.is_empty() {
            return d.child(self.t(
                "Nach der Suche können Sie Dateien löschen.",
                "Delete will be available once the scan finishes.",
            ));
        }
        if self.s.marked.is_empty() {
            return d;
        }
        if self.visible.len() != self.s.marked.len() {
            d = d.child(self.t(
                "Fehlende Dateien werden übersprungen.",
                "Missing files will be skipped.",
            ))
        }
        let mut r = row()
            .flex_wrap()
            .child(self.btn(
                cx,
                self.t("Dateien löschen …", "Delete files …"),
                DANGER,
                |a, _, cx| a.preview(Action::Recycle, cx),
            ))
            .child(self.pick_btn(cx, self.t("Kopieren", "Copy"), Pick::Copy))
            .child(self.pick_btn(cx, self.t("Verschieben", "Move"), Pick::Move))
            .child(
                self.btn(cx, self.t("Organisieren", "Organize"), 0, |a, _, _| {
                    a.advanced = !a.advanced
                }),
            );
        if self.visible.iter().any(|&i| self.items[i].cloud) {
            r = r
                .child(self.btn(
                    cx,
                    self.t("Offline behalten", "Always keep offline"),
                    0,
                    |a, _, cx| a.preview(Action::Pin, cx),
                ))
                .child(self.btn(
                    cx,
                    self.t("Lokal freigeben", "Free local space"),
                    0,
                    |a, _, cx| a.preview(Action::Release, cx),
                ));
        }
        d = d.child(r);
        if self.advanced {
            let mut reasons = row().flex_wrap();
            for (r, name) in [
                (3, self.t("Fotos", "Photos")),
                (4, self.t("Manuell", "Manual")),
                (5, self.t("Duplikate", "Duplicates")),
            ] {
                if self.s.marked.values().any(|(_, v)| *v == r) {
                    reasons =
                        reasons.child(self.btn(cx, format!("× {name}"), 0, move |a, _, _| {
                            a.s.marked.retain(|_, (_, v)| *v != r);
                            a.refresh()
                        }))
                }
            }
            d = d.child(reasons).child(
                row()
                    .flex_wrap()
                    .child(self.pick_btn(
                        cx,
                        self.t("Nach Endung", "By extension"),
                        Pick::ByExtension,
                    ))
                    .child(self.pick_btn(cx, self.t("Nach Typ", "By category"), Pick::ByKind))
                    .child(self.pick_btn(cx, self.t("Jahr / Monat", "Year / month"), Pick::ByDate))
                    .child(self.field(cx, Edit::Rename, self.t("Name", "Name"), &self.rename))
                    .child(
                        self.btn(cx, self.t("Nummerieren", "Number"), 0, |a, _, cx| {
                            a.preview(Action::Rename(a.rename.clone()), cx)
                        }),
                    )
                    .child(self.btn(
                        cx,
                        self.t("Datum als Name", "Date as name"),
                        0,
                        |a, _, cx| a.preview(Action::DateName, cx),
                    ))
                    .child(
                        self.btn(cx, self.t(" (1) entfernen", "Trim (1)"), 0, |a, _, cx| {
                            a.preview(Action::Trim, cx)
                        }),
                    ),
            )
        }
        d
    }
    pub fn skip_text(&self, reason: Skip) -> &'static str {
        match reason {
            Skip::AllSelected => self.t(
                "Alle Kopien ausgewählt. Eine Kopie muss bleiben.",
                "Every copy is selected. Keep one copy first.",
            ),
            Skip::MissingCopy => self.t(
                "Keine sichere zweite Kopie gefunden. Bitte erneut suchen.",
                "Could not verify another copy. Rescan the folders.",
            ),
            Skip::Protected => self.t(
                "Geschützt. Die Datei bleibt erhalten.",
                "Protected. This file will be kept.",
            ),
            Skip::Folder => self.t(
                "Nur Dateien können bearbeitet werden.",
                "Only files are supported.",
            ),
            Skip::HardLink => self.t(
                "Mehrere Verweise auf dieselbe Datei.",
                "Multiple links point to this file.",
            ),
            Skip::ReadOnly => self.t("Schreibgeschützte Datei.", "Read-only file."),
            Skip::Online => self.t(
                "Nur online. Zuerst offline verfügbar machen.",
                "Online only. Make available offline first.",
            ),
            Skip::Sync => self.t(
                "Cloud-Status prüfen und erneut versuchen.",
                "Check cloud sync and try again.",
            ),
            Skip::Conflict => self.t(
                "Ziel ist belegt oder ungültig.",
                "Destination already exists or is invalid.",
            ),
            Skip::Access => self.t(
                "Datei schließen und Zugriffsrechte prüfen.",
                "Close the file and check permissions.",
            ),
            Skip::Changed => self.t(
                "Datei fehlt oder wurde geändert. Erneut suchen und auswählen.",
                "Missing or changed. Rescan and reselect the file.",
            ),
        }
    }
    pub fn confirm(&self, cx: &Cx) -> Div {
        let label = match &self.action {
            Action::Recycle => self.t("In den Papierkorb verschieben", "Move to Recycle Bin"),
            Action::Pin => self.t(
                "Herunterladen und offline behalten",
                "Download and always keep offline",
            ),
            Action::Release => self.t(
                "Lokale Daten freigeben, Cloud-Kopie behalten",
                "Free local space, keep the cloud copy",
            ),
            Action::Copy(_) => self.t("Kopieren", "Copy"),
            _ => self.t("Verschieben / umbenennen", "Move / rename"),
        };
        let deleting = self.action == Action::Recycle;
        let count = self.jobs.iter().filter(|j| j.blocked.is_none()).count();
        let needs_keeper = deleting
            && self
                .jobs
                .iter()
                .any(|j| j.blocked == Some(Skip::AllSelected));
        let mut d = col()
            .flex_1()
            .min_h_0()
            .child(title(if deleting {
                self.t("Löschen prüfen", "Review deletion")
            } else {
                self.t(
                    "Testlauf · Noch nichts geändert",
                    "Dry run · Nothing changed yet",
                )
            }))
            .child(format!("{label}   ·   {count} / {}", self.jobs.len()));
        if deleting {
            d=d.child(self.t("Noch nichts gelöscht. Nur mit ✓ markierte Dateien werden in den Papierkorb verschoben.",
            "Nothing deleted yet. Only files marked ✓ will move to the Recycle Bin."));
        }
        if needs_keeper {
            d=d.child(self.t("Alle Kopien einer Gruppe sind ausgewählt. Sie können pro Gruppe eine Kopie nach Ihrer Regel behalten oder selbst eine Datei abwählen.",
            "All copies in a group are selected. Keep one per group using your keep rule, or go back and deselect a copy yourself."))
                .child(row().child(self.btn(cx,self.t("Eine Kopie pro Gruppe behalten und erneut prüfen","Keep one per group and recheck"),ACCENT,|a,_,cx|{
                    operations::keep_one_per_group(&mut a.s,&a.items,&a.groups,&a.jobs);
                    a.jobs.clear();
                    a.nav(Page::Review);
                    a.preview(Action::Recycle,cx);
                })));
        }
        if self.jobs.is_empty() {
            d = d.child(self.t(
                "Keine der ausgewählten Dateien gefunden. Bitte Ordner erneut einlesen.",
                "No selected files found. Rescan the folders.",
            ));
        }
        if self.jobs.iter().any(|j| j.item.cloud) {
            d=d.child(self.t("OneDrive synchronisiert Änderungen und Löschungen auch für andere Geräte und Personen.","OneDrive may sync changes and deletions to other devices and people."))
        }
        d.child(
            uniform_list(
                "preview",
                self.jobs.len(),
                cx.processor(|a, range: std::ops::Range<usize>, _, _| {
                    range
                        .map(|i| {
                            let j = &a.jobs[i];
                            col()
                                .h(px(76.))
                                .child(format!(
                                    "{}   {}",
                                    if j.blocked.is_some() { "×" } else { "✓" },
                                    j.item.path.display()
                                ))
                                .child(div().text_color(a.muted()).child(
                                    if let Some(reason) = j.blocked {
                                        a.skip_text(reason).to_string()
                                    } else if let Some(p) = &j.dest {
                                        format!("→ {}", p.display())
                                    } else if let Some(w) = &j.witness {
                                        format!(
                                            "{} {}",
                                            a.t("Bleibt:", "Keeping:"),
                                            w.path.display()
                                        )
                                    } else {
                                        bytes(j.item.stamp.size)
                                    },
                                ))
                        })
                        .collect()
                }),
            )
            .flex_1(),
        )
        .child(
            row()
                .child(self.btn(cx, self.t("Abbrechen", "Cancel"), 0, |a, _, _| {
                    a.jobs.clear();
                    a.nav(Page::Review)
                }))
                .when(count > 0, |r| {
                    r.child(self.btn(
                        cx,
                        format!("{label} ({count})"),
                        if self.action == Action::Recycle {
                            DANGER
                        } else {
                            ACCENT
                        },
                        |a, _, cx| a.commit(cx),
                    ))
                }),
        )
    }
}
