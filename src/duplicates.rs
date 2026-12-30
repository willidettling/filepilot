//! The list has two coordinate systems. Only matching files have selection
//! positions. Headings and out-of-filter copies are presentation rows only.
use crate::{
    app::{Cx, Pick, Pilot},
    model::{Groups, Item, bytes, within},
    ui::{ACCENT, col, row},
};
use gpui::{prelude::*, *};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Relation {
    #[default]
    All,
    Same,
    Across,
}

#[derive(Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Scope {
    pub relation: Relation,
    pub folder: Option<PathBuf>,
    pub outside: bool,
    pub direct: bool,
    pub pair: bool,
    pub hide_context: bool,
}
impl Scope {
    fn includes(&self, path: &Path) -> bool {
        let Some(folder) = &self.folder else {
            return true;
        };
        let inside = if self.direct {
            path.parent()
                .is_some_and(|p| within(p, folder) && within(folder, p))
        } else {
            within(path, folder)
        };
        inside != self.outside
    }
}
#[derive(Clone, Copy, Debug)]
pub enum Line {
    Heading {
        number: usize,
        matched: usize,
        copies: usize,
        size: u64,
    },
    File {
        index: usize,
        position: Option<usize>,
    },
}
#[derive(Default)]
pub struct Grouped {
    pub lines: Vec<Line>,
    pub positions: Vec<usize>,
    pub count: usize,
}
impl Grouped {
    /// Keep the order of the first matching member of each group and sort
    /// matches inside it by the same key. Never modify the scan's groups.
    pub fn build(items: &[Item], groups: &Groups, scope: &Scope, visible: &mut Vec<usize>) -> Self {
        let mut result = Self::default();
        let mut ranks = vec![usize::MAX; items.len()];
        for (rank, &i) in visible.iter().enumerate() {
            if scope.includes(&items[i].path) {
                ranks[i] = rank
            }
        }
        let mut output = Vec::with_capacity(visible.len());
        let mut ordered = Vec::new();
        let mut parents = HashMap::new();
        for &i in visible.iter() {
            if ranks[i] == usize::MAX {
                continue;
            }
            let Some(group) = items[i].hash.as_ref().and_then(|h| groups.get(h)) else {
                // A saved OR clause can also return non-duplicates.
                if scope.relation == Relation::All && !scope.pair {
                    result.push(i, true, &mut output);
                }
                continue;
            };
            if scope.relation != Relation::All {
                parents.clear();
                for &j in group {
                    *parents.entry(items[j].path.parent()).or_insert(0usize) += 1;
                }
                for &j in group {
                    let same = parents[&items[j].path.parent()];
                    if (scope.relation == Relation::Same && same < 2)
                        || (scope.relation == Relation::Across && parents.len() < 2)
                    {
                        ranks[j] = usize::MAX
                    }
                }
                if ranks[i] == usize::MAX {
                    continue;
                }
            }
            ordered.clear();
            ordered.extend_from_slice(group);
            ordered.sort_by_key(|&j| ranks[j]);
            let matched = ordered.partition_point(|&j| ranks[j] != usize::MAX);
            if scope.pair && matched < 2 {
                ranks[i] = usize::MAX;
                continue;
            }
            result.count += 1;
            result.lines.push(Line::Heading {
                number: result.count,
                matched,
                copies: group.len(),
                size: items[i].stamp.size,
            });
            for &j in &ordered {
                if !scope.hide_context || ranks[j] != usize::MAX {
                    result.push(j, ranks[j] != usize::MAX, &mut output);
                }
                ranks[j] = usize::MAX
            }
        }
        *visible = output;
        result
    }
    fn push(&mut self, index: usize, matched: bool, output: &mut Vec<usize>) {
        let position = matched.then(|| {
            self.positions.push(self.lines.len());
            output.push(index);
            output.len() - 1
        });
        self.lines.push(Line::File { index, position })
    }
}

impl Pilot {
    pub fn scope_controls(&self, cx: &Cx) -> Div {
        let scope = &self.s.filter.scope;
        let mut bar = row().flex_wrap();
        for (key, label) in [
            (Relation::All, self.t("Alle Gruppen", "All groups")),
            (Relation::Same, self.t("Im selben Ordner", "Same folder")),
            (
                Relation::Across,
                self.t("In verschiedenen Ordnern", "Across folders"),
            ),
        ] {
            bar = bar.child(self.btn(
                cx,
                label,
                if key == scope.relation { ACCENT } else { 0 },
                move |a, _, _| {
                    a.s.filter.scope.relation = key;
                    a.refresh()
                },
            ));
        }
        bar = bar.child(self.pick_btn(
            cx,
            self.t("Ordner filtern …", "Filter by folder …"),
            Pick::DuplicateFolder,
        ));
        bar = bar.child(self.btn(
            cx,
            self.t("Nur Treffer", "Matches only"),
            if scope.hide_context { ACCENT } else { 0 },
            |a, _, _| {
                a.s.filter.scope.hide_context = !a.s.filter.scope.hide_context;
                a.refresh()
            },
        ));
        let mut controls = col().child(bar);
        if let Some(folder) = scope.folder.as_ref() {
            let label = folder.to_string_lossy();
            let suffix = label
                .char_indices()
                .rev()
                .nth(29)
                .map(|(offset, _)| offset)
                .unwrap_or(0);
            let label = if suffix > 0 {
                format!("…{}", &label[suffix..])
            } else {
                label.into_owned()
            };
            controls = controls.child(
                row()
                    .flex_wrap()
                    .child(
                        self.btn(cx, format!("×  {label}"), 0, |a, _, _| {
                            let relation = a.s.filter.scope.relation;
                            a.s.filter.scope = Scope {
                                relation,
                                ..Default::default()
                            };
                            a.refresh()
                        })
                        .bg(self.active())
                        .max_w(px(370.))
                        .truncate(),
                    )
                    .child(self.btn(
                        cx,
                        self.t("Innerhalb", "Inside"),
                        if scope.outside { 0 } else { ACCENT },
                        |a, _, _| {
                            a.s.filter.scope.outside = false;
                            a.refresh()
                        },
                    ))
                    .child(self.btn(
                        cx,
                        self.t("Außerhalb", "Outside"),
                        if scope.outside { ACCENT } else { 0 },
                        |a, _, _| {
                            a.s.filter.scope.outside = true;
                            a.refresh()
                        },
                    ))
                    .child(self.btn(
                        cx,
                        if scope.direct {
                            self.t("Ohne Unterordner", "Direct files")
                        } else {
                            self.t("Mit Unterordnern", "Include subfolders")
                        },
                        0,
                        |a, _, _| {
                            a.s.filter.scope.direct = !a.s.filter.scope.direct;
                            a.refresh()
                        },
                    ))
                    .child(self.btn(
                        cx,
                        self.t("Mind. 2 Treffer", "2+ matches"),
                        if scope.pair { ACCENT } else { 0 },
                        |a, _, _| {
                            a.s.filter.scope.pair = !a.s.filter.scope.pair;
                            a.refresh()
                        },
                    )),
            );
        }
        controls
    }

    pub fn duplicate_line(&mut self, k: usize, width: f32, cx: &mut Cx) -> Div {
        let height = px(if self.s.large { 84. } else { 68. });
        let base = row().h(height).w(px(width.max(160.))).px_2().rounded_lg();
        match self.grouped.lines[k] {
            Line::Heading {
                number,
                matched,
                copies,
                size,
            } => base
                .bg(self.pale())
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format!("{} {number}", self.t("Gruppe", "Group"))),
                )
                .child(div().text_color(self.muted()).child(format!(
                    "  {copies} {}   ·   {} {}",
                    self.t("Kopien", "copies"),
                    bytes(size),
                    self.t("je Datei", "each")
                )))
                .when(matched != copies, |d| {
                    d.child(format!("  ·  {matched} {}", self.t("Treffer", "matches")))
                }),
            Line::File { index, position } => {
                let photo = if self.grid && self.items[index].kind == 0 {
                    Some(self.picture(index, false, cx))
                } else {
                    None
                };
                let file = &self.items[index];
                let selected = self.s.marked.contains_key(&file.path);
                let protected = self.s.safe(&file.path);
                let hover = self.pale();
                let mark = if protected {
                    "♥"
                } else if selected {
                    "☑"
                } else if position.is_none() {
                    "—"
                } else {
                    "☐"
                };
                let path = file.path.display().to_string();
                let content = col()
                    .gap_0()
                    .flex_1()
                    .min_w_0()
                    .child(
                        row()
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(file.name()),
                            )
                            .when(position.is_none(), |r| {
                                r.child(
                                    div()
                                        .flex_none()
                                        .text_color(self.muted())
                                        .child(self.t("Nur zum Vergleich", "For context only")),
                                )
                            }),
                    )
                    .child(
                        div()
                            .id(("path", index))
                            .overflow_x_scroll()
                            .whitespace_nowrap()
                            .text_color(self.muted())
                            .child(path),
                    );
                let copy = row()
                    .id(("copy", index))
                    .px_2()
                    .gap_2()
                    .rounded_md()
                    .min_w_0()
                    .flex_1()
                    .h_full()
                    .border_1()
                    .border_color(if self.current == Some(index) {
                        rgb(ACCENT)
                    } else {
                        rgba(0)
                    })
                    .when(selected, |d| d.bg(self.active()))
                    .cursor_pointer()
                    .hover(move |d| d.bg(hover))
                    .child(mark)
                    .when_some(photo, |d, img| d.child(col().size(px(52.)).child(img)))
                    .child(content)
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |a, _, _, cx| {
                            a.current = Some(index);
                            a.details = true;
                            cx.notify()
                        }),
                    )
                    .on_click(cx.listener(move |a, e: &ClickEvent, _, cx| {
                        if let Some(n) = position
                            && e.click_count() == 1
                        {
                            a.select(n, true, e.modifiers().shift);
                            a.save()
                        } else {
                            a.current = Some(index);
                            a.details = true;
                        }
                        cx.notify()
                    }));
                base.child(copy)
                    .when(width > 730., |d| {
                        d.child(
                            self.btn(cx, self.t("Nur hier", "Only here"), 0, move |a, _, _| {
                                a.s.filter.scope = Scope {
                                    folder: a.items[index].path.parent().map(Path::to_path_buf),
                                    direct: true,
                                    ..Default::default()
                                };
                                a.refresh()
                            }),
                        )
                    })
                    .child(self.btn(
                        cx,
                        self.t("Pfad kopieren", "Copy path"),
                        0,
                        move |a, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(
                                a.items[index].path.display().to_string(),
                            ))
                        },
                    ))
            }
        }
    }
}
