use super::{Palette, label};
use crate::state::{Filter, Panel, SidebarRow, State};
use folio::icons::{self as glyph, controls as g};
use folio::workspace::SidebarShortcut;
use rune::{Align, El, ScrollSpec, Side, TextStyle, col, el, row, text};
use std::rc::Rc;

fn sidebar_action(
    key: &str,
    title: &str,
    glyph: &'static rune::Icon,
    p: Palette,
    f: impl Fn(&mut State, &mut rune::Tx) + 'static,
) -> El {
    super::button(key, title, p, f)
        .w_full()
        .h(34.0)
        .px(10.0)
        .gap(10.0)
        .justify_start()
        .child(rune::icon(glyph, 16.0).color(p.muted).a11y_hidden())
        .child(label(title, 12.0, p.muted).min_w(0.0).truncate())
}

fn update_button(s: &State, p: Palette) -> Option<El> {
    let remote = s.settings.available_update()?;
    let updating = s.settings.updating();
    let title = if updating {
        "Updating Folio…"
    } else if s.settings.update_error.is_some() {
        "Retry update"
    } else {
        "Update Folio"
    };
    let help = if updating {
        s.settings.update_status.clone()
    } else {
        s.settings
            .update_error
            .clone()
            .unwrap_or_else(|| format!("Install Folio v{} and restart", remote.version))
    };
    let ink = if updating { p.ink } else { p.bg };
    Some(
        super::button("sidebar-update", title, p, |s, tx| s.start_update(tx))
            .w_full()
            .h(36.0)
            .gap(8.0)
            .justify_start()
            .fill(if updating { p.tint } else { p.accent })
            .hover(p.accent.alpha(0.9))
            .press(p.accent.alpha(0.8))
            .help(help)
            .disabled(!s.can_start_update())
            .child(rune::icon(&g::ARROW_DOWN, 16.0).color(ink).a11y_hidden())
            .child(label(title, 12.0, ink).min_w(0.0).truncate()),
    )
}

pub(super) fn more_menu(s: &State, p: Palette) -> El {
    use super::panels::icon_item;
    super::panels::surface(
        "sidebar-more-menu",
        "sidebar-more",
        s.workspace.preferences.sidebar_width as f32 - 32.0,
        p,
    )
    .anchored_fit("sidebar-more", Side::Top, Align::Start, 5.0)
    .child(icon_item(
        "new-page-bottom",
        "New page",
        &g::PLUS,
        p,
        |s, tx| {
            s.create(false);
            tx.focus("page-title", false);
        },
    ))
    .child(icon_item(
        "new-collection",
        "New database",
        &glyph::DATABASE,
        p,
        |s, tx| {
            s.create_collection();
            tx.focus("page-title", false);
        },
    ))
    .child(icon_item(
        "templates",
        "Templates",
        &g::TEMPLATES,
        p,
        |s, _| s.panel = Panel::Templates,
    ))
    .child(el().h(1.0).fill(p.line))
    .child(icon_item(
        "workspace-menu",
        "Your notebook",
        &glyph::FOLDER,
        p,
        |s, _| s.panel = Panel::Workspace,
    ))
}

fn management_open(s: &State) -> bool {
    matches!(
        s.panel,
        Panel::Settings
            | Panel::Versions
            | Panel::Library
            | Panel::ModuleReview
            | Panel::ModuleConfirm
    )
}

fn nav(shortcut: SidebarShortcut, s: &State, p: Palette) -> El {
    use crate::entity_drag::Kind;
    let key = match shortcut {
        SidebarShortcut::Overview => "open-dashboard",
        SidebarShortcut::AllPages => "all-pages",
        SidebarShortcut::Favorites => "favorites",
        SidebarShortcut::Archives => "archive-filter",
    };
    let selected = !management_open(s)
        && if shortcut == SidebarShortcut::Overview {
            s.overview.open
        } else {
            !s.overview.open
                && matches!(
                    (shortcut, s.filter),
                    (SidebarShortcut::AllPages, Filter::All)
                        | (SidebarShortcut::Favorites, Filter::Favorites)
                        | (SidebarShortcut::Archives, Filter::Archive)
                )
        };
    let source = format!("shortcut:{}", shortcut.key());
    let click_id = source.clone();
    let dragging = s
        .workspace
        .entity_drag
        .as_ref()
        .is_some_and(|d| d.kind == Kind::Shortcut && d.active);
    let moving = dragging
        && s.workspace
            .entity_drag
            .as_ref()
            .is_some_and(|d| d.id == source);
    let before_key = format!("shortcut-before-{}", shortcut.key());
    let after_key = format!("shortcut-after-{}", shortcut.key());
    let before = dragging && super::entity_target(s, &before_key);
    let after = dragging && super::entity_target(s, &after_key);
    row()
        .key(key)
        .role("button")
        .label(shortcut.name())
        .focusable(true)
        .h(34.0)
        .w_full()
        .px(10.0)
        .gap(10.0)
        .center_y()
        .radius(6.0)
        .fill(
            if (selected && shortcut == SidebarShortcut::Overview) || moving {
                p.tint
            } else {
                p.sidebar
            },
        )
        .opacity(if moving { 0.55 } else { 1.0 })
        .hover(p.ink.alpha(0.04))
        .cursor(if moving {
            rune::Cursor::Grabbing
        } else {
            rune::Cursor::Grab
        })
        .on_drag(move |s: &mut State, drag, tx| s.drag_entity(&source, Kind::Shortcut, drag, tx))
        .on_press(move |s: &mut State, tx: &mut rune::Tx| {
            if s.entity_click(&click_id) {
                return;
            }
            if shortcut != SidebarShortcut::Overview && s.overview.open {
                s.close_overview();
            }
            match shortcut {
                SidebarShortcut::Overview => {
                    s.open_dashboard();
                    tx.scroll_to_y("document-scroll", 0.0);
                }
                SidebarShortcut::AllPages => s.filter = Filter::All,
                SidebarShortcut::Favorites => s.filter = Filter::Favorites,
                SidebarShortcut::Archives => s.filter = Filter::Archive,
            }
            s.panel = Panel::Closed;
        })
        .child(
            rune::icon(shortcut_icon(shortcut), 16.0)
                .color(if selected { p.accent } else { p.faint })
                .a11y_hidden(),
        )
        .child(
            label(
                shortcut.name(),
                12.0,
                if selected { p.accent } else { p.muted },
            )
            .font(TextStyle::new(12., if selected { 600. } else { 400. })),
        )
        .children(
            (selected && shortcut != SidebarShortcut::Overview).then(|| {
                row()
                    .grow(1.)
                    .justify_end()
                    .child(el().size(5., 5.).radius(2.5).fill(p.accent).a11y_hidden())
            }),
        )
        .child(if before {
            el().key("shortcut-drop-indicator")
                .absolute(0.0, 0.0)
                .w_full()
                .h(2.0)
                .radius(1.0)
                .fill(p.accent)
                .a11y_hidden()
        } else if after {
            el().key("shortcut-drop-indicator")
                .absolute(0.0, 32.0)
                .w_full()
                .h(2.0)
                .radius(1.0)
                .fill(p.accent)
                .a11y_hidden()
        } else {
            el()
        })
        .child(
            col()
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .a11y_hidden()
                .child(el().key(before_key).w_full().h(17.0))
                .child(el().key(after_key).w_full().h(17.0)),
        )
}

fn shortcut_icon(shortcut: SidebarShortcut) -> &'static rune::Icon {
    match shortcut {
        SidebarShortcut::Overview => &glyph::DASHBOARD,
        SidebarShortcut::AllPages => &g::TEXT,
        SidebarShortcut::Favorites => &g::STAR,
        SidebarShortcut::Archives => &glyph::ARCHIVE,
    }
}

fn navigation(s: &State, p: Palette) -> El {
    let mut shortcuts = col().w_full().gap(2.0).child(
        row()
            .h(22.0)
            .px(10.0)
            .center_y()
            .child(
                label("SHORTCUTS", 10., p.faint)
                    .font(TextStyle::new(10., 600.))
                    .grow(1.0),
            )
            .child(
                super::icons::control(
                    "customize-navigation",
                    "Customize shortcuts",
                    &g::MORE,
                    p,
                    |s, _| s.panel = Panel::SidebarNavigation,
                )
                .press_on_down()
                .size(24.0, 22.0)
                .px(4.0)
                .disabled(
                    s.workspace.busy
                        || s.settings.busy
                        || s.settings.locked
                        || (!s.demo && !s.workspace.preferences_loaded),
                ),
            ),
    );
    for &shortcut in &s.workspace.preferences.sidebar_shortcuts {
        shortcuts = shortcuts.child(nav(shortcut, s, p));
    }
    shortcuts
}

fn section_heading(title: &str, control: El, p: Palette, compact: bool) -> El {
    let size = if compact { 24. } else { 30. };
    row()
        .center_y()
        .child(
            label(title, 10., p.faint)
                .font(TextStyle::new(10., 600.))
                .role("heading")
                .level(2),
        )
        .child(el().grow(1.0))
        .child(control.size(size, size).px(4.))
}

fn extensions(s: &State, p: Palette, compact: bool) -> El {
    let add = super::icons::control("add-extension", "Browse extensions", &g::PLUS, p, |s, _| {
        s.open_library();
        s.library.tab = crate::module_library::Tab::Discover;
        s.library.search = Default::default();
        s.library.visible_limit = 0;
    })
    .disabled(s.settings.busy || s.workspace.busy);
    let mut link = sidebar_action("versions", "Versions", &glyph::LAYERS, p, |s, _| {
        s.open_versions()
    })
    .fill(if matches!(s.panel, Panel::Versions) {
        p.tint
    } else {
        p.sidebar
    });
    let changes = s.library.versions.changes().count();
    if changes > 0 {
        link = link.child(el().grow(1.0)).child(
            super::management::badge(changes.to_string(), true, p)
                .key("versions-count")
                .self_center(),
        );
    }
    col()
        .key("sidebar-extensions")
        .px(16.0)
        .pt(if compact { 2.0 } else { 6.0 })
        .gap(if compact { 2.0 } else { 4.0 })
        .child(
            section_heading("EXTENSIONS", add, p, compact)
                .key("extensions-header")
                .px(6.0),
        )
        .child(link)
}

pub(super) fn navigation_menu(s: &State, p: Palette) -> El {
    let visible = &s.workspace.preferences.sidebar_shortcuts;
    let mut body = col().gap(4.0).child(
        row()
            .center_y()
            .px(8.0)
            .child(label("Shortcuts", 12.0, p.muted).grow(1.0))
            .child(super::icons::control(
                "reset-shortcuts",
                "Reset shortcuts",
                &g::UNDO,
                p,
                |s, _| s.reset_sidebar_shortcuts(),
            )),
    );
    for (index, &shortcut) in visible.iter().enumerate() {
        body = body.child(
            row()
                .h(34.0)
                .gap(6.0)
                .px(8.0)
                .center_y()
                .child(
                    rune::icon(shortcut_icon(shortcut), 16.0)
                        .color(p.muted)
                        .a11y_hidden(),
                )
                .child(
                    label(shortcut.name(), 12.0, p.ink)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate(),
                )
                .child(
                    super::icons::control(
                        format!("shortcut-up-{}", shortcut.key()),
                        &format!("Move {} up", shortcut.name()),
                        &g::ARROW_UP,
                        p,
                        move |s, _| s.move_sidebar_shortcut(shortcut, true),
                    )
                    .size(24.0, 26.0)
                    .px(4.0)
                    .disabled(index == 0),
                )
                .child(
                    super::icons::control(
                        format!("shortcut-down-{}", shortcut.key()),
                        &format!("Move {} down", shortcut.name()),
                        &g::ARROW_DOWN,
                        p,
                        move |s, _| s.move_sidebar_shortcut(shortcut, false),
                    )
                    .size(24.0, 26.0)
                    .px(4.0)
                    .disabled(index + 1 == visible.len()),
                )
                .child(
                    super::icons::control(
                        format!("shortcut-hide-{}", shortcut.key()),
                        &format!("Hide {}", shortcut.name()),
                        &g::CLOSE,
                        p,
                        move |s, _| s.show_sidebar_shortcut(shortcut, false),
                    )
                    .size(24.0, 26.0)
                    .px(4.0),
                ),
        );
    }
    let hidden: Vec<_> = SidebarShortcut::ALL
        .into_iter()
        .filter(|shortcut| !visible.contains(shortcut))
        .collect();
    if !hidden.is_empty() {
        body = body.child(label("Hidden", 9.0, p.faint).padding(8.0));
        for shortcut in hidden {
            body = body.child(
                super::panels::icon_item(
                    format!("shortcut-add-{}", shortcut.key()),
                    shortcut.name(),
                    &g::PLUS,
                    p,
                    move |s, _| s.show_sidebar_shortcut(shortcut, true),
                )
                .label(format!("Show {}", shortcut.name())),
            );
        }
    }
    super::panels::surface("sidebar-navigation-menu", "customize-navigation", 300.0, p).child(body)
}

fn page_row(s: &State, p: Palette, item: SidebarRow) -> El {
    let page = &s.pages[item.index];
    let dragged_page = s
        .workspace
        .entity_drag
        .as_ref()
        .filter(|drag| drag.active && drag.kind == crate::entity_drag::Kind::Page)
        .and_then(|drag| {
            s.pages
                .iter()
                .find(|page| page.id == drag.id && !page.archived)
        });
    let id = page.id.clone();
    let collapse_id = id.clone();
    let drag_id = id.clone();
    let zone_id = id.clone();
    let menu_id = id.clone();
    let selected = !management_open(s) && !s.overview.open && s.selected.as_ref() == Some(&id);
    let moving = dragged_page.is_some_and(|source| source.id == page.id);
    let allowed = !page.archived
        && dragged_page.is_some_and(|source| {
            source.id != page.id && !s.ancestors(&page.id).iter().any(|id| id == &source.id)
        });
    let before = allowed && super::entity_target(s, &format!("tree-before-{zone_id}"));
    let after = allowed && super::entity_target(s, &format!("tree-after-{zone_id}"));
    let inside = allowed && super::entity_target(s, &format!("tree-inside-{zone_id}"));
    let toggle = if item.has_children {
        super::icons::control(
            format!("fold-{id}"),
            if s.collapsed.contains(&id) {
                "Expand page"
            } else {
                "Collapse page"
            },
            if s.collapsed.contains(&id) {
                &g::CHEVRON_RIGHT
            } else {
                &g::CHEVRON_DOWN
            },
            p,
            move |s, _| {
                if !s.collapsed.remove(&collapse_id) {
                    s.collapsed.insert(collapse_id.clone());
                }
            },
        )
        .w(17.0)
        .px(0.0)
    } else {
        el().w(17.0)
    };
    row()
        .key(format!("page-row-{id}"))
        .h(34.0)
        .w_full()
        .pl(4.0 + item.depth.min(6) as f32 * 12.0)
        .pr(4.0)
        .center_y()
        .radius(6.0)
        .hover(p.ink.alpha(0.045))
        .hover_group()
        .fill(if selected || moving || before || after || inside {
            p.tint
        } else {
            p.sidebar
        })
        .opacity(if moving { 0.65 } else { 1.0 })
        .border(if inside { 1.0 } else { 0.0 }, p.accent)
        .child(toggle)
        .child(
            row()
                .key(format!("page-{id}"))
                .role("button")
                .label(page.display_title())
                .focusable(true)
                .h_full()
                .grow(1.0)
                .min_w(0.0)
                .gap(7.0)
                .center_y()
                .cursor(if moving {
                    rune::Cursor::Grabbing
                } else {
                    rune::Cursor::Grab
                })
                .on_drag(move |s: &mut State, d, tx| {
                    s.drag_entity(&drag_id, crate::entity_drag::Kind::Page, d, tx)
                })
                .on_press(move |s: &mut State, tx: &mut rune::Tx| {
                    if s.entity_click(&id) {
                        return;
                    }
                    s.select(&id);
                    tx.scroll_to_y("document-scroll", 0.0);
                    tx.instant();
                })
                .child(super::icons::page_icon(
                    page,
                    16.0,
                    if selected { p.accent } else { p.muted },
                    p,
                ))
                .child(
                    label(
                        page.display_title(),
                        12.0,
                        if selected { p.ink } else { p.muted },
                    )
                    .font(TextStyle::new(12., if selected { 600. } else { 400. }))
                    .key(format!("page-label-{zone_id}"))
                    .grow(1.0)
                    .min_w(0.0)
                    .truncate(),
                ),
        )
        .child(
            super::icons::control(
                format!("page-actions-{menu_id}"),
                "Page actions",
                &g::MORE,
                p,
                move |s, _| {
                    s.select(&menu_id);
                    s.panel = Panel::SidebarPage(menu_id.clone());
                },
            )
            .size(24.0, 26.0)
            .px(4.0)
            .group_opacity(0.35, 1.0)
            .disabled(s.workspace.busy || s.settings.busy),
        )
        .child(if before || after {
            el().key("page-drop-indicator")
                .absolute(0.0, if before { 0.0 } else { 32.0 })
                .w_full()
                .h(2.0)
                .radius(1.0)
                .fill(p.accent)
                .a11y_hidden()
        } else {
            el()
        })
        .child(
            col()
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .child(el().key(format!("tree-before-{zone_id}")).w_full().h(8.0))
                .child(
                    el().key(format!("tree-inside-{zone_id}"))
                        .w_full()
                        .grow(1.0),
                )
                .child(el().key(format!("tree-after-{zone_id}")).w_full().h(8.0)),
        )
}

pub(super) fn view(s: &State, p: Palette, height: f32) -> El {
    let has_extensions = s.versions_enabled();
    // Keep at least one notebook row accessible above the pinned extension pages.
    let compact = height < 710.0;
    let rows = s.sidebar_rows();
    let empty = rows.is_empty();
    let mut pages = col().key("sidebar-pages").w_full();
    if rows.len() > 64 {
        // Keep the entire small tree available to keyboard navigation. For a large
        // notebook only materialize the rows near the viewport.
        let rows = Rc::new(rows);
        let keys = Rc::clone(&rows);
        let selected = s
            .selected
            .as_ref()
            .filter(|_| !management_open(s) && !s.overview.open && s.search.text.trim().is_empty())
            .map(|id| format!("sidebar-slot-{id}"));
        pages = pages.child(
            col()
                .key("sidebar-virtual-pages")
                .w_full()
                .growth(rune::GrowthSpec::default())
                .reveal_selected(true)
                .virtual_selected_row(selected.as_deref())
                .virtual_rows(
                    rows.len(),
                    36.0,
                    move |s: &State, i| {
                        format!("sidebar-slot-{}", s.pages[keys[i].index].id).into()
                    },
                    move |s: &State, i| page_row(s, p, rows[i]),
                ),
        );
    } else {
        pages = pages.gap(2.).children(rows.into_iter().map(|item| {
            let id = &s.pages[item.index].id;
            let mut row = page_row(s, p, item);
            if s.selected.as_ref() == Some(id)
                && s.search.text.trim().is_empty()
                && !management_open(s)
                && !s.overview.open
            {
                let key = format!("page-row-{id}");
                row = row.child(
                    el().key("current-page-indicator")
                        .absolute(0., 9.)
                        .size(3., 16.)
                        .radius(1.5)
                        .fill(p.accent)
                        .a11y_hidden()
                        .on_mount_any(move |tx| {
                            tx.scroll_into_view_in("pages-scroll", key.clone());
                            tx.live_only();
                        }),
                );
            }
            row
        }));
    }
    pages = pages.child(
        el().key("tree-root")
            .w_full()
            .h(
                if s.workspace
                    .entity_drag
                    .as_ref()
                    .is_some_and(|d| d.active && d.kind == crate::entity_drag::Kind::Page)
                {
                    28.0
                } else {
                    6.0
                },
            )
            .fill(if super::entity_target(s, "tree-root") {
                p.tint
            } else {
                rune::Color::TRANSPARENT
            })
            .help("Drop here to move the page to the root"),
    );
    if empty {
        let message = if !s.search.text.trim().is_empty() {
            "No matching pages"
        } else {
            match s.filter {
                Filter::All => "No pages yet",
                Filter::Favorites => "No favorites yet",
                Filter::Archive => "No archived pages",
            }
        };
        pages = pages.child(
            label(message, 12., p.faint)
                .key("sidebar-empty")
                .padding(12.),
        );
    }
    col()
        .key("sidebar")
        .role("navigation")
        .label("Notebook navigation")
        .w(s.workspace.preferences.sidebar_width as f32)
        .h_full()
        .fill(p.sidebar)
        .border_sides([0.0, 1.0, 0.0, 0.0], p.line)
        .child(el().h(40.0).window_drag())
        .child(
            col()
                .px(16.0)
                .gap(if compact { 10. } else { 17. })
                .child(
                    row()
                        .gap(9.0)
                        .center_y()
                        .child(
                            el().size(32.0, 32.0)
                                .radius(9.0)
                                .fill(p.accent)
                                .center()
                                .child(
                                    rune::icon(&folio::icons::FOLIO, 28.0)
                                        .color(p.bg)
                                        .a11y_hidden(),
                                ),
                        )
                        .child(text("folio").font(TextStyle::new(22.0, 600.0)).color(p.ink))
                        .child(el().grow(1.0))
                        .child(
                            super::button("open-commands", "Pages and commands", p, |s, tx| {
                                s.open_palette(crate::command_palette::Mode::Commands);
                                tx.focus("palette-search", false);
                            })
                            .help("Pages and commands · ⌘K")
                            .px(2.)
                            .child(super::keycap("⌘K", p)),
                        ),
                )
                .child(
                    super::search_field(
                        "search",
                        "Search pages",
                        &s.search,
                        |s| &mut s.search,
                        |_, tx| tx.scroll_to_y("pages-scroll", 0.),
                        p,
                    )
                    .w_full(),
                )
                .child(navigation(s, p)),
        )
        .child(
            section_heading(
                "PAGES",
                super::button("new-page", "New page", p, |s, tx| {
                    s.create(false);
                    tx.focus("page-title", false);
                })
                .help("New page · ⌘N")
                .radius(7.)
                .fill(p.tint)
                .child(rune::icon(&g::PLUS, 17.).color(p.accent).a11y_hidden()),
                p,
                compact,
            )
            .key("notebook-header")
            .px(22.0)
            .py(if compact { 2.0 } else { 12.0 }),
        )
        .child(super::entity_scroll(
            col()
                .key("pages-scroll")
                .grow(1.0)
                .min_h(0.0)
                .px(10.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(pages),
            s,
            "pages-scroll",
        ))
        .children(has_extensions.then(|| extensions(s, p, compact)))
        .child(
            col()
                .padding(16.0)
                .pt(if compact { 4.0 } else { 16.0 })
                .pb(6.0)
                .gap(if compact { 2.0 } else { 6.0 })
                .children(update_button(s, p))
                .child(
                    sidebar_action("library", "Library", &glyph::LIBRARY, p, |s, _| {
                        s.open_library()
                    })
                    .fill(
                        if matches!(
                            s.panel,
                            Panel::Library | Panel::ModuleReview | Panel::ModuleConfirm
                        ) {
                            p.tint
                        } else {
                            p.sidebar
                        },
                    ),
                )
                .child(
                    sidebar_action("settings", "Settings", &g::SETTINGS, p, |s, _| {
                        s.open_settings()
                    })
                    .fill(if matches!(s.panel, Panel::Settings) {
                        p.tint
                    } else {
                        p.sidebar
                    }),
                )
                .child(
                    sidebar_action("sidebar-more", "More", &g::MORE, p, |s, _| {
                        s.panel = if matches!(s.panel, Panel::SidebarMore) {
                            Panel::Closed
                        } else {
                            Panel::SidebarMore
                        };
                    })
                    .press_on_down()
                    .w_full()
                    .h(34.0)
                    .justify_start()
                    .fill(if matches!(s.panel, Panel::SidebarMore) {
                        p.tint
                    } else {
                        p.sidebar
                    })
                    .child(el().grow(1.0))
                    .child(
                        rune::icon(&g::CHEVRON_DOWN, 14.0)
                            .color(p.faint)
                            .a11y_hidden(),
                    ),
                ),
        )
        .child(
            super::footer_row(p)
                .key("sidebar-footer")
                .px(16.0)
                .gap(5.0)
                .child(
                    rune::icon(&g::STATUS_DOT, 12.0)
                        .color(p.faint)
                        .a11y_hidden(),
                )
                .child(label("On this device", 11.0, p.faint).min_w(0.0).truncate()),
        )
}
