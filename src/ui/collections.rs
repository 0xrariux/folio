use super::{Palette, action, label, rgb};
use crate::{
    collections::PropertyField,
    state::{Panel, State},
};
use folio::icons::controls as g;
use folio::{
    collection::{Priority, Status, View},
    model::Page,
};
use rune::{El, ScrollSpec, col, el, row};

pub(super) fn status_color(status: Status, p: Palette) -> rune::Color {
    match status {
        Status::Todo => p.muted,
        Status::InProgress => {
            if p.bg.luminance() < 0.1 {
                rgb(140, 185, 211)
            } else {
                rgb(54, 105, 137)
            }
        }
        Status::Done => p.accent,
    }
}
fn priority_color(priority: Priority, p: Palette) -> rune::Color {
    match priority {
        Priority::Low => p.faint,
        Priority::Medium => p.muted,
        Priority::High => {
            if p.bg.luminance() < 0.1 {
                rgb(232, 176, 121)
            } else {
                rgb(164, 87, 40)
            }
        }
    }
}
pub(super) fn status_button(page: &Page, p: Palette) -> El {
    let id = page.id.clone();
    let anchor = format!("status-{id}");
    let key = anchor.clone();
    super::button(key, page.properties.status.name(), p, move |s, _| {
        s.panel = Panel::Property {
            id: id.clone(),
            field: PropertyField::Status,
            anchor: anchor.clone(),
        }
    })
    .gap(6.0)
    .child(
        rune::icon(&g::STATUS_DOT, 14.0)
            .color(status_color(page.properties.status, p))
            .a11y_hidden(),
    )
    .child(label(page.properties.status.name(), 12.0, p.muted))
    .label(format!("Status: {}", page.properties.status.name()))
    .fill(status_color(page.properties.status, p).alpha(0.12))
    .radius(12.)
    .h(26.)
}
pub(super) fn priority_button(page: &Page, p: Palette) -> El {
    let id = page.id.clone();
    let anchor = format!("priority-{id}");
    let key = anchor.clone();
    let color = priority_color(page.properties.priority, p);
    super::button(key, page.properties.priority.name(), p, move |s, _| {
        s.panel = Panel::Property {
            id: id.clone(),
            field: PropertyField::Priority,
            anchor: anchor.clone(),
        }
    })
    .gap(6.)
    .child(rune::icon(&g::FLAG, 14.).color(color).a11y_hidden())
    .child(label(page.properties.priority.name(), 12., color))
    .label(format!("Priority: {}", page.properties.priority.name()))
    .fill(color.alpha(0.08))
    .radius(12.)
    .h(26.)
}
pub(super) fn details_button(page: &Page, title: &str, p: Palette) -> El {
    let id = page.id.clone();
    let anchor = format!("details-{id}");
    let key = anchor.clone();
    let edit = move |s: &mut State, tx: &mut rune::Tx| {
        s.open_properties(&id, &anchor);
        tx.focus("property-due", false);
    };
    if title == "•••" {
        super::icons::control(key, "Edit due date and tags", &g::MORE, p, edit)
    } else {
        super::button(key, title, p, edit)
            .justify_start()
            .px(6.0)
            .min_w(0.0)
            .child(label(title, 12.0, p.muted).min_w(0.0).truncate())
    }
}
pub(super) fn title_button(page: &Page, p: Palette) -> El {
    let id = page.id.clone();
    row()
        .key(format!("record-{id}"))
        .role("button")
        .label(page.display_title())
        .focusable(true)
        .grow(1.0)
        .min_w(130.0)
        .h(33.0)
        .gap(7.0)
        .center_y()
        .radius(4.0)
        .hover(p.tint)
        .on_press(move |s: &mut State, tx: &mut rune::Tx| {
            if s.entity_click(&id) {
                return;
            }
            s.select(&id);
            tx.scroll_to_y("document-scroll", 0.0);
        })
        .child(super::icons::page_icon(page, 16.0, p.muted, p))
        .child(
            label(page.display_title(), 13.0, p.ink)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
}
fn board_card(s: &State, page: &Page, p: Palette, width: f32) -> El {
    let status = page.properties.status;
    let forward_id = page.id.clone();
    let back_id = page.id.clone();
    let drag_id = page.id.clone();
    let color = priority_color(page.properties.priority, p);
    let mut attributes = if width >= 660. {
        row().center_y()
    } else {
        col()
    };
    attributes = attributes.gap(7.).child(
        row()
            .gap(5.)
            .center_y()
            .child(rune::icon(&g::FLAG, 12.).color(color).a11y_hidden())
            .child(label(page.properties.priority.name(), 11., color)),
    );
    if let Some(due) = &page.properties.due {
        if width >= 660. {
            attributes = attributes.child(el().grow(1.));
        }
        let late = folio::dashboard::overdue(page, &s.today);
        attributes = attributes.child(
            row()
                .gap(5.)
                .center_y()
                .child(
                    rune::icon(if late { &g::ALERT } else { &g::CLOCK }, 12.)
                        .color(if late { p.danger() } else { p.faint })
                        .a11y_hidden(),
                )
                .child(label(due, 11., if late { p.danger() } else { p.muted })),
        );
    }
    let mut card = col()
        .key(format!("card-{}", page.id))
        .w_full()
        .min_w(0.0)
        .padding(if width < 640. { 8. } else { 10. })
        .gap(6.)
        .radius(7.)
        .fill(p.bg)
        .border(1.0, p.line)
        .child(
            title_button(page, p)
                .min_w(0.0)
                .on_drag(move |s: &mut State, d, tx| {
                    s.drag_entity(&drag_id, crate::entity_drag::Kind::Card, d, tx)
                }),
        )
        .child(attributes);
    if !page.properties.tags.is_empty() {
        card = card.child(
            row().child(
                row()
                    .h(21.)
                    .px(7.)
                    .min_w(0.)
                    .center_y()
                    .radius(6.)
                    .fill(p.tint)
                    .child(
                        label(page.properties.tags.join(" · "), 11., p.accent)
                            .min_w(0.)
                            .truncate(),
                    ),
            ),
        );
    }
    card.child(
        row()
            .gap(2.0)
            .center_y()
            .child(details_button(page, "•••", p).label("Edit due date and tags"))
            .child(el().grow(1.0))
            .child(
                super::icons::control(
                    format!("board-back-{}", page.id),
                    "Previous status",
                    &g::CHEVRON_LEFT,
                    p,
                    move |s, _| s.set_status(&back_id, status.next(false)),
                )
                .label("Previous status"),
            )
            .child(
                super::icons::control(
                    format!("board-forward-{}", page.id),
                    "Next status",
                    &g::CHEVRON_RIGHT,
                    p,
                    move |s, _| s.set_status(&forward_id, status.next(true)),
                )
                .label("Next status"),
            ),
    )
}

fn board(s: &State, p: Palette, width: f32, height: f32, items: &[usize]) -> El {
    let mut columns = row().w(width.max(542.)).h_full().gap(10.);
    for status in Status::ALL {
        let selected: Vec<_> = items
            .iter()
            .copied()
            .filter(|&i| s.pages[i].properties.status == status)
            .collect();
        let count = selected.len();
        let cards = col().key(format!("cards-{status:?}")).gap(8.).w_full();
        let cards = if count == 0 {
            cards.child(label("No records", 11., p.faint).padding(8.))
        } else if count <= 32 {
            cards.children(
                selected
                    .into_iter()
                    .map(|i| board_card(s, &s.pages[i], p, width)),
            )
        } else {
            // Card heights vary with optional dates and tags. Rune measures the
            // visible cards and estimates the unmounted part of each column.
            let records = std::rc::Rc::new(selected);
            let keys = records.clone();
            cards.growth(rune::GrowthSpec::default()).virtual_rows(
                count,
                136.,
                move |s: &State, i| format!("card-{}", s.pages[keys[i]].id).into(),
                move |s: &State, i| board_card(s, &s.pages[records[i]], p, width),
            )
        };
        columns = columns.child(
            col()
                .key(format!("column-{status:?}"))
                .border(
                    1.0,
                    if super::entity_target(s, &format!("board-drop-{status:?}")) {
                        p.accent
                    } else {
                        p.line
                    },
                )
                .border_layout()
                .grow(1.0)
                .min_w(174.)
                .min_h(0.0)
                .h_full()
                .padding(8.)
                .gap(9.)
                .radius(9.)
                .fill(p.sidebar)
                .child(
                    row()
                        .gap(6.0)
                        .center_y()
                        .child(
                            rune::icon(&g::STATUS_DOT, 12.0)
                                .color(status_color(status, p))
                                .a11y_hidden(),
                        )
                        .child(
                            label(status.name(), 12., p.ink).font(rune::TextStyle::new(12., 600.)),
                        )
                        .child(el().grow(1.))
                        .child(
                            row()
                                .h(20.)
                                .px(7.)
                                .center()
                                .radius(10.)
                                .fill(status_color(status, p).alpha(0.11))
                                .child(label(count.to_string(), 11., p.ink)),
                        ),
                )
                .child(super::entity_scroll(
                    col()
                        .key(format!("board-scroll-{status:?}"))
                        .grow(1.0)
                        .min_h(0.0)
                        .scroll(ScrollSpec {
                            stick_bottom: false,
                        })
                        .child(cards),
                    s,
                    &format!("board-scroll-{status:?}"),
                ))
                .child(super::icons::action(
                    format!("add-{status:?}"),
                    "New record",
                    &g::PLUS,
                    p,
                    move |s, tx| s.create_record(Some(status), tx),
                ))
                .child(
                    el().key(format!("board-drop-{status:?}"))
                        .absolute(0.0, 0.0)
                        .w_full()
                        .h_full(),
                ),
        );
    }
    col()
        .key("collection-board")
        .w_full()
        .h((height - 304.).clamp(300., 540.))
        .min_h(0.0)
        .scroll_x()
        .child(columns)
}
pub(super) fn search(s: &State, p: Palette) -> El {
    super::search_field(
        "collection-search",
        "Search records",
        &s.collection_search,
        |s| &mut s.collection_search,
        |s, tx| match s
            .current()
            .and_then(|page| page.collection.as_ref())
            .map(|base| base.view)
        {
            Some(View::Board) => {
                for status in Status::ALL {
                    tx.scroll_to_y(format!("board-scroll-{status:?}"), 0.);
                }
            }
            Some(View::Calendar) => {}
            Some(View::Table) => tx.scroll_to_y("collection-table", 0.),
            _ => tx.scroll_to_y("dashboard-details", 0.),
        },
        p,
    )
    .grow(1.)
    .min_w(110.)
}

pub(super) fn view(s: &State, p: Palette, width: f32, height: f32) -> El {
    let Some(settings) = s.current().and_then(|page| page.collection.as_ref()) else {
        return el();
    };
    let indices = s.collection_indices();
    let count = indices.len();
    let mut tabs = row()
        .key("collection-tabs")
        .w_full()
        .h(36.0)
        .gap(5.0)
        .center_y();
    for (key, title, view, glyph) in [
        ("view-table", "Table", View::Table, &g::TABLE),
        ("view-board", "Kanban", View::Board, &g::BOARD),
        (
            "view-calendar",
            "Calendar",
            View::Calendar,
            &folio::icons::CALENDAR,
        ),
        (
            "view-dashboard",
            "Dashboard",
            View::Dashboard,
            &folio::icons::DASHBOARD,
        ),
    ] {
        let selected = settings.view == view;
        let ink = if selected { p.accent } else { p.muted };
        tabs = tabs.child(
            super::button(key, title, p, move |s, _| s.collection_view(view))
                .label(if selected {
                    format!("{title} (selected)")
                } else {
                    title.into()
                })
                .help(title)
                .gap(6.)
                .radius(7.)
                .px(8.)
                .fill(if selected { p.tint } else { p.bg })
                .child(rune::icon(glyph, 15.).color(ink).a11y_hidden())
                .children((width >= 550. || selected).then(|| {
                    label(title, 12., ink).font(rune::TextStyle::new(
                        12.,
                        if selected { 600. } else { 400. },
                    ))
                })),
        );
    }
    let current = settings.active().map_or("Saved views", |v| v.name.as_str());
    tabs = tabs
        .child(el().grow(1.))
        .children((width >= 700.).then(|| {
            label(
                format!("{count} record{}", if count == 1 { "" } else { "s" }),
                11.,
                p.faint,
            )
        }))
        .child(
            super::icons::action("collection-views", current, &g::TEMPLATES, p, |s, tx| {
                s.open_views(false);
                tx.focus("view-name", false);
            })
            .max_w(if width < 700. { 145. } else { 200. })
            .border(1., p.line)
            .help("Saved views · Manage filters and sorting")
            .child(
                rune::icon(&g::CHEVRON_DOWN, 12.)
                    .color(p.muted)
                    .a11y_hidden(),
            ),
        );
    let filter = s.tracking_filter();
    let tool =
        |key: &str, title: &str, glyph: &'static rune::Icon, f: fn(&mut State, &mut rune::Tx)| {
            if width < 560. {
                super::icons::control(key, title, glyph, p, f)
            } else {
                super::icons::action(key, title, glyph, p, f)
            }
        };
    let mut body = col()
        .w_full()
        .gap(12.0)
        .instant_changes()
        .child(
            col()
                .key("collection-view-header")
                .w_full()
                .gap(7.0)
                .child(tabs)
                .child(
                    el().key("collection-tabs-divider")
                        .w_full()
                        .h(1.0)
                        .fill(p.line),
                ),
        )
        .child(
            row()
                .key("collection-tools")
                .gap(7.0)
                .center_y()
                .child(search(s, p))
                .child(
                    tool(
                        "collection-filter",
                        if filter.active() {
                            "Active filters"
                        } else {
                            "Filter"
                        },
                        &g::FILTER,
                        |s, _| s.panel = Panel::CollectionFilter,
                    )
                    .fill(if filter.active() { p.tint } else { p.bg }),
                )
                .child(tool("collection-sort", "Sort", &g::SORT, |s, _| {
                    s.panel = Panel::CollectionSort
                }))
                .child(tool(
                    "collection-columns",
                    "Columns",
                    &g::COLUMNS,
                    |s, tx| {
                        s.open_columns();
                        tx.focus("column-name", false);
                    },
                ))
                .child(
                    super::icons::primary("new-record", "New", &g::PLUS, p, |s, tx| {
                        s.create_record(None, tx)
                    })
                    .label("New record"),
                ),
        );
    if filter.active() || !s.collection_search.text.is_empty() {
        body = body.child(action(
            "reset-tracking",
            "Clear filters and search",
            p,
            |s, _| s.clear_tracking(),
        ));
    }
    if !s.workspace.selected_records.is_empty() {
        body = body.child(super::selection::records(s, p));
    }
    body.child(match settings.view {
        View::Table => super::table::view(s, p, indices),
        View::Board => board(s, p, width, height, &indices),
        View::Calendar => {
            let records: Vec<_> = indices.iter().map(|&i| &s.pages[i]).collect();
            super::calendar::view(s, p, &records)
        }
        View::Dashboard => super::dashboard::view(s, p, indices),
    })
}

/// The same label width and value inset apply to built-in and custom properties.
pub(super) fn property_row(key: &str, title: &str, value: El, p: Palette) -> El {
    row()
        .key(format!("record-property-{key}"))
        .w_full()
        .gap(12.0)
        .center_y()
        .child(label(title, 11.0, p.faint).w(150.0).truncate().help(title))
        .child(
            el().key(format!("property-value-{key}"))
                .grow(1.0)
                .min_w(0.0)
                .child(value),
        )
}

pub(super) fn properties(s: &State, page: &Page, p: Palette) -> El {
    col()
        .key("record-properties")
        .w_full()
        .gap(7.0)
        .py(7.0)
        .child(property_row(
            "status",
            "Status",
            status_button(page, p).px(6.0).justify_start(),
            p,
        ))
        .child(property_row(
            "priority",
            "Priority",
            priority_button(page, p).px(6.0).justify_start(),
            p,
        ))
        .child(property_row(
            "due",
            "Due date",
            details_button(
                page,
                page.properties
                    .due
                    .as_deref()
                    .unwrap_or("Add a due date or tags"),
                p,
            ),
            p,
        ))
        .child(if page.properties.tags.is_empty() {
            el()
        } else {
            property_row(
                "tags",
                "Tags",
                label(page.properties.tags.join(" · "), 11.0, p.accent)
                    .px(6.0)
                    .w_full()
                    .wrap(),
                p,
            )
        })
        .child(super::custom_fields::record_fields(s, page, p))
}
