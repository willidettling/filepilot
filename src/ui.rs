use crate::{app::*, model::*, operations::Action};
use gpui::{prelude::*, *};
use std::sync::atomic::Ordering;

pub fn row() -> Div {
    div().flex().items_center().gap_2()
}
pub fn col() -> Div {
    div().flex().flex_col().gap_2()
}
pub fn title(t: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(26.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(t.into())
}
pub const ACCENT: u32 = 0x3159cc;
pub const DANGER: u32 = 0xb43042;
pub const KEEP: u32 = 0x127253;
impl Pilot {
    pub fn color(&self, light: u32, dark: u32) -> Rgba {
        rgb(if self.s.dark { dark } else { light })
    }
    pub fn paper(&self) -> Rgba {
        self.color(0xffffff, 0x202632)
    }
    pub fn pale(&self) -> Rgba {
        self.color(0xf1f4f9, 0x171c26)
    }
    pub fn muted(&self) -> Rgba {
        self.color(0x53647c, 0xbac8dc)
    }
    pub fn active(&self) -> Rgba {
        self.color(0xdfe9ff, 0x354976)
    }
    pub fn btn(
        &self,
        cx: &Cx,
        label: impl Into<String>,
        color: u32,
        run: impl Fn(&mut Pilot, &mut Window, &mut Cx) + 'static,
    ) -> Stateful<Div> {
        let id = self.ids.get();
        self.ids.set(id + 1);
        let label = label.into();
        let hover = self.color(0xdbe5f6, 0x394860);
        div()
            .id(("b", id))
            .role(Role::Button)
            .aria_label(label.clone())
            .tab_stop(true)
            .cursor_pointer()
            .flex_none()
            .px_3()
            .py_2()
            .rounded_lg()
            .border_1()
            .border_color(transparent_black())
            .bg(self.pale())
            .hover(move |d| d.bg(hover))
            .focus_visible(|d| d.border_color(rgb(0x769bff)))
            .when(color != 0, |d| {
                d.bg(rgb(color))
                    .text_color(rgb(0xffffff))
                    .hover(|d| d.bg(rgb(color).opacity(0.84)))
            })
            .on_click(cx.listener(move |a: &mut Pilot, _, w, cx| {
                a.edit = None;
                run(a, w, cx);
                a.save();
                cx.notify()
            }))
            .child(label)
    }
    pub fn pick_btn(&self, cx: &Cx, label: &str, pick: Pick) -> Stateful<Div> {
        self.btn(cx, label, 0, move |a, _, cx| a.pick(pick, cx))
    }
    pub fn field(&self, cx: &Cx, e: Edit, label: &str, value: &str) -> Stateful<Div> {
        let active = self.edit == Some(e);
        self.btn(
            cx,
            format!("{label}  {}{}", value, if active { "│" } else { "" }),
            0,
            move |a, w, cx| {
                a.edit = Some(e);
                a.focus.focus(w, cx)
            },
        )
        .bg(self.paper())
        .border_color(if active { rgb(ACCENT) } else { self.active() })
        .max_w(px(330.))
        .truncate()
    }
    pub fn preset(&mut self, n: usize, cx: &mut Cx) {
        if matches!(n, 5..=7) && !self.s.roots.is_empty() && self.items.is_empty() && !self.busy {
            self.start(cx)
        }
        let mut f = Filter::default();
        match n {
            2 => {
                f.kinds.insert(0);
                self.grid = true;
            }
            3 => {
                f.duplicate = 1;
                self.sort = 3
            }
            4 => {
                f.min = "100".into();
                self.sort = 1
            }
            5 => {
                self.nav(Page::Types);
                return;
            }
            6 => {
                self.nav(Page::Review);
                return;
            }
            7 => {
                self.nav(Page::Storage);
                return;
            }
            0 => {
                self.nav(Page::Home);
                return;
            }
            _ => {
                self.grid = false;
            }
        }
        self.s.filter = f;
        self.nav(Page::Files);
        if self.s.roots.is_empty() {
            self.pick(Pick::Add, cx)
        } else if self.items.is_empty() && !self.busy {
            self.start(cx)
        }
    }
    fn sidebar(&self, cx: &Cx) -> Div {
        let mut d = col()
            .flex_none()
            .bg(self.pale())
            .w(px(if self.collapsed {
                68.
            } else if self.s.large {
                260.
            } else {
                222.
            }))
            .p_3();
        d = d.child(
            self.btn(
                cx,
                if self.collapsed {
                    "☰"
                } else {
                    "☰    FilePilot"
                },
                0,
                |a, _, _| a.collapsed = !a.collapsed,
            )
            .text_size(px(21.))
            .font_weight(FontWeight::BOLD),
        );
        if self.collapsed {
            return d;
        }
        let mut nav = col().gap_1();
        for (n, label) in [
            self.t("⌂   Start", "⌂   Home"),
            self.t("▤   Alle Dateien", "▤   All files"),
            self.t("▧   Fotos", "▧   Photos"),
            self.t("◫   Duplikate", "◫   Duplicates"),
            self.t("◱   Große Dateien", "◱   Large files"),
            self.t("≡   Dateitypen", "≡   File types"),
            self.t("✓   Auswahl", "✓   Review"),
            self.t("◴   Speicher", "◴   Storage"),
        ]
        .iter()
        .enumerate()
        {
            let on = match self.page {
                Page::Home => n == 0,
                Page::Review => n == 6,
                Page::Storage => n == 7,
                Page::Types => n == 5,
                Page::Files => {
                    n == if self.s.filter.duplicate == 1 {
                        3
                    } else if self.s.filter.kinds.contains(&0) {
                        2
                    } else if self.s.filter.min == "100" {
                        4
                    } else {
                        1
                    }
                }
                _ => false,
            };
            nav = nav.child(
                self.btn(cx, *label, 0, move |a, _, cx| a.preset(n, cx))
                    .when(on, |d| {
                        d.bg(self.active()).font_weight(FontWeight::SEMIBOLD)
                    }),
            );
        }
        nav = nav
            .child(self.pick_btn(cx, self.t("＋ Ordner", "＋ Folder"), Pick::Add))
            .child(self.pick_btn(cx, self.t("☆ Favorit", "☆ Favorite"), Pick::Favorite));
        for (icon, roots) in [
            ("●", self.s.roots.clone()),
            ("★", self.s.favorites.iter().cloned().collect()),
            ("☁", self.accounts.clone()),
            ("▱", self.drives.clone()),
        ] {
            for p in roots {
                let text = format!("{} {}", icon, p.display());
                nav = nav.child(
                    self.btn(cx, text, 0, move |a, _, cx| a.add(vec![p.clone()], cx))
                        .truncate(),
                );
            }
        }
        d.child(nav.id("navigation").overflow_y_scroll().flex_1())
            .child(self.btn(
                cx,
                self.t("⚙   Einstellungen", "⚙   Settings"),
                0,
                |a, _, _| a.nav(Page::Settings),
            ))
    }
    fn home(&self, cx: &Cx) -> Div {
        let mut d = col()
            .max_w(px(770.))
            .w_full()
            .gap_5()
            .px_6()
            .py_8()
            .child(
                div()
                    .text_color(self.muted())
                    .child(self.t("WILLKOMMEN BEI FILEPILOT", "WELCOME TO FILEPILOT")),
            )
            .child(
                title(self.t(
                    "Womit möchten Sie beginnen?",
                    "Where would you like to start?",
                ))
                .text_size(px(32.)),
            )
            .child(
                col()
                    .rounded_xl()
                    .bg(self.active())
                    .p_6()
                    .gap_4()
                    .child(self.t(
                        "Wählen Sie einen Ordner aus oder ziehen Sie ihn hierher.",
                        "Choose a folder to get started or drop it here.",
                    ))
                    .child(
                        row()
                            .flex_wrap()
                            .child(self.btn(
                                cx,
                                self.t("Ordner auswählen", "Choose a folder"),
                                ACCENT,
                                |a, _, cx| {
                                    a.s.filter = Filter::default();
                                    a.pick(Pick::Add, cx)
                                },
                            ))
                            .child(self.btn(
                                cx,
                                self.t("Meine Dateien ansehen", "Browse my files"),
                                0,
                                |a, _, cx| a.preset(1, cx),
                            )),
                    ),
            );
        for (n, label, hint) in [
            (
                3,
                self.t("◫   Duplikate finden", "◫   Find duplicates"),
                self.t("Identische Dateien vergleichen", "Compare identical files"),
            ),
            (
                2,
                self.t("▧   Fotos prüfen", "▧   Review photos"),
                self.t("Behalten oder vormerken", "Keep or mark for later"),
            ),
            (
                7,
                self.t("◴   Speicher freigeben", "◴   Free up storage"),
                self.t("Ordner aufräumen", "Clean up a folder"),
            ),
        ] {
            d = d.child(
                row()
                    .child(
                        self.btn(cx, label, 0, move |a, _, cx| {
                            a.preset(n, cx);
                            if n == 7 && a.s.roots.is_empty() {
                                a.pick(Pick::Add, cx)
                            }
                        })
                        .w(px(255.)),
                    )
                    .child(div().text_color(self.muted()).child(hint)),
            );
        }
        if !self.s.roots.is_empty() {
            d = d.child(
                row()
                    .flex_wrap()
                    .child(self.btn(
                        cx,
                        self.t("Sammlung fortsetzen", "Resume collection"),
                        ACCENT,
                        |a, _, cx| {
                            a.nav(Page::Files);
                            if a.items.is_empty() {
                                a.start(cx)
                            }
                        },
                    ))
                    .when(self.s.cursor < self.s.photos.len(), |d| {
                        d.child(self.btn(
                            cx,
                            format!(
                                "{}  {}/{}",
                                self.t("Fotos fortsetzen", "Resume photos"),
                                self.s.cursor,
                                self.s.photos.len()
                            ),
                            KEEP,
                            |a, _, cx| {
                                a.nav(Page::Viewer);
                                if a.items.is_empty() {
                                    a.start(cx)
                                }
                            },
                        ))
                    }),
            );
        }
        for p in &self.s.recent {
            let p = p.clone();
            d = d.child(
                self.btn(cx, format!("↗  {}", p.display()), 0, move |a, _, cx| {
                    a.add(vec![p.clone()], cx)
                })
                .truncate(),
            )
        }
        col().items_center().child(d)
    }
    fn toolbar(&self, cx: &Cx) -> Div {
        let path = self
            .s
            .roots
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join("  ·  ");
        row()
            .child(self.btn(cx, "←", 0, |a, _, _| {
                if let Some(p) = a.back.pop() {
                    a.forward.push(a.page);
                    a.page = p;
                    a.refresh()
                }
            }))
            .child(self.btn(cx, "→", 0, |a, _, _| {
                if let Some(p) = a.forward.pop() {
                    a.back.push(a.page);
                    a.page = p;
                    a.refresh()
                }
            }))
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .text_color(self.muted())
                    .child(path),
            )
            .when(self.page == Page::Files, |r| {
                r.child(self.field(
                    cx,
                    Edit::Query,
                    self.t("⌕  Suche", "⌕  Search"),
                    &self.s.filter.query,
                ))
                .child(self.btn(
                    cx,
                    "Filter",
                    if self.filters { ACCENT } else { 0 },
                    |a, _, _| a.filters = !a.filters,
                ))
            })
            .when(!self.s.roots.is_empty(), |r| {
                r.child(self.btn(
                    cx,
                    if self.busy {
                        self.t("Stopp", "Stop")
                    } else {
                        self.t("↻ Aktualisieren", "↻ Refresh")
                    },
                    0,
                    |a, _, cx| {
                        if a.busy {
                            a.cancel.store(true, Ordering::Relaxed);
                            a.generation += 1;
                            a.busy = false;
                            a.status = a
                                .t("Unvollständig · Erneut suchen", "Incomplete · Scan again")
                                .into();
                            a.items.clear();
                            a.lookup.clear();
                            a.refresh()
                        } else {
                            a.start(cx)
                        }
                    },
                ))
            })
    }
    fn settings(&self, cx: &Cx) -> Div {
        let mut d = col()
            .gap_4()
            .child(title(self.t("Einstellungen", "Settings")))
            .child(
                row()
                    .flex_wrap()
                    .child(
                        self.btn(cx, self.t("English", "Deutsch"), ACCENT, |a, _, _| {
                            a.s.en = !a.s.en
                        }),
                    )
                    .child(
                        self.btn(cx, self.t("Hell / Dunkel", "Light / dark"), 0, |a, _, _| {
                            a.s.dark = !a.s.dark
                        }),
                    )
                    .child(
                        self.btn(cx, self.t("Schrift A / A+", "Font A / A+"), 0, |a, _, _| {
                            a.s.large = !a.s.large
                        }),
                    )
                    .child(
                        self.btn(cx, self.t("Bildgröße", "Thumbnail size"), 0, |a, _, _| {
                            a.s.big_tiles = !a.s.big_tiles
                        }),
                    ),
            )
            .child(self.t("Spalten", "Columns"));
        let mut r = row().flex_wrap();
        for (i, l) in [
            self.t("Typ", "Type"),
            self.t("Größe", "Size"),
            self.t("Erstellt", "Created"),
            self.t("Geändert", "Modified"),
            "Cloud",
        ]
        .into_iter()
        .enumerate()
        {
            r = r.child(self.btn(
                cx,
                l,
                if self.columns[i] { ACCENT } else { 0 },
                move |a, _, _| a.columns[i] = !a.columns[i],
            ))
        }
        d = d
            .child(r)
            .child(self.pick_btn(
                cx,
                self.t("Ordner schützen", "Protect folder"),
                Pick::Protect,
            ))
            .child(self.pick_btn(
                cx,
                self.t("Kopien hier bevorzugen", "Prefer copies here"),
                Pick::Prefer,
            ));
        for (n, set) in [
            self.s.roots.clone(),
            self.s.protected.iter().cloned().collect(),
            self.s.favorites.iter().cloned().collect(),
            self.s.preferred.iter().cloned().collect(),
        ]
        .into_iter()
        .enumerate()
        {
            for p in set {
                d = d.child(self.btn(
                    cx,
                    format!("×  {}  {}", ["●", "✓", "★", "☆"][n], p.display()),
                    0,
                    move |a, _, cx| match n {
                        0 => {
                            a.s.roots.retain(|x| *x != p);
                            a.start(cx)
                        }
                        1 => {
                            a.s.protected.remove(&p);
                        }
                        2 => {
                            a.s.favorites.remove(&p);
                        }
                        _ => a.s.preferred = None,
                    },
                ))
            }
        }
        d.child(self.btn(cx, self.t("Verlauf", "History"), 0, |a, _, _| {
            a.nav(Page::History)
        }))
    }
    fn history_view(&self, cx: &Cx) -> Div {
        let mut d = col().child(title(self.t("Verlauf", "History")));
        if let Some((p, dest, _)) = self.s.moves.last() {
            let dest = dest.clone();
            let p = p.clone();
            d = d.child(self.btn(
                cx,
                format!("↶  {} → {}", p.display(), dest.display()),
                0,
                move |a, _, cx| {
                    if !a.lookup.contains_key(&p) {
                        if let Some(parent) = p.parent() {
                            a.add(vec![parent.to_owned()], cx)
                        }
                    } else {
                        a.preview(Action::Undo(dest.clone()), cx)
                    }
                },
            ))
        }
        d.children(self.s.history.iter().rev().take(500).cloned())
    }
    pub fn availability(&self, f: &Item) -> &'static str {
        if f.stamp.remote() {
            self.t("☁ Online", "☁ Online only")
        } else if f.stamp.attrs & 0x80000 != 0 {
            self.t("✓ Offline", "✓ Pinned")
        } else if f.cloud {
            self.t("☁ Lokal", "☁ Local")
        } else {
            self.t("Lokal", "Local")
        }
    }
    fn entry(&mut self, n: usize, cx: &mut Cx) -> Stateful<Div> {
        let i = self.visible[n];
        let grid = self.grid && self.page != Page::Review;
        let picture = if grid {
            Some(self.picture(i, false, cx))
        } else {
            None
        };
        let f = &self.items[i];
        let selected = self.s.marked.contains_key(&f.path);
        let safe = self.s.safe(&f.path);
        let group = f.hash.and_then(|h| self.groups.get(&h));
        let mut info = row()
            .text_color(self.muted())
            .text_size(px(if self.s.large { 16. } else { 14. }));
        let mut name = format!(
            "{}  {}",
            if safe {
                "♥"
            } else if selected {
                "☑"
            } else {
                "☐"
            },
            f.name()
        );
        if let Some(v) = group {
            name.push_str(&format!("  ·  ×{}", v.len()))
        }
        if self.page == Page::Review {
            let r = self.s.marked[&f.path].1;
            info = info.child(match r {
                3 => self.t("Foto", "Photo"),
                5 => self.t("Duplikat", "Duplicate"),
                _ => self.t("Auswahl", "Selection"),
            });
        }
        for (j, v) in [
            f.ext.clone(),
            bytes(f.stamp.size),
            f.date(1),
            f.date(0),
            self.availability(f).into(),
        ]
        .into_iter()
        .enumerate()
        {
            if self.columns[j] && (!grid || j == 1) {
                info = info.child(v)
            }
        }
        let h = if grid {
            if self.s.big_tiles { 265. } else { 196. }
        } else if self.s.large {
            84.
        } else {
            70.
        };
        let hover = self.pale();
        let mut d = col()
            .id(("file", i))
            .gap_1()
            .p_2()
            .rounded_lg()
            .border_1()
            .border_color(if self.current == Some(i) {
                rgb(ACCENT)
            } else {
                rgba(0)
            })
            .flex_1()
            .min_w_0()
            .h(px(h))
            .cursor_pointer()
            .hover(move |d| d.bg(hover))
            .when(selected, |d| d.bg(self.active()))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |a, _, _, cx| {
                    a.current = Some(i);
                    a.details = true;
                    cx.notify()
                }),
            )
            .on_click(cx.listener(move |a, e: &ClickEvent, _, cx| {
                if e.click_count() == 2 {
                    a.current = Some(i);
                    a.details = true
                } else {
                    a.select(
                        n,
                        e.modifiers().control || a.page == Page::Review,
                        e.modifiers().shift,
                    )
                }
                a.save();
                cx.notify()
            }));
        if let Some(p) = picture {
            d = d.child(p)
        }
        d.child(
            row()
                .child(div().flex_1().truncate().child(name))
                .child(info),
        )
        .when(!grid, |d| {
            d.child(
                div()
                    .truncate()
                    .text_size(px(if self.s.large { 16. } else { 14. }))
                    .text_color(self.muted())
                    .child(f.path.parent().unwrap_or(&f.path).display().to_string()),
            )
        })
    }
    fn panel(&mut self, i: usize, cx: &mut Cx) -> Div {
        let thumb = if self.items[i].kind == 0 {
            Some(self.picture(i, false, cx))
        } else {
            None
        };
        let f = &self.items[i];
        let mut d = col()
            .w(px(270.))
            .p_3()
            .rounded_lg()
            .bg(self.pale())
            .when_some(thumb, |d, img| {
                d.child(col().h(px(136.)).flex_none().child(img))
            })
            .child(f.name())
            .child(f.path.display().to_string())
            .child(format!(
                "{}  ·  {}",
                bytes(f.stamp.size),
                self.availability(f)
            ))
            .child(format!(
                "{} × {}   {}",
                f.resolution.0, f.resolution.1, f.taken
            ))
            .when(f.cloud, |d| {
                d.child(match crate::platform::sync_status(&f.stamp) {
                    Some(true) => self.t("Synchronisiert", "In sync"),
                    Some(false) => self.t(
                        "Synchronisierung ausstehend oder gestört",
                        "Sync pending or interrupted",
                    ),
                    None => self.t("Synchronisierung unbekannt", "Sync unknown"),
                })
            })
            .child(self.btn(
                cx,
                self.t("Im Explorer zeigen", "Show in Explorer"),
                0,
                move |a, _, cx| cx.reveal_path(&a.items[i].path),
            ))
            .child(self.btn(
                cx,
                if self.s.keep.contains(&f.path) {
                    self.t("Schutz aufheben", "Unprotect")
                } else {
                    self.t("♥ Behalten", "♥ Keep")
                },
                KEEP,
                move |a, _, _| {
                    a.vote(
                        i,
                        if a.s.keep.contains(&a.items[i].path) {
                            0
                        } else {
                            1
                        },
                    );
                    a.refresh()
                },
            ));
        if !f.stamp.remote() {
            d = d.child(self.btn(cx, self.t("Öffnen", "Open"), 0, move |a, _, cx| {
                cx.open_with_system(&a.items[i].path)
            }))
        }
        if let Some(g) = f.hash.and_then(|h| self.groups.get(&h))
            && let Some(win) = self.s.winner(&self.items, g)
        {
            let keep = &self.items[win];
            let free: u64 = g
                .iter()
                .filter(|&&j| {
                    j != win && !self.s.safe(&self.items[j].path) && self.items[j].stamp.links == 1
                })
                .map(|&j| self.items[j].allocated)
                .sum();
            d = d
                .child(format!(
                    "{} / {} {}  ·  ≈ {}",
                    if self.is_grouped() {
                        let hash = f.hash;
                        self.visible
                            .iter()
                            .filter(|&&j| self.items[j].hash == hash)
                            .count()
                    } else {
                        g.iter()
                            .filter(|&&j| {
                                if self.page == Page::Review {
                                    self.s.marked.contains_key(&self.items[j].path)
                                } else {
                                    self.s.filter.matches(&self.items[j], &self.groups, &self.s)
                                }
                            })
                            .count()
                    },
                    g.len(),
                    self.t("Treffer", "matches"),
                    bytes(free)
                ))
                .child(self.t(
                    "Empfehlung nach Schutz, Ordner und Sortierregel",
                    "Suggested by protection, folder and keep rule",
                ))
                .child(keep.path.display().to_string())
                .child(if self.s.safe(&keep.path) {
                    self.t("Geschützt", "Protected")
                } else if self
                    .s
                    .preferred
                    .as_ref()
                    .is_some_and(|p| within(&keep.path, p))
                {
                    self.t("Im bevorzugten Ordner", "In your preferred folder")
                } else {
                    [
                        self.t("Älteste Datei", "Oldest file"),
                        self.t("Neueste Datei", "Newest file"),
                        self.t("Kürzester Name", "Shortest name"),
                    ][self.s.rule]
                });
            for &j in g
                .iter()
                .take(if self.is_grouped() && !self.s.filter.scope.hide_context {
                    0
                } else {
                    g.len()
                })
            {
                d = d.child(self.btn(
                    cx,
                    self.items[j].path.display().to_string(),
                    0,
                    move |a, _, _| a.current = Some(j),
                ))
            }
        }
        if let Some((j, diff)) = f.similar {
            d = d.child(self.btn(
                cx,
                format!(
                    "{} {}%",
                    self.t("Ähnlich", "Similar"),
                    100 - diff * 100 / 64
                ),
                0,
                move |a, _, _| {
                    a.begin(vec![i]);
                    a.compare = Some(j)
                },
            ))
        }
        d
    }
    fn explorer(&mut self, window: &Window, cx: &mut Cx) -> Div {
        let review = self.page == Page::Review;
        let mut d = col().flex_1().min_h_0();
        if review {
            d = d.child(self.actions(cx))
        } else {
            d = d.child(self.chips(cx))
        }
        let grouped = self.is_grouped();
        let mut count = format!("{}  ·  {}", self.visible.len(), bytes(self.total));
        if grouped {
            count = format!(
                "{} {}   ·   {} {}   ·   {}",
                self.grouped.count,
                self.t("Gruppen", "groups"),
                self.visible.len(),
                self.t("Treffer", "matches"),
                bytes(self.total)
            );
        }
        let mut r = row()
            .flex_wrap()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(count))
            .child(self.btn(
                cx,
                [
                    self.t("Name", "Name"),
                    self.t("Größe", "Size"),
                    self.t("Datum", "Date"),
                    if grouped {
                        self.t("Kopien", "Copies")
                    } else {
                        self.t("Gruppen", "Groups")
                    },
                    self.t("Ordner", "Folder"),
                ][self.sort],
                0,
                |a, _, _| {
                    a.sort = (a.sort + 1) % 5;
                    a.refresh()
                },
            ))
            .child(self.btn(
                cx,
                if self.reverse { "↑" } else { "↓" },
                0,
                |a, _, _| {
                    a.reverse = !a.reverse;
                    a.refresh()
                },
            ))
            .child(self.btn(cx, "Details", 0, |a, _, _| {
                a.details = !a.details;
                if a.current.is_none() {
                    a.current = a.visible.first().copied()
                }
            }));
        if !review {
            r = r
                .child(self.btn(
                    cx,
                    if grouped {
                        self.t("Vorschau", "Previews")
                    } else if self.grid {
                        self.t("Liste", "List")
                    } else {
                        self.t("Raster", "Grid")
                    },
                    if grouped && self.grid { ACCENT } else { 0 },
                    |a, _, _| a.grid = !a.grid,
                ))
                .child(self.btn(cx, self.t("Alle", "All"), 0, |a, _, _| a.bulk(false)))
                .child(self.btn(cx, self.t("Umkehren", "Invert"), 0, |a, _, _| a.bulk(true)))
                .when(
                    !self.busy && self.visible.iter().any(|&i| self.items[i].kind == 0),
                    |r| {
                        r.child(self.btn(
                            cx,
                            self.t("▷ Fotos prüfen", "▷ Review photos"),
                            ACCENT,
                            |a, _, _| a.begin(a.visible.clone()),
                        ))
                    },
                );
        }
        d = d.child(r);
        let width = f32::from(window.viewport_size().width)
            - if self.collapsed {
                120.
            } else if self.s.large {
                325.
            } else {
                290.
            }
            - if self.details { 270. } else { 0. };
        let cols = if self.grid && !review {
            ((width / if self.s.big_tiles { 300. } else { 215. }) as usize).max(1)
        } else {
            1
        };
        let list = uniform_list(
            if grouped { "duplicate-groups" } else { "files" },
            if grouped {
                self.grouped.lines.len()
            } else {
                self.visible.len().div_ceil(cols)
            },
            cx.processor(move |a, range: std::ops::Range<usize>, _, cx| {
                range
                    .map(|k| {
                        if grouped {
                            return a.duplicate_line(k, width, cx);
                        }
                        let mut r = row().w_full().items_start();
                        for n in k * cols..((k + 1) * cols).min(a.visible.len()) {
                            r = r.child(
                                a.entry(n, cx)
                                    .w(px((width / cols as f32 - 9.).max(80.)))
                                    .flex_none()
                                    .overflow_hidden(),
                            )
                        }
                        r
                    })
                    .collect()
            }),
        )
        .track_scroll(&self.scroll)
        .size_full();
        let mut body = row()
            .items_start()
            .min_h_0()
            .flex_1()
            .child(col().flex_1().min_w_0().h_full().child(list));
        if self.details
            && let Some(i) = self.current.filter(|&i| i < self.items.len())
        {
            body = body.child(self.panel(i, cx).id("detail").h_full().overflow_y_scroll())
        }
        if self.visible.is_empty() && !self.busy && self.visual_task.is_none() {
            d = d.child(if self.s.roots.is_empty() {
                self.t(
                    "Wählen Sie zuerst einen Ordner.",
                    "Choose a folder to get started.",
                )
            } else if !review && self.s.filter.duplicate == 1 {
                self.t("Keine Duplikate gefunden.", "No duplicate files found.")
            } else {
                self.t("Keine passenden Dateien.", "No matching files.")
            });
        }
        d.child(body)
    }
    pub fn bulk(&mut self, invert: bool) {
        for i in self.visible.clone() {
            let f = &self.items[i];
            if self.s.marked.contains_key(&f.path) {
                if invert {
                    self.vote(i, 0)
                }
            } else {
                self.vote(i, 4)
            }
        }
        self.refresh()
    }
}
impl Render for Pilot {
    fn render(&mut self, w: &mut Window, cx: &mut Cx) -> impl IntoElement {
        self.ids.set(0);
        self.update_similarity(cx);
        let mut root = row()
            .gap_0()
            .size_full()
            .bg(self.paper())
            .text_color(self.color(0x182943, 0xf1f5ff))
            .font_family("Segoe UI")
            .text_size(px(if self.s.large { 19. } else { 16. }))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::keys))
            .on_drop(cx.listener(|a, paths: &ExternalPaths, _, cx| {
                if !a.processing && a.page != Page::Preview {
                    a.add(
                        paths
                            .paths()
                            .iter()
                            .filter(|p| p.is_dir())
                            .cloned()
                            .collect(),
                        cx,
                    );
                    a.save();
                    cx.notify()
                }
            }));
        if self.processing {
            return root.child(col().p_8().child(self.status.clone()).child(self.btn(
                cx,
                self.t("Stopp", "Stop"),
                0,
                |a, _, _| a.cancel.store(true, Ordering::Relaxed),
            )));
        }
        let mut d = col().p_5().gap_3().flex_1().min_w_0().h_full();
        if !matches!(self.page, Page::Viewer | Page::Preview) {
            root = root.child(self.sidebar(cx));
            if self.page != Page::Home {
                d = d.child(self.toolbar(cx))
            }
        }
        if !self.status.is_empty() {
            d = d.child(div().text_color(self.muted()).child(self.status.clone()))
        }
        if self.visual_task.is_some() {
            d = d.child(self.t("Vergleiche ähnliche Bilder …", "Comparing similar photos …"));
        }
        let body = match self.page {
            Page::Files | Page::Review => self.explorer(w, cx).into_any_element(),
            Page::Viewer => self.viewer(cx).into_any_element(),
            Page::Preview => self.confirm(cx).into_any_element(),
            p => match p {
                Page::Settings => self.settings(cx),
                Page::Types => self.types(cx),
                Page::Storage => self.storage(cx),
                Page::History => self.history_view(cx),
                _ => self.home(cx),
            }
            .id("page")
            .flex_1()
            .overflow_y_scroll()
            .into_any_element(),
        };
        d = d.child(body);
        if !self.s.marked.is_empty()
            && !matches!(self.page, Page::Review | Page::Preview | Page::Viewer)
        {
            d = d.child(
                row()
                    .rounded_lg()
                    .p_2()
                    .bg(self.active())
                    .child(format!(
                        "{} {}  ·  {}",
                        self.s.marked.len(),
                        self.t("ausgewählt", "selected"),
                        bytes(self.chosen)
                    ))
                    .child(div().flex_1())
                    .child(self.btn(cx, self.t("↶ Zurück", "↶ Undo"), 0, |a, _, _| {
                        a.s.undo();
                        a.refresh()
                    }))
                    .child(self.btn(
                        cx,
                        self.t("Auswahl prüfen", "Review selection"),
                        ACCENT,
                        |a, _, cx| {
                            a.nav(Page::Review);
                            if a.items.is_empty() && !a.busy {
                                a.start(cx)
                            }
                        },
                    )),
            )
        }
        root.child(d)
    }
}
