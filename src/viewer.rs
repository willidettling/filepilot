use crate::{
    app::*,
    model::*,
    operations::{self, Action},
    scan,
    ui::*,
};
use gpui::{prelude::*, *};
use std::{sync::Arc, sync::atomic::Ordering};

fn render_image(f: Item, big: bool) -> Option<Arc<RenderImage>> {
    let img = scan::decode(&f).ok()?;
    let limit = if big { 3200 } else { 360 };
    let mut pixels = if img.width().max(img.height()) > limit {
        img.thumbnail(limit, limit)
    } else {
        img
    }
    .into_rgba8();
    for p in pixels.pixels_mut() {
        p.0.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new([image::Frame::new(pixels)])))
}
impl Pilot {
    pub fn mark_exact(&mut self, cx: &mut Cx) {
        let indices = self.s.redundant(&self.items, &self.groups, &self.visible);
        let mut candidate = self.s.clone();
        for i in indices {
            candidate.vote(&self.items[i], 5)
        }
        let mut jobs = operations::plan(&candidate, &self.items, &self.groups, &Action::Recycle);
        jobs.retain(|j| !self.s.marked.contains_key(&j.item.path));
        self.processing = true;
        self.status = self.t("Vergleiche Kopien …", "Checking copies …").into();
        self.cancel = Arc::default();
        let cancel = self.cancel.clone();
        let task = cx.background_executor().spawn(async move {
            operations::validate(&mut jobs, &cancel);
            jobs
        });
        cx.spawn(async move |this, cx| {
            let jobs = task.await;
            let _ = this.update(cx, |a, cx| {
                a.processing = false;
                if !a.cancel.load(Ordering::Relaxed) {
                    for j in jobs {
                        if j.blocked.is_none() {
                            a.s.vote(&j.item, 5);
                        }
                    }
                }
                a.status.clear();
                a.refresh();
                a.save();
                cx.notify()
            });
        })
        .detach()
    }
    pub fn begin(&mut self, v: Vec<usize>) {
        self.s.photos = v
            .into_iter()
            .filter(|&i| self.items[i].kind == 0)
            .map(|i| self.items[i].path.clone())
            .collect();
        self.s.cursor = 0;
        self.s.undo.clear();
        self.zoom = 1.;
        self.original = false;
        self.pan = Point::default();
        self.nav(Page::Viewer);
    }
    fn load_image(&mut self, key: Picture, cx: &mut Cx) {
        if self.cache.contains_key(&key) || self.loading.contains(&key) || self.loading.len() >= 3 {
            return;
        }
        self.loading.insert(key);
        let generation = self.generation;
        let file = self.items[key.0].clone();
        let task = cx
            .background_executor()
            .spawn(async move { render_image(file, key.1) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |a, cx| {
                if generation != a.generation {
                    return;
                }
                a.loading.remove(&key);
                a.cache.insert(key, result);
                a.queue.push_back(key);
                if a.queue.iter().filter(|k| k.1 == key.1).count() > if key.1 { 4 } else { 96 }
                    && let Some(pos) = a.queue.iter().position(|k| k.1 == key.1)
                    && let Some(old) = a.queue.remove(pos)
                {
                    a.cache.remove(&old);
                }
                cx.notify()
            });
        })
        .detach()
    }
    pub fn picture(&mut self, i: usize, big: bool, cx: &mut Cx) -> Div {
        let key = (i, big);
        let mut d = div()
            .flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .size_full()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .rounded_lg()
            .bg(self.pale());
        if self.items[i].kind != 0 {
            return d.child(self.items[i].ext.to_uppercase());
        }
        if self.items[i].stamp.remote() {
            return d.child(self.t("☁ Erst herunterladen", "☁ Download to view"));
        }
        self.load_image(key, cx);
        if big {
            d = d
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|a, e: &MouseDownEvent, _, _| a.drag = Some(e.position)),
                )
                .on_mouse_move(cx.listener(|a, e: &MouseMoveEvent, _, cx| {
                    if e.pressed_button == Some(MouseButton::Left) {
                        if let Some(last) = a.drag.replace(e.position) {
                            a.pan += e.position - last;
                            cx.notify()
                        }
                    } else {
                        a.drag = None
                    }
                }))
                .on_scroll(cx.listener(|a, e: &ScrollEvent, _, cx| {
                    let amount = f32::from(e.delta.pixel_delta(px(20.)).y);
                    a.zoom = (a.zoom * (amount / 180.).exp()).clamp(0.25, 8.);
                    cx.notify()
                }))
        }
        match self.cache.get(&key) {
            Some(Some(img_data)) => {
                let scale = if big { self.zoom } else { 1. };
                let (w, h) = self.items[i].resolution;
                let photo = img(img_data.clone())
                    .object_fit(ObjectFit::Contain)
                    .w(relative(scale))
                    .h(relative(scale))
                    .flex_none()
                    .when(big, |img| {
                        img.relative()
                            .left(self.pan.x)
                            .top(self.pan.y)
                            .when(self.original, |img| {
                                img.w(px(w as f32 * scale)).h(px(h as f32 * scale))
                            })
                    });
                d.child(
                    div()
                        .id(("photo", i))
                        .flex()
                        .size_full()
                        .items_center()
                        .justify_center()
                        .child(photo)
                        .when(big, |d| {
                            d.on_click(cx.listener(|a, e: &ClickEvent, _, cx| {
                                if e.click_count() == 2 {
                                    a.original = !a.original;
                                    a.zoom = 1.;
                                    a.pan = Point::default();
                                    cx.notify()
                                }
                            }))
                        }),
                )
            }
            Some(None) => d.child(self.t("Keine Vorschau", "Preview unavailable")),
            None => d.child("…"),
        }
    }
    fn current_photo(&self) -> Option<usize> {
        self.s
            .photos
            .get(self.s.cursor)
            .and_then(|p| self.lookup.get(p))
            .copied()
    }
    fn decide(&mut self, n: usize) {
        if let Some(i) = self.current_photo() {
            if n == 3 && self.s.safe(&self.items[i].path) {
                self.status = self
                    .t(
                        "Geschützt · Schutz unter Details aufheben",
                        "Protected · Unprotect in Details",
                    )
                    .into();
                return;
            }
            self.vote(i, n);
        }
        self.s.cursor = (self.s.cursor + 1).min(self.s.photos.len());
        self.zoom = 1.;
        self.original = false;
        self.pan = Point::default();
        self.compare = None;
        self.totals();
    }
    pub fn viewer(&mut self, cx: &mut Cx) -> Div {
        let size = self.s.photos.len();
        let pos = self.s.cursor;
        let keep = self
            .s
            .photos
            .iter()
            .filter(|p| self.s.keep.contains(*p))
            .count();
        let marked = self
            .s
            .photos
            .iter()
            .filter(|p| self.s.marked.contains_key(*p))
            .count();
        let mut d = col().flex_1().min_h_0().child(
            row()
                .flex_wrap()
                .child(
                    self.btn(cx, self.t("← Schließen", "← Close"), 0, |a, w, _| {
                        if w.is_fullscreen() {
                            w.toggle_fullscreen()
                        }
                        a.nav(Page::Files)
                    }),
                )
                .child(format!(
                    "{pos} / {size}   ·   {} {}   ·   ♥ {keep}   × {marked}",
                    size.saturating_sub(pos),
                    self.t("übrig", "left")
                ))
                .child(
                    self.btn(cx, self.t("Filmstreifen", "Filmstrip"), 0, |a, _, _| {
                        a.strip = !a.strip
                    }),
                )
                .child(
                    self.btn(cx, self.t("Vollbild  F", "Full screen  F"), 0, |_, w, _| {
                        w.toggle_fullscreen()
                    }),
                ),
        );
        if pos >= size {
            return d
                .child(title(if self.s.en {
                    format!("You have reviewed all {size} photos.")
                } else {
                    format!("Sie haben alle {size} Fotos geprüft.")
                }))
                .child(self.btn(
                    cx,
                    self.t("Auswahl prüfen", "Review selection"),
                    ACCENT,
                    |a, _, _| a.nav(Page::Review),
                ))
                .child(self.btn(cx, self.t("↶ Zurück", "↶ Undo"), 0, |a, _, _| {
                    a.s.undo()
                }));
        }
        if let Some(i) = self.current_photo() {
            let mut body = row().flex_1().min_h_0();
            for j in [Some(i), self.compare].into_iter().flatten() {
                let picture = self.picture(j, true, cx);
                let f = &self.items[j];
                let info = format!(
                    "{}   ·   {} × {}   ·   {}   ·   {}",
                    f.name(),
                    f.resolution.0,
                    f.resolution.1,
                    bytes(f.stamp.size),
                    f.taken
                );
                body = body.child(
                    col()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .child(picture)
                        .child(div().truncate().child(info))
                        .when(self.compare.is_some(), |d| {
                            d.child(
                                row()
                                    .flex_wrap()
                                    .child(self.btn(
                                        cx,
                                        self.t("♥ Dieses behalten", "♥ Keep this one"),
                                        KEEP,
                                        move |a, _, _| {
                                            a.vote(j, 1);
                                            a.totals()
                                        },
                                    ))
                                    .child(self.btn(
                                        cx,
                                        self.t("Vormerken", "Mark for review"),
                                        DANGER,
                                        move |a, _, _| {
                                            a.vote(j, 3);
                                            a.totals()
                                        },
                                    )),
                            )
                        }),
                );
            }
            d = d.child(body);
            if let Some(&next) = self.s.photos.get(pos + 1).and_then(|p| self.lookup.get(p)) {
                self.load_image((next, true), cx)
            }
            if self.strip {
                let mut strip = row().h(px(72.));
                for n in pos.saturating_sub(3)..(pos + 5).min(size) {
                    if let Some(&j) = self.lookup.get(&self.s.photos[n]) {
                        strip = strip.child(
                            div()
                                .id(("strip", n))
                                .flex_1()
                                .h_full()
                                .child(self.picture(j, false, cx))
                                .on_click(cx.listener(move |a, _, _, cx| {
                                    a.s.cursor = n;
                                    a.compare = None;
                                    a.save();
                                    cx.notify()
                                })),
                        )
                    }
                }
                d = d.child(strip)
            }
        } else {
            d = d.child(self.t("Foto nicht verfügbar", "Photo unavailable"))
        }
        d.child(
            row()
                .justify_center()
                .flex_wrap()
                .child(self.btn(cx, "‹", 0, |a, _, _| {
                    a.s.cursor = a.s.cursor.saturating_sub(1);
                    a.compare = None
                }))
                .child(
                    self.btn(
                        cx,
                        self.t("♥  Behalten  J", "♥  Keep  J"),
                        KEEP,
                        |a, _, _| a.decide(1),
                    )
                    .py_3(),
                )
                .child(
                    self.btn(
                        cx,
                        self.t("×  Vormerken  N", "×  Remove  N"),
                        DANGER,
                        |a, _, _| a.decide(3),
                    )
                    .py_3(),
                )
                .child(self.btn(cx, self.t("Überspringen", "Skip"), 0, |a, _, _| {
                    a.decide(2)
                }))
                .child(self.btn(cx, self.t("↶ Zurück", "↶ Undo"), 0, |a, _, _| {
                    a.s.undo();
                    a.totals()
                }))
                .child(self.btn(cx, "›", 0, |a, _, _| {
                    a.s.cursor += 1;
                    a.compare = None
                })),
        )
    }
    pub fn keys(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Cx) {
        if self.processing {
            return;
        }
        let k = &e.keystroke;
        let key = k.key.as_str();
        let ctrl = k.modifiers.control;
        if let Some(edit) = self.edit {
            match key {
                "escape" | "enter" | "tab" => self.edit = None,
                "backspace" => {
                    self.edit_value(edit).pop();
                }
                "delete" => self.edit_value(edit).clear(),
                _ => {
                    if !ctrl && let Some(v) = &k.key_char {
                        self.edit_value(edit).push_str(v)
                    }
                }
            }
            if self.page == Page::Files {
                self.refresh()
            }
        } else if self.page == Page::Preview {
            if key == "escape" {
                self.jobs.clear();
                self.nav(Page::Review)
            }
        } else if ctrl && key == "z" {
            self.s.undo();
            self.refresh()
        } else if self.page == Page::Viewer {
            match key {
                "j" | "right" => self.decide(1),
                "n" | "left" => self.decide(3),
                "space" => self.decide(2),
                "f" => w.toggle_fullscreen(),
                "escape" => {
                    if w.is_fullscreen() {
                        w.toggle_fullscreen()
                    }
                    self.nav(Page::Files)
                }
                _ => return,
            }
        } else {
            match key {
                "o" if ctrl => self.pick(Pick::Add, cx),
                "f" if ctrl => {
                    self.nav(Page::Files);
                    self.edit = Some(Edit::Query)
                }
                "a" if ctrl && self.page == Page::Files => self.bulk(false),
                "delete"
                    if self.page == Page::Review && !self.s.marked.is_empty() && !e.is_held =>
                {
                    self.preview(Action::Recycle, cx)
                }
                "escape" => {
                    self.details = false;
                    self.filters = false
                }
                "up" | "down"
                    if !self.visible.is_empty()
                        && matches!(self.page, Page::Files | Page::Review) =>
                {
                    let pos = self.visible.iter().position(|&i| Some(i) == self.current);
                    let n = if key == "up" {
                        pos.unwrap_or(0).saturating_sub(1)
                    } else {
                        pos.map_or(0, |x| (x + 1).min(self.visible.len() - 1))
                    };
                    self.current = Some(self.visible[n]);
                    let line = self.grouped.positions.get(n).copied().unwrap_or(n);
                    self.scroll.scroll_to_item(line, ScrollStrategy::Nearest);
                }
                "space" if matches!(self.page, Page::Files | Page::Review) => {
                    if let Some(n) = self.visible.iter().position(|&i| Some(i) == self.current) {
                        self.select(n, true, k.modifiers.shift)
                    }
                }
                _ => return,
            }
        }
        self.save();
        cx.notify()
    }
}
