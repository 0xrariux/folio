use super::{Palette, action, button, label, management as layout};
use crate::{
    state::State,
    versions::{
        Change, Inventory, Item, Tab, Usage, Versions,
        github::{Kind, Remote, Status, revision},
        prompt,
    },
};
use folio::icons;
use rune::{El, TextStyle, col, row};
use rune_kit::{Kit, Loader, PaletteSeed};
use std::collections::{BTreeMap, BTreeSet};

fn hint(value: impl Into<String>, p: Palette) -> El {
    label(value, 12., p.muted).w_full().wrap()
}

fn activity_button(key: &str, title: &str, busy: bool, p: Palette, run: fn(&mut State)) -> El {
    button(key, title, p, move |s, _| run(s))
        .min_w(106.)
        .gap(6.)
        .children(busy.then(|| {
            let kit = Kit::from_palette(PaletteSeed {
                bg: p.bg,
                fg: p.ink,
                accent: p.accent,
            });
            Loader::new()
                .size(15.)
                .color(p.accent)
                .period(0.7)
                .build(&kit)
                .key(format!("{key}-loader"))
                .label(title)
        }))
        .child(label(title, 12., if busy { p.ink } else { p.muted }))
}

fn short(value: &str) -> &str {
    if value.is_empty() {
        "Unknown"
    } else if revision(value) && value.len() > 12 {
        &value[..12]
    } else {
        value
    }
}

fn decision(id: &str, title: &str, tab: Tab, s: &State, p: Palette) -> El {
    let key = match tab {
        Tab::Tracking => "track",
        Tab::Ignored => "ignore",
        Tab::Suggestions => "reset",
    };
    let id = id.to_owned();
    action(format!("versions-{key}-{id}"), title, p, move |s, _| {
        s.review_versions(std::slice::from_ref(&id), tab);
    })
    .disabled(!s.versions_ready())
}

fn copy_prompt(key: String, text: String, p: Palette) -> El {
    action(key, "Copy prompt", p, move |s, tx| {
        tx.copy(text.clone());
        s.export_message = Some("Update prompt copied.".into());
    })
    .fill(p.tint)
}

fn by_project(v: &Versions, p: Palette) -> El {
    let mut groups = BTreeMap::new();
    for change in v.changes() {
        groups
            .entry(&change.usage.project)
            .or_insert_with(Vec::new)
            .push(change);
    }
    let mut body = col().w_full().min_w(0.).gap(14.)
        .child(hint("Review proposed updates by project. Each prompt includes only the differences listed for that project.", p));
    for (index, (project, changes)) in groups.into_iter().enumerate() {
        let mut card = layout::surface(p)
            .key(format!("versions-group-{index}"))
            .gap(10.)
            .child(
                row()
                    .w_full()
                    .gap(10.)
                    .center_y()
                    .child(
                        label(project, 16., p.ink)
                            .font(TextStyle::new(16., 600.))
                            .grow(1.)
                            .min_w(0.)
                            .wrap(),
                    )
                    .child(copy_prompt(
                        format!("versions-group-prompt-{index}"),
                        prompt(changes.iter().copied()),
                        p,
                    )),
            );
        for Change {
            name,
            usage,
            remote,
            ..
        } in changes
        {
            let local = short(usage.local(Some(remote)));
            let target = short(&remote.value);
            card = card.child(hint(
                format!(
                    "{name}   {local}  →  {target}    ·    {}    ·    {}",
                    usage.detail, usage.source.slug
                ),
                p,
            ));
        }
        body = body.child(card);
    }
    body
}

// A dependency is selected once, independently of the projects that use it.
// Keep the full set of named usages for the separate Changes by project view.
fn tracking_rows<'a>(item: &'a Item, project: bool, v: &Versions) -> Vec<&'a Usage> {
    if project {
        return item.uses.iter().collect();
    }
    let mut versions = BTreeMap::new();
    for usage in &item.uses {
        let remote = v.results.get(&usage.source).and_then(|r| r.as_ref().ok());
        let local = usage.local(remote);
        let version = semver::Version::parse(local.trim_start_matches('v')).ok();
        let key = (&usage.source, std::cmp::Reverse(version), local);
        if usage.detail == "Local checkout" {
            versions.insert(key, usage);
        } else {
            versions.entry(key).or_insert(usage);
        }
    }
    versions.into_values().collect()
}

fn comparison_prompt(name: &str, project: bool, usage: &Usage, remote: &Remote) -> String {
    // A shared version may come from several repositories. Avoid targeting the
    // first one arbitrarily when copying from the dependency summary.
    let summary;
    let usage = if project {
        usage
    } else {
        summary = Usage {
            source: usage.source.clone(),
            project: name.into(),
            detail: if usage.detail == "Local checkout" {
                usage.detail.clone()
            } else {
                usage.source.slug.clone()
            },
            version: usage.version.clone(),
            revision: usage.revision.clone(),
        };
        &summary
    };
    prompt(std::iter::once(Change {
        name,
        usage,
        remote,
        project,
    }))
}

fn comparison(
    key: String,
    name: &str,
    project: bool,
    usage: &Usage,
    v: &Versions,
    p: Palette,
) -> El {
    let result = v.results.get(&usage.source);
    let remote = result.and_then(|r| r.as_ref().ok());
    let local = usage.local(remote);
    let mut details = col().min_w(0.).grow(1.).gap(5.);
    if project {
        details = details
            .child(
                label(&usage.project, 13., p.ink)
                    .font(TextStyle::new(13., 550.))
                    .w_full()
                    .wrap(),
            )
            .child(hint(&usage.detail, p));
    } else if usage.detail == "Local checkout" {
        details = details.child(hint(&usage.detail, p));
    }
    let mut versions = row()
        .min_w(0.)
        .gap(6.)
        .center_y()
        .flex_wrap()
        .child(label(format!("Local  {}", short(local)), 12., p.ink).help(local));
    let mut controls = row().min_w(0.).flex_wrap().gap(6.).center_y();
    match result {
        Some(Ok(remote)) => {
            let status = usage.status(remote);
            let title = match status {
                Status::Current => "Up to date",
                Status::Update => "Update available",
                Status::Ahead => "Ahead locally",
                Status::Different => "Different commit",
                Status::Unknown => "Cannot compare",
            };
            let kind = match remote.kind {
                Kind::Commit => "Commit",
                Kind::Release => "Release",
                Kind::Tag => "Tag",
            };
            let url = remote.url(&usage.source);
            let value = format!("{kind}  {} ↗", short(&remote.value));
            versions = versions.child(
                action(format!("{key}-source"), &value, p, move |s, tx| {
                    if let Err(e) = tx.open_url(&url) {
                        s.library.versions.error = Some(e.to_string());
                    }
                })
                .help(&remote.value)
                .border(1., p.line),
            );
            controls = controls.child(layout::badge(title, status.actionable(), p));
            if status.actionable() {
                let text = comparison_prompt(name, project, usage, remote);
                controls = controls.child(copy_prompt(format!("{key}-prompt"), text, p));
            }
        }
        Some(Err(message)) => {
            details = details.child(hint(message, p).role("alert"));
            controls = controls.child(layout::badge("Check failed", false, p));
        }
        None => {
            controls = controls.child(layout::badge(
                if v.check.is_busy() {
                    "Checking…"
                } else {
                    "Not checked"
                },
                false,
                p,
            ));
        }
    }
    let line = row()
        .key(key)
        .w_full()
        .min_w(0.)
        .pt(12.)
        .gap(12.)
        .center_y()
        .flex_wrap()
        .border_sides([1., 0., 0., 0.], p.line);
    if project {
        line.child(details.w(155.)).child(versions).child(controls)
    } else {
        line.child(versions).child(details).child(controls)
    }
}

fn item_card(id: &str, item: &Item, s: &State, p: Palette) -> El {
    let v = &s.library.versions;
    let project = id.starts_with("project:");
    let mut heading = row()
        .w_full()
        .min_w(0.)
        .center_y()
        .gap(8.)
        .flex_wrap()
        .child(
            label(&item.name, 16., p.ink)
                .font(TextStyle::new(16., 600.))
                .role("heading")
                .level(2)
                .wrap(),
        )
        .child(layout::badge(
            if project { "Project" } else { "Dependency" },
            false,
            p,
        ))
        .child(rune::el().grow(1.));
    if v.tab == Tab::Suggestions {
        heading = heading.child(decision(id, "Track", Tab::Tracking, s, p).fill(p.tint));
        heading = heading.child(decision(id, "Ignore", Tab::Ignored, s, p));
    } else {
        heading = heading.child(decision(
            id,
            if v.tab == Tab::Ignored {
                "Restore suggestion"
            } else {
                "Stop tracking"
            },
            Tab::Suggestions,
            s,
            p,
        ));
    }
    let mut card = layout::surface(p)
        .key(format!("versions-item-{id}"))
        .gap(10.)
        .child(heading);
    if v.tab == Tab::Tracking {
        let mut previous = None;
        for (index, usage) in tracking_rows(item, project, v).into_iter().enumerate() {
            if previous != Some(&usage.source) {
                card = card.child(hint(format!("github.com/{}", usage.source.slug), p));
                previous = Some(&usage.source);
            }
            card = card.child(comparison(
                format!("versions-{id}-{index}"),
                &item.name,
                project,
                usage,
                v,
                p,
            ));
        }
    } else {
        let slugs = item
            .uses
            .iter()
            .map(|u| u.source.slug.as_str())
            .collect::<BTreeSet<_>>();
        let places = item
            .uses
            .iter()
            .map(|u| {
                let location = if project { &u.detail } else { &u.project };
                format!("{location}  {}", short(u.local(None)))
            })
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>()
            .join("   ·   ");
        card = card
            .child(hint(
                format!(
                    "GitHub  {}",
                    slugs.into_iter().collect::<Vec<_>>().join("   ·   ")
                ),
                p,
            ))
            .child(hint(places, p).max_lines(3));
    }
    card
}

fn listing(s: &State, inventory: &Inventory, p: Palette) -> El {
    let v = &s.library.versions;
    let changes = v.changes().count();
    let grouped = v.by_project && changes > 0;
    let mut tabs = row().w_full().gap(6.).flex_wrap();
    let mut count = 0;
    for (tab, key, title) in [
        (Tab::Suggestions, "suggestions", "Suggestions"),
        (Tab::Tracking, "tracking", "Tracking"),
        (Tab::Ignored, "ignored", "Ignored"),
    ] {
        let n = inventory
            .items
            .keys()
            .chain(v.missing())
            .filter(|id| v.watch.tab(id) == tab)
            .count();
        if tab == v.tab {
            count = n;
        }
        tabs = tabs.child(
            action(
                format!("versions-tab-{key}"),
                &format!("{title}  {n}"),
                p,
                move |s, tx| {
                    s.library.versions.tab = tab;
                    s.library.versions.by_project = false;
                    tx.scroll_to_y("versions-page-scroll", 0.);
                    tx.instant();
                },
            )
            .checked(!grouped && v.tab == tab)
            .h(34.)
            .fill(if !grouped && v.tab == tab {
                p.tint
            } else {
                p.bg
            }),
        );
    }
    if changes > 0 {
        tabs = tabs.child(
            action(
                "versions-tab-changes",
                &format!("Changes by project  {changes}"),
                p,
                |s, tx| {
                    s.library.versions.by_project = true;
                    tx.scroll_to_y("versions-page-scroll", 0.);
                    tx.instant();
                },
            )
            .checked(grouped)
            .h(34.)
            .fill(if grouped { p.tint } else { p.bg }),
        );
    }
    let mut body = col().w_full().min_w(0.).gap(14.).child(tabs);
    if grouped {
        return body.child(by_project(v, p));
    }
    if count == 0 {
        return body.child(layout::surface(p).child(hint(
            match v.tab {
                Tab::Suggestions => {
                    "No new suggestions. Scan again after adding or updating repositories."
                }
                Tab::Ignored => "You haven’t ignored any suggestions.",
                Tab::Tracking => {
                    "Track projects or dependencies from Suggestions, then check GitHub."
                }
            },
            p,
        )));
    }

    let mut items = inventory
        .items
        .iter()
        .filter(|(id, _)| v.watch.tab(id) == v.tab)
        .collect::<Vec<_>>();
    let suggestions = &v.profile.suggestions;
    items.sort_by_key(|(id, _)| {
        suggestions
            .iter()
            .position(|pick| pick == *id)
            .unwrap_or(suggestions.len())
    });
    if v.tab == Tab::Suggestions {
        let picks: Vec<_> = items
            .iter()
            .take_while(|(id, _)| suggestions.contains(*id))
            .collect();
        if picks.len() > 1 {
            let names = picks
                .iter()
                .map(|(_, item)| item.name.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            let ids = picks
                .iter()
                .map(|(id, _)| (*id).clone())
                .collect::<Vec<_>>();
            body = body.child(
                row()
                    .w_full()
                    .min_w(0.)
                    .gap(10.)
                    .padding(14.)
                    .radius(10.)
                    .center_y()
                    .fill(p.tint)
                    .child(
                        col()
                            .grow(1.)
                            .min_w(0.)
                            .gap(5.)
                            .child(
                                label("Suggested watchlist", 13., p.ink)
                                    .font(TextStyle::new(13., 600.)),
                            )
                            .child(hint(names, p)),
                    )
                    .child(
                        action(
                            "versions-track-picks",
                            &format!("Track these {}", ids.len()),
                            p,
                            move |s, _| {
                                s.review_versions(&ids, Tab::Tracking);
                            },
                        )
                        .disabled(!s.versions_ready())
                        .fill(p.bg),
                    ),
            );
        }
    }
    for id in v.missing().filter(|id| v.watch.tab(id) == v.tab) {
        body = body.child(
            layout::surface(p)
                .child(hint(format!("{id} was missing from the last scan."), p))
                .child(decision(id, "Forget selection", Tab::Suggestions, s, p)),
        );
    }
    for (id, item) in items {
        body = body.child(item_card(id, item, s, p));
    }
    body
}

pub(super) fn view(s: &State, p: Palette) -> El {
    let v = &s.library.versions;
    let blocked = !s.versions_ready();
    let header = layout::header(
        "Versions",
        "Projects and dependencies",
        &icons::LAYERS,
        row()
            .gap(8.)
            .center_y()
            .child(
                activity_button(
                    "versions-check",
                    if v.check.is_busy() {
                        "Checking…"
                    } else {
                        "Check GitHub"
                    },
                    v.check.is_busy(),
                    p,
                    State::check_versions,
                )
                .fill(p.tint)
                .h(34.)
                .disabled(blocked || v.sources().is_empty()),
            )
            .child(
                action("versions-close", "Library", p, |s, _| s.open_library())
                    .h(34.)
                    .border(1., p.line),
            ),
        p,
    );
    let folder = v.watch.folder().display().to_string();
    let mut content = col().gap(16.).child(
        row()
            .w_full()
            .min_w(0.)
            .gap(6.)
            .center_y()
            .flex_wrap()
            .child(rune::icon(&icons::FOLDER, 16.).color(p.muted).a11y_hidden())
            .child(
                label(&folder, 13., p.ink)
                    .grow(1.)
                    .min_w(0.)
                    .truncate()
                    .help(&folder),
            )
            .child(
                action("versions-folder", "Choose folder…", p, |s, tx| {
                    s.choose_repositories(tx)
                })
                .disabled(blocked),
            )
            .child(
                activity_button(
                    "versions-scan",
                    if v.scan.is_busy() {
                        "Scanning…"
                    } else {
                        "Scan again"
                    },
                    v.show_scan_icon(),
                    p,
                    State::scan_versions,
                )
                .border(1., p.line)
                .disabled(blocked),
            ),
    );
    if let Some(message) = s.library.error.as_ref().or(v.error.as_ref()) {
        content = content.child(hint(message, p).role("alert"));
    }
    if let Some(inv) = &v.inventory {
        let status = if let Some(time) = &v.checked {
            let failures = v.results.values().filter(|r| r.is_err()).count();
            format!(
                "{} differences to review  ·  {failures} checks failed  ·  Last check {time}",
                v.changes().count()
            )
        } else {
            "Only tracked sources are checked on GitHub.".to_owned()
        };
        content = content.child(hint(
            format!("{} local projects scanned  ·  {status}", inv.repositories),
            p,
        ));
        if !inv.warnings.is_empty() {
            content = content.child(
                hint(
                    format!(
                        "{} scan warnings  ·  {}",
                        inv.warnings.len(),
                        inv.warnings[0]
                    ),
                    p,
                )
                .role("alert"),
            );
        }
        content = content.child(listing(s, inv, p));
    }
    layout::page("versions-page", header, content, p)
}
