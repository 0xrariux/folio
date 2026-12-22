use super::{Palette, blocks, collections, icons, label};
use crate::state::{Panel, Phase, State};
use folio::icons::controls as g;
use rune::{El, ScrollSpec, SurfaceFit, TextStyle, col, el, row, text_input};

// A page stores only the cover number. Let Rune rasterize off the UI thread
// and reuse the same image across pages and window resizes.
fn landscape(cache: &rune::ImageCache, style: u8) -> Option<rune::Image> {
    use std::sync::{Arc, LazyLock};
    static IMAGES: LazyLock<[Arc<[u8]>; 3]> = LazyLock::new(|| {
        [
            Arc::from(&include_bytes!("../../assets/covers/alpine.svg")[..]),
            Arc::from(&include_bytes!("../../assets/covers/coast.svg")[..]),
            Arc::from(&include_bytes!("../../assets/covers/dunes.svg")[..]),
        ]
    });
    let bytes = IMAGES.get(style.checked_sub(1)? as usize)?;
    Some(cache.load_scaled(Arc::clone(bytes), 1024., 2.))
}

#[test]
fn all_page_covers_render() {
    let cache = rune::ImageCache::new(std::sync::Arc::new(|| {}));
    for style in 1..=3 {
        let [w, h] = landscape(&cache, style).unwrap().wait().unwrap();
        assert_eq!(w, 2048);
        assert!(h > 280 && h < 295);
    }
}

fn cover(s: &State, style: u8, width: f32, p: Palette) -> El {
    let banner = el()
        .key("page-cover")
        .w_full()
        .h(((width + 70.) * 0.12).clamp(84., 130.))
        .a11y_hidden()
        .gradient(p.tint, p.sidebar);
    match s
        .workspace
        .images
        .as_ref()
        .and_then(|cache| landscape(cache, style))
    {
        Some(image) => banner.pixels_fit(image.pixels(), SurfaceFit::Fill),
        None => banner,
    }
}

fn header(s: &State, p: Palette, width: f32) -> El {
    let mut bar = row()
        .h(48.0)
        .px(16.0)
        .gap(4.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.line)
        .child(
            icons::control("back", "Previous page", &g::CHEVRON_LEFT, p, |s, tx| {
                s.travel(false);
                tx.scroll_to_y("document-scroll", 0.0);
            })
            .disabled(s.history_at == 0)
            .opacity(if s.history_at == 0 { 0.42 } else { 1. }),
        )
        .child(
            icons::control("forward", "Next page", &g::CHEVRON_RIGHT, p, |s, tx| {
                s.travel(true);
                tx.scroll_to_y("document-scroll", 0.0);
            })
            .disabled(s.history_at + 1 >= s.history.len())
            .opacity(if s.history_at + 1 >= s.history.len() {
                0.42
            } else {
                1.
            }),
        );
    if let Some(page) = s.current() {
        let parents = s.ancestors(&page.id);
        let max_parents = if width < 670. {
            1
        } else if width < 860. {
            2
        } else {
            3
        };
        let skip = parents.len().saturating_sub(max_parents);
        if skip != 0 || parents.is_empty() {
            bar = bar
                .child(label(
                    if skip == 0 { "Notebook" } else { "…" },
                    12.,
                    p.faint,
                ))
                .child(
                    rune::icon(&g::CHEVRON_RIGHT, 12.)
                        .color(p.faint)
                        .a11y_hidden(),
                );
        }
        for id in parents.into_iter().skip(skip) {
            let Some(parent) = s.pages.iter().find(|p| p.id == id) else {
                continue;
            };
            bar = bar
                .child(
                    super::button(
                        format!("breadcrumb-{id}"),
                        parent.display_title(),
                        p,
                        move |s, tx| {
                            s.select(&id);
                            tx.scroll_to_y("document-scroll", 0.0);
                        },
                    )
                    .max_w(130.)
                    .px(4.)
                    .help(parent.display_title())
                    .child(
                        label(parent.display_title(), 12., p.muted)
                            .min_w(0.)
                            .truncate(),
                    ),
                )
                .child(
                    rune::icon(&g::CHEVRON_RIGHT, 12.)
                        .color(p.faint)
                        .a11y_hidden(),
                );
        }
        let favorite = if page.favorite {
            "Remove from favorites"
        } else {
            "Add to favorites"
        };
        bar = bar
            .child(
                label(page.display_title(), 12., p.ink)
                    .grow(1.)
                    .min_w(0.)
                    .truncate(),
            )
            .child(icons::control(
                "cover-cycle",
                if page.cover == 0 {
                    "Add cover"
                } else {
                    "Change cover"
                },
                &g::COVER,
                p,
                |s, _| s.appearance(None, true, false),
            ))
            .child(
                super::button("favorite-page", favorite, p, |s, _| s.favorite())
                    .size(30., 30.)
                    .px(6.)
                    .help(favorite)
                    .child(
                        rune::icon(
                            if page.favorite {
                                &g::STAR_FILLED
                            } else {
                                &g::STAR
                            },
                            16.,
                        )
                        .color(if page.favorite { p.accent } else { p.muted })
                        .a11y_hidden(),
                    ),
            )
            .child(
                icons::control("page-menu", "Page actions", &g::MORE, p, |s, _| {
                    s.panel = Panel::Page
                })
                .press_on_down(),
            );
    }
    bar
}

fn heading(s: &State, page: &folio::model::Page, p: Palette, width: f32) -> El {
    let mut title = col().grow(1.).min_w(0.).gap(3.).child(
        row()
            .key("page-heading")
            .role("heading")
            .level(1)
            .label(page.display_title())
            .w_full()
            .min_w(0.)
            .child(
                text_input(
                    &s.title,
                    TextStyle::new(if width < 640. { 28. } else { 32. }, 650.),
                )
                .key("page-title")
                .label("Page title")
                .w_full()
                .single_line()
                .color(p.ink)
                .caret(p.accent, p.text_selection())
                .placeholder("Untitled", p.faint)
                .on_edit(|s: &mut State| &mut s.title)
                .on_input_change(|s: &mut State, _| s.edit())
                .on_submit(|s: &mut State, tx| s.focus_active(tx)),
            ),
    );
    if page.archived {
        title = title.child(label("Archived page", 12., p.muted));
    } else if page.collection.is_none() && page.dashboard.is_none() {
        let words = page.plain_text.split_whitespace().count();
        let count = s.blocks.len();
        let (done, tasks) = folio::outline::task_totals(s.blocks.iter().map(|b| &b.data));
        let mut stats = row().gap(10.).center_y().child(label(
            format!(
                "{words} word{}  ·  {count} block{}",
                if words == 1 { "" } else { "s" },
                if count == 1 { "" } else { "s" }
            ),
            11.,
            p.muted,
        ));
        if tasks != 0 {
            stats = stats
                .child(
                    el().size(56., 5.).radius(2.5).fill(p.line).child(
                        el().h(5.)
                            .w(56. * done as f32 / tasks as f32)
                            .radius(2.5)
                            .fill(p.accent),
                    ),
                )
                .child(label(super::task_count(done, tasks), 11., p.accent));
        }
        title = title.child(stats);
    }
    row()
        .w_full()
        .gap(14.)
        .center_y()
        .child(
            row()
                .key("page-icon")
                .role("button")
                .label("Change page icon")
                .help("Change page icon")
                .focusable(true)
                .size(48., 48.)
                .center()
                .radius(12.)
                .fill(p.tint)
                .hover(p.accent.alpha(0.18))
                .on_press(|s: &mut State| s.panel = Panel::Icons)
                .child(icons::page_icon(page, 29., p.accent, p)),
        )
        .child(title)
}

pub(super) fn view(s: &State, p: Palette, width: f32, height: f32) -> El {
    let Some(page) = s.current() else {
        let (title, hint) = match s.phase {
            Phase::Loading => (
                "Opening your notebook…",
                "Your pages will be ready in a moment.",
            ),
            Phase::Failed(_) => (
                "The notebook could not be opened.",
                "Error details are shown below.",
            ),
            Phase::Ready => (
                "Your notebook is empty",
                "Create a page to start your notebook.",
            ),
        };
        return col().grow(1.0).min_h(0.0).child(header(s, p, width)).child(
            col()
                .grow(1.0)
                .center()
                .gap(15.0)
                .child(label(title, 23.0, p.ink))
                .child(label(hint, 13.0, p.muted))
                .children(matches!(s.phase, Phase::Ready).then(|| {
                    icons::primary("first-page", "New page", &g::PLUS, p, |s, tx| {
                        s.create(false);
                        tx.focus("page-title", false);
                    })
                })),
        );
    };
    if page.protected.is_some() {
        return super::settings::locked_page(s, page, p);
    }
    let mut content = col().w_full().gap(16.0);
    if !page.wide {
        content = content.max_w(770.0);
    }
    content = content
        .child(heading(s, page, p, width))
        .children(
            page.parent_id
                .as_ref()
                .is_some_and(|id| {
                    s.pages
                        .iter()
                        .any(|p| p.id == *id && p.collection.is_some())
                })
                .then(|| collections::properties(s, page, p)),
        )
        .child(if s.demo && page.id == "demo-icon-catalog" {
            super::icons::catalog(p, width)
        } else if s.demo && page.id == "demo-control-catalog" {
            super::icons::controls_catalog(p, width)
        } else if page.dashboard.is_some() {
            super::dashboard::global(s, p)
        } else if page.collection.is_some() {
            collections::view(
                s,
                p,
                if page.wide { width } else { width.min(770.0) },
                height,
            )
        } else {
            col()
                .w_full()
                .gap(10.0)
                .on_drop_files(|s: &mut State, files, _| s.import_files(files))
                .children((!s.selection.ids.is_empty()).then(|| super::selection::blocks(s, p)))
                .child(blocks::toolbar(s, p, width))
                .child(blocks::view(s, p))
        });
    if page.collection.is_none() {
        let mut children = s
            .pages
            .iter()
            .filter(|child| child.parent_id.as_deref() == Some(&page.id) && !child.archived)
            .peekable();
        if children.peek().is_some() {
            let mut links = col()
                .gap(4.0)
                .py(12.0)
                .child(label("ON THIS PAGE", 9.0, p.faint));
            for child in children {
                let id = child.id.clone();
                links = links.child(
                    super::icons::page_action(
                        format!("child-link-{id}"),
                        child.display_title(),
                        child,
                        p,
                        move |s, tx| {
                            s.select(&id);
                            tx.scroll_to_y("document-scroll", 0.0);
                        },
                    )
                    .w_full()
                    .justify_start()
                    .border_sides([0.0, 0.0, 1.0, 0.0], p.line),
                );
            }
            content = content.child(links);
        }
    }
    content = content.child(
        row()
            .gap(12.0)
            .py(20.0)
            .child(super::icons::action(
                "new-child",
                if page.collection.is_some() {
                    "New record"
                } else {
                    "Add a subpage"
                },
                &g::PLUS,
                p,
                |s, tx| {
                    if s.current().is_some_and(|p| p.collection.is_some()) {
                        s.create_record(None, tx);
                    } else {
                        s.create(true);
                        tx.focus("page-title", false);
                    }
                },
            ))
            .child(super::icons::action(
                "page-templates",
                "Choose a template",
                &g::TEMPLATES,
                p,
                |s, _| s.panel = Panel::Templates,
            )),
    );
    let backlinks = s.backlinks(&page.id);
    if !backlinks.is_empty() {
        let mut links = col()
            .key("backlinks")
            .w_full()
            .gap(3.0)
            .py(12.0)
            .border_sides([1.0, 0.0, 0.0, 0.0], p.line)
            .child(label(
                format!(
                    "{} BACKLINK{}",
                    backlinks.len(),
                    if backlinks.len() == 1 { "" } else { "S" }
                ),
                10.0,
                p.faint,
            ));
        for source in backlinks {
            let id = source.id.clone();
            links = links.child(
                super::icons::page_action(
                    format!("backlink-{id}"),
                    source.display_title(),
                    source,
                    p,
                    move |s, tx| {
                        s.select(&id);
                        tx.scroll_to_y("document-scroll", 0.0);
                    },
                )
                .w_full()
                .justify_start(),
            );
        }
        content = content.child(links);
    }
    let mut scroll = col()
        .key("document-scroll")
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec {
            stick_bottom: false,
        });
    if page.cover > 0 {
        scroll = scroll.child(cover(s, page.cover, width, p));
    }
    scroll = scroll.child(
        row()
            .w_full()
            .px(35.0)
            .py(if width < 640. { 16. } else { 22. })
            .justify_center()
            .child(content),
    );
    if let Some(feed) = s.block_drag.scroll_feed() {
        scroll = scroll
            .on_layout_tx(|s: &mut State, rect, tx| {
                s.block_drag.set_viewport(rect);
                tx.live_only();
            })
            .on_scroll_offset(move |position| feed.set(position));
    }
    col()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .child(header(s, p, width))
        .child(super::entity_scroll(scroll, s, "document-scroll"))
}
