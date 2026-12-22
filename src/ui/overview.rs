use super::{Palette, label};
use crate::{
    overview::{Item, Tasks},
    state::State,
};
use folio::{document::Kind, icons::controls as g, model::Page, outline};
use rune::{El, ScrollSpec, TextStyle, col, el, row};

fn metric(key: &str, title: &str, count: usize, glyph: &'static rune::Icon, p: Palette) -> El {
    col()
        .key(key)
        .grow(1.)
        .min_w(0.)
        .padding(12.)
        .gap(6.)
        .radius(9.)
        .fill(p.sidebar)
        .border(1., p.line)
        .child(
            row()
                .gap(6.)
                .center_y()
                .child(rune::icon(glyph, 15.).color(p.accent).a11y_hidden())
                .child(label(title, 11., p.muted).min_w(0.).truncate()),
        )
        .child(label(count.to_string(), 25., p.ink).font(TextStyle::new(25., 600.)))
}

fn entry(item: &Item<'_>, task: bool, p: Palette) -> El {
    let page = item.page.id.clone();
    let block = item.block.id.clone();
    let title = item.block.plain_text();
    let title = if title.trim().is_empty() {
        if task {
            "Untitled task"
        } else {
            "Untitled item"
        }
        .into()
    } else {
        title
    };
    row()
        .key(format!("overview-item-{block}"))
        .role("button")
        .label(format!("{title} — {}", item.page.display_title()))
        .focusable(true)
        .w_full()
        .min_w(0.0)
        .py(8.)
        .px(8.0)
        .gap(10.0)
        .radius(5.0)
        .hover(p.tint)
        .center_y()
        .on_press(move |s: &mut State, tx: &mut rune::Tx| {
            s.open_overview_item(&page, Some(&block), tx)
        })
        .child(
            rune::icon(
                if task {
                    if item.block.checked {
                        &g::CHECK
                    } else {
                        &g::CLOCK
                    }
                } else {
                    &g::BULLET_LIST
                },
                16.0,
            )
            .color(p.accent)
            .a11y_hidden(),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(3.0)
                .child(
                    label(
                        title,
                        14.0,
                        if task && item.block.checked {
                            p.faint
                        } else {
                            p.ink
                        },
                    )
                    .w_full()
                    .truncate(),
                )
                .child(
                    label(item.page.display_title(), 11., p.muted)
                        .w_full()
                        .truncate(),
                ),
        )
        .child(
            rune::icon(&g::ARROW_UP_RIGHT, 13.0)
                .color(p.faint)
                .a11y_hidden(),
        )
}

fn section(title: &str, tools: Option<El>, p: Palette) -> El {
    col()
        .key(format!("overview-section-{title}"))
        .w_full()
        .min_w(0.)
        .gap(4.)
        .padding(12.)
        .radius(9.)
        .border(1., p.line)
        .child(
            row()
                .h(36.)
                .px(6.)
                .center_y()
                .child(
                    label(title, 15., p.ink)
                        .font(TextStyle::new(15., 600.))
                        .role("heading")
                        .level(2)
                        .grow(1.),
                )
                .children(tools),
        )
        .child(el().h(1.).fill(p.line))
}

fn page_entry(kind: &str, page: &Page, description: String, p: Palette) -> El {
    let id = page.id.clone();
    row()
        .key(format!("overview-{kind}-{id}"))
        .role("button")
        .label(page.display_title())
        .focusable(true)
        .w_full()
        .min_w(0.)
        .py(8.)
        .px(8.)
        .gap(10.)
        .center_y()
        .radius(5.)
        .hover(p.tint)
        .on_press(move |s: &mut State, tx: &mut rune::Tx| s.open_overview_item(&id, None, tx))
        .child(super::icons::page_icon(page, 19., p.accent, p))
        .child(
            col()
                .grow(1.)
                .min_w(0.)
                .gap(3.)
                .child(label(page.display_title(), 14., p.ink).w_full().truncate())
                .children(
                    (!description.is_empty())
                        .then(|| label(description, 11., p.muted).w_full().truncate()),
                ),
        )
        .child(
            rune::icon(&g::ARROW_UP_RIGHT, 13.)
                .color(p.faint)
                .a11y_hidden(),
        )
}

fn results(s: &State, p: Palette, width: f32) -> El {
    let summary = s.notebook_overview();
    let searching = !s.overview.search.text.trim().is_empty();
    if searching
        && summary.notes.is_empty()
        && summary.tasks.is_empty()
        && summary.lists.is_empty()
        && summary.databases.is_empty()
    {
        return col()
            .key("overview-empty")
            .w_full()
            .h(230.)
            .center()
            .gap(10.)
            .radius(9.)
            .border(1., p.line)
            .child(rune::icon(&g::SEARCH, 26.).color(p.faint).a11y_hidden())
            .child(label("No matches in this notebook", 16., p.ink))
            .child(label(
                "Try another word or clear your search.",
                12.,
                p.muted,
            ))
            .child(
                super::action("overview-show-all", "Show all results", p, |s, tx| {
                    s.overview.search = Default::default();
                    s.overview.limit = 40;
                    tx.focus("overview-search", false);
                })
                .fill(p.tint),
            );
    }
    let mut body = col().key("overview-results").w_full().gap(16.).child(
        row()
            .w_full()
            .gap(8.)
            .child(metric(
                "overview-notes",
                "Notes",
                summary.notes.len(),
                &folio::icons::PAGE,
                p,
            ))
            .child(metric(
                "overview-tasks",
                "Tasks",
                summary.tasks.len(),
                &g::CLOCK,
                p,
            ))
            .child(metric(
                "overview-done",
                "Completed",
                summary.done,
                &g::CHECK,
                p,
            ))
            .child(metric(
                "overview-lists",
                "List items",
                summary.lists.len(),
                &g::BULLET_LIST,
                p,
            )),
    );
    let mut filters = row().gap(2.).padding(3.).radius(8.).fill(p.sidebar);
    for (key, title, filter) in [
        ("all", "All", Tasks::All),
        ("open", "Open", Tasks::Open),
        ("done", "Done", Tasks::Done),
    ] {
        let active = s.overview.tasks == filter;
        filters = filters.child(
            super::button(format!("overview-filter-{key}"), title, p, move |s, _| {
                s.overview.tasks = filter;
                s.overview.limit = 40;
            })
            .h(25.)
            .fill(if active { p.tint } else { p.sidebar })
            .child(label(title, 12., if active { p.accent } else { p.muted })),
        );
    }
    let mut tasks = section("Tasks", Some(filters), p);
    let visible: Vec<_> = summary
        .tasks
        .iter()
        .filter(|item| match s.overview.tasks {
            Tasks::All => true,
            Tasks::Open => !item.block.checked,
            Tasks::Done => item.block.checked,
        })
        .collect();
    for item in visible.iter().take(s.overview.limit) {
        tasks = tasks.child(entry(item, true, p));
    }
    if visible.is_empty() {
        tasks = tasks.child(label(
            if searching {
                "No tasks match your search and filter."
            } else if summary.tasks.is_empty() {
                "No tasks yet. Add a task to a note to see it here."
            } else {
                "No tasks match this filter."
            },
            12.0,
            p.faint,
        ));
    }
    let mut activity = col()
        .key("overview-activity")
        .gap(16.)
        .min_w(0.)
        .child(tasks);
    let mut pages = col().key("overview-pages").gap(16.).min_w(0.);

    if !summary.lists.is_empty() {
        let mut lists = section("List items", None, p);
        for item in summary.lists.iter().take(s.overview.limit) {
            lists = lists.child(entry(item, false, p));
        }
        activity = activity.child(lists);
    }

    if !summary.databases.is_empty() {
        let mut databases = section("Databases", None, p);
        let counts = super::dashboard::completion_by_database(s.pages.iter().filter(|page| {
            !page.archived && page.protected.is_none() && !s.settings.unlocked.contains(&page.id)
        }));
        for page in summary.databases.iter().take(s.overview.limit) {
            let (done, total) = counts.get(page.id.as_str()).copied().unwrap_or_default();
            let detail = if total == 0 {
                "No records yet".into()
            } else {
                format!("{done} of {total} records completed")
            };
            databases = databases.child(page_entry("database", page, detail, p));
        }
        pages = pages.child(databases);
    }
    let mut notes = section("Notes", None, p);
    for page in summary.notes.iter().take(s.overview.limit) {
        let (done, total) = outline::task_totals(&page.blocks);
        let lists = page
            .blocks
            .iter()
            .filter(|b| matches!(b.kind, Kind::Bullet | Kind::Numbered))
            .count();
        let description = match (total, lists) {
            (0, 0) => page
                .plain_text
                .split_whitespace()
                .take(12)
                .collect::<Vec<_>>()
                .join(" "),
            (0, _) => format!("{lists} list item{}", if lists == 1 { "" } else { "s" }),
            (_, 0) => super::task_count(done, total),
            _ => format!(
                "{} · {lists} list item{}",
                super::task_count(done, total),
                if lists == 1 { "" } else { "s" }
            ),
        };
        notes = notes.child(page_entry("note", page, description, p));
    }
    if summary.notes.is_empty() {
        notes = notes.child(label(
            if searching {
                "No matching notes."
            } else {
                "No notes yet."
            },
            12.,
            p.faint,
        ));
    }
    pages = pages.child(notes);
    body = body.child(if width >= 820. {
        row()
            .w_full()
            .gap(16.)
            .child(activity.grow(1.))
            .child(pages.grow(1.))
    } else {
        col()
            .w_full()
            .gap(16.)
            .child(activity.w_full())
            .child(pages.w_full())
    });
    if [
        visible.len(),
        summary.lists.len(),
        summary.notes.len(),
        summary.databases.len(),
    ]
    .iter()
    .any(|&count| count > s.overview.limit)
    {
        body = body.child(super::action("overview-more", "Show more", p, |s, _| {
            s.overview.limit += 40
        }));
    }
    body
}

pub(super) fn view(s: &State, p: Palette, width: f32) -> El {
    let body = col()
        .w_full()
        .gap(16.)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(16.)
                .child(
                    label("Overview", 30., p.ink)
                        .font(TextStyle::new(30., 650.))
                        .role("heading")
                        .level(1)
                        .grow(1.),
                )
                .child(
                    super::search_field(
                        "overview-search",
                        "Search notes and tasks",
                        &s.overview.search,
                        |s| &mut s.overview.search,
                        |s, tx| {
                            s.overview.limit = 40;
                            tx.scroll_to_y("document-scroll", 0.);
                        },
                        p,
                    )
                    .w((width * 0.42).min(360.)),
                ),
        )
        .child(results(s, p, width));
    col()
        .key("notebook-overview")
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .child(
            row()
                .h(48.)
                .px(18.0)
                .gap(6.0)
                .center_y()
                .border_sides([0.0, 0.0, 1.0, 0.0], p.line)
                .child(super::icons::control(
                    "overview-back",
                    "Back to notes",
                    &g::CHEVRON_LEFT,
                    p,
                    |s, _| s.close_overview(),
                ))
                .child(label("Notebook", 12., p.muted))
                .child(
                    rune::icon(&g::CHEVRON_RIGHT, 12.)
                        .color(p.faint)
                        .a11y_hidden(),
                )
                .child(label("Overview", 12., p.ink)),
        )
        .child(
            col()
                .key("document-scroll")
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(col().w_full().px(30.0).py(25.0).child(body)),
        )
}
