use super::{Palette, action, icons, label, panels::icon_item};
use crate::{
    command_palette::{Action, Form, Mode},
    state::{Panel, State},
};
use folio::icons::controls as g;
use rune::{El, Key, ScrollSpec, TextStyle, col, el, row, text_input};

pub(super) fn dialog(title: &str, p: Palette, body: El) -> El {
    el().key("workspace-overlay")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(rune::Color::BLACK.alpha(0.28))
        .center()
        .modal_tx(true, |s: &mut State, _| {
            if !s.workspace.busy && !s.settings.busy {
                if matches!(s.panel, Panel::ModuleReview | Panel::ModuleConfirm) {
                    s.close_module_dialog();
                } else if matches!(s.panel, Panel::Security) {
                    s.cancel_security();
                } else {
                    s.panel = Panel::Closed;
                }
            }
        })
        .child(
            col()
                .w(560.0)
                .padding(18.0)
                .gap(12.0)
                .radius(10.0)
                .fill(p.bg)
                .border(1.0, p.line)
                .shadow(8.0, 35.0, rune::Color::BLACK.alpha(0.2))
                .child(
                    row()
                        .center_y()
                        .child(
                            label(title, 17.0, p.ink)
                                .role("heading")
                                .level(2)
                                .label(title),
                        )
                        .child(el().grow(1.0))
                        .child(icons::control(
                            "close-workspace",
                            "Close",
                            &g::CLOSE,
                            p,
                            |s, _| {
                                if s.settings.busy || s.workspace.busy {
                                    return;
                                }
                                if matches!(s.panel, Panel::ModuleReview | Panel::ModuleConfirm) {
                                    s.close_module_dialog();
                                } else if matches!(s.panel, Panel::Security) {
                                    s.cancel_security();
                                } else {
                                    s.panel = Panel::Closed;
                                }
                            },
                        )),
                )
                .child(body),
        )
}
pub(super) fn menu(s: &State, p: Palette) -> El {
    let body = col().gap(5.0)
        .child(icon_item("workspace-backup", "Back up the entire notebook…", &g::EXPORT, p, |s, tx| s.backup_dialog(tx)))
        .child(icon_item("workspace-restore", "Restore a backup…", &g::UNDO, p, |s, tx| s.restore_dialog(tx)))
        .child(icon_item("workspace-history", "Page history", &g::CLOCK, p, |s, _| s.open_history()))
        .child(icon_item("workspace-attach", "Add an image or document…", &g::COVER, p, |s, tx| s.attachment_dialog(tx)))
        .child(icon_item("workspace-commands", "Open commands · ⌘K", &g::SEARCH, p, |s, tx| { s.open_palette(Mode::Commands); tx.focus("palette-search", false); }))
        .child(label(if s.demo { "Demo mode keeps notes in memory." } else { "Automatic backups run at startup and after an edited session. The latest 14 are kept beside the database." }, 11.0, p.faint).w_full().wrap());
    dialog("Your notebook", p, body)
}
pub(super) fn history(s: &State, p: Palette) -> El {
    let mut rows = col().gap(6.0);
    for version in &s.workspace.versions {
        let id = version.id.clone();
        let date = chrono::DateTime::from_timestamp(version.created_at, 0)
            .map_or_else(String::new, |d| d.format("%Y-%m-%d %H:%M UTC").to_string());
        rows = rows.child(
            row()
                .gap(10.0)
                .center_y()
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(3.0)
                        .child(label(&version.page.title, 12.0, p.ink).truncate())
                        .child(label(
                            format!("{date} · {} blocks", version.page.blocks.len()),
                            10.0,
                            p.faint,
                        )),
                )
                .child(action(
                    format!("restore-version-{id}"),
                    "Restore",
                    p,
                    move |s, _| {
                        s.workspace.busy = true;
                        s.restore_version(&id);
                    },
                )),
        );
    }
    if s.workspace.versions.is_empty() {
        rows = rows.child(label("No earlier versions saved.", 12.0, p.faint));
    }
    dialog("Page history", p, col().gap(12.0)
        .child(label("Edits preserve one previous version per minute, up to 50 versions. Restoring also keeps the current state.", 11.0, p.muted).w_full().wrap())
        .child(col().h(280.0).min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).child(rows))
        .child(icons::action("checkpoint", "Create a restore point", &g::PLUS, p, |s, _| s.checkpoint())))
}
pub(super) fn restore(s: &State, p: Palette) -> El {
    let Some(bundle) = &s.workspace.preview else {
        return el();
    };
    dialog("Restore this notebook", p, col().gap(12.0)
        .child(label(format!("{} pages · {} files · {} page versions · {} modules", bundle.pages.len(), bundle.assets.len(), bundle.history.len(), bundle.modules.records.len()), 14.0, p.ink))
        .child(label("The current notebook will be replaced. A complete backup of its state will be created before restoring.", 12.0, p.muted).w_full().wrap())
        .child(row().gap(8.0).child(el().grow(1.0)).child(action("cancel-restore", "Cancel", p, |s, _| { s.workspace.preview = None; s.panel = Panel::Closed; }))
            .child(action("confirm-restore", "Restore notebook", p, |s, _| s.confirm_restore()).fill(p.tint))))
}
pub(super) fn busy(p: Palette) -> El {
    el().key("workspace-busy")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(rune::Color::BLACK.alpha(0.15))
        .center()
        .modal(false, |_: &mut State| {})
        .child(
            label("Processing notebook…", 14.0, p.ink)
                .padding(22.0)
                .radius(8.0)
                .fill(p.bg),
        )
}
fn palette_icon(action: &Action) -> &'static rune::Icon {
    match action {
        Action::Command("new") => &g::PLUS,
        Action::Command("overview") => &folio::icons::DASHBOARD,
        Action::Command("base" | "embed") | Action::Base(_) => &folio::icons::DATABASE,
        Action::Command("templates") | Action::View(_) => &g::TEMPLATES,
        Action::Command("theme") => &g::SUN,
        Action::Command("backup") => &g::EXPORT,
        Action::Command("restore") => &g::UNDO,
        Action::Command("history") => &g::CLOCK,
        Action::Command("file") => &g::COVER,
        Action::Block(..) | Action::Relation(_) | Action::Command("block-link") => {
            &g::ARROW_UP_RIGHT
        }
        Action::Page(_) | Action::Command(_) => &folio::icons::PAGE,
    }
}

pub(super) fn palette(s: &State, form: &Form, p: Palette) -> El {
    let title = match &form.mode {
        Mode::Commands => "Pages and commands",
        Mode::Mention { .. } => "Mention a page",
        Mode::BlockLink { .. } => "Link a block",
        Mode::Embed { .. } => "Insert a database view",
        Mode::Relation { .. } => "Link records",
    };
    let items = s.palette_items();
    let mut rows = col().gap(2.);
    if items.is_empty() {
        rows = rows.child(
            col()
                .key("palette-empty")
                .w_full()
                .h(282.)
                .gap(8.)
                .center()
                .child(rune::icon(&g::SEARCH, 26.).color(p.faint).a11y_hidden())
                .child(label("No matches", 15., p.ink))
                .child(label("Try another name or a shorter search.", 12., p.muted)),
        );
    }
    let fold = rune_kit::search::Fold::for_language("fr");
    let query = form.query.text.trim();
    for (index, item) in items.into_iter().enumerate() {
        let action = item.action;
        let selected = index == form.selected;
        let glyph = palette_icon(&action);
        let mut title = label(&item.title, 13., if selected { p.ink } else { p.muted })
            .w_full()
            .truncate();
        if !query.is_empty() {
            title = title.text_highlights(
                fold.find(&item.title, query)
                    .into_iter()
                    .map(|range| rune::TextHighlight::new(range, p.accent.alpha(0.22))),
            );
        }
        let mut info = col().grow(1.).min_w(0.).gap(2.).child(title);
        if !matches!(action, Action::Command(_)) && !item.detail.is_empty() {
            info = info.child(label(item.detail, 11., p.faint).w_full().truncate());
        }
        let shortcut = matches!(action, Action::Command("new"));
        rows = rows.child(
            row()
                .key(format!("palette-item-{}", item.key))
                .role("button")
                .label(&item.title)
                .focusable(true)
                .h(41.)
                .px(10.)
                .gap(11.)
                .center_y()
                .radius(7.)
                .fill(if selected { p.tint } else { p.bg })
                .hover(p.ink.alpha(0.055))
                .on_press(move |s: &mut State, tx: &mut rune::Tx| {
                    s.palette_choose(action.clone(), tx)
                })
                .child(
                    rune::icon(glyph, 17.)
                        .color(if selected { p.accent } else { p.muted })
                        .a11y_hidden(),
                )
                .child(info)
                .children(shortcut.then(|| super::keycap("⌘N", p)))
                .children(selected.then(|| label("↵", 16., p.accent).a11y_hidden())),
        );
    }
    dialog(
        title,
        p,
        col()
            .gap(10.0)
            .child(
                row()
                    .w_full()
                    .h(39.)
                    .px(10.)
                    .center_y()
                    .gap(8.)
                    .fill(p.sidebar)
                    .border(1., p.line)
                    .radius(7.)
                    .focus_within_ring(1.5, 0., p.accent)
                    .child(rune::icon(&g::SEARCH, 17.).color(p.muted).a11y_hidden())
                    .child(
                        text_input(&form.query, TextStyle::new(14., 400.))
                            .key("palette-search")
                            .label("Search pages or commands")
                            .single_line()
                            .grow(1.)
                            .min_w(0.)
                            .color(p.ink)
                            .caret(p.accent, p.text_selection())
                            .placeholder(
                                if matches!(form.mode, Mode::Commands) {
                                    "Search pages or commands…"
                                } else {
                                    "Search…"
                                },
                                p.faint,
                            )
                            .on_edit(|s: &mut State| s.palette_edit())
                            .on_input_change(|_: &mut State, tx| {
                                tx.scroll_to_y("palette-results", 0.)
                            })
                            .on_input_key(|s: &mut State, event, tx| match event.key {
                                Key::Up | Key::Down => {
                                    let items = s.palette_items();
                                    if let Panel::Palette(form) = &mut s.panel {
                                        let n = items.len().max(1);
                                        form.selected = if event.key == Key::Down {
                                            (form.selected + 1) % n
                                        } else {
                                            (form.selected + n - 1) % n
                                        };
                                        if let Some(item) = items.get(form.selected) {
                                            tx.scroll_into_view(format!(
                                                "palette-item-{}",
                                                item.key
                                            ));
                                        }
                                    }
                                    true
                                }
                                Key::Enter => {
                                    let items = s.palette_items();
                                    if let Panel::Palette(form) = &s.panel
                                        && let Some(item) = items.get(form.selected)
                                    {
                                        s.palette_choose(item.action.clone(), tx);
                                    }
                                    true
                                }
                                Key::Escape => {
                                    s.panel = Panel::Closed;
                                    s.focus_active(tx);
                                    true
                                }
                                _ => false,
                            }),
                    ),
            )
            .child(
                col()
                    .key("palette-results")
                    .h(300.0)
                    .min_h(0.0)
                    .scroll(ScrollSpec {
                        stick_bottom: false,
                    })
                    .child(rows),
            )
            .child(
                row()
                    .gap(6.)
                    .pt(9.)
                    .center_y()
                    .border_sides([1., 0., 0., 0.], p.line)
                    .child(super::keycap("↑ ↓", p))
                    .child(label("Choose", 11., p.muted))
                    .child(el().w(6.))
                    .child(super::keycap("Enter", p))
                    .child(label("Open", 11., p.muted))
                    .child(el().grow(1.))
                    .child(super::keycap("Esc", p))
                    .child(label("Close", 11., p.muted)),
            ),
    )
}
