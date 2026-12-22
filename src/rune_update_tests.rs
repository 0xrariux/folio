use crate::{
    command_palette::Mode,
    editor::EditorBlock,
    state::{Panel, Pending, State},
    worker::Event,
};
use folio::{
    collection::{Collection, Sort, View},
    document::{Kind, NoteBlock},
    fields::CellValue,
    model::Page,
};
use rune::{Env, Key, KeyEvent, Mods, Runtime, TextEdit};
use std::time::Instant;

fn base(count: usize) -> State {
    let mut s = State::demo();
    let mut base = Page::new(None);
    base.id = "large-base".into();
    base.title = "Grande base".into();
    base.wide = true;
    base.collection = Some(Collection {
        view: View::Table,
        sort: Sort::Title,
        ..Collection::default()
    });
    s.pages = vec![base];
    for index in 0..count {
        let mut page = Page::new(Some("large-base".into()));
        page.id = format!("record-{index:05}");
        page.title = format!("Fiche {index:05}");
        s.pages.push(page);
    }
    s.selected = None;
    s.select("large-base");
    s.collapsed.insert("large-base".into());
    s
}
fn app(s: State) -> Runtime<State> {
    let mut rt = Runtime::new(s, crate::ui::view, (1200.0, 820.0), Env::new(false, 1.0));
    rt.on_key = Some(crate::on_key);
    rt.frame(0.0);
    rt
}
fn reveal(rt: &mut Runtime<State>, key: &str) {
    rt.update(|_, tx| tx.scroll_into_view(key));
    for _ in 0..40 {
        rt.frame(1.0 / 60.0);
    }
}
fn tap(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("Missing {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.0);
}
fn mounted(rt: &Runtime<State>) -> usize {
    rt.elements()
        .iter()
        .filter(|el| {
            el.key
                .as_deref()
                .is_some_and(|k| k.starts_with("table-row-"))
        })
        .count()
}

#[test]
fn menu_triggers_open_on_mouse_down_once_and_keep_keyboard_activation() {
    for (key, expected) in [
        ("page-menu", Panel::Page),
        ("sidebar-more", Panel::SidebarMore),
        ("customize-navigation", Panel::SidebarNavigation),
    ] {
        let mut rt = app(State::demo());
        reveal(&mut rt, key);
        let (x, y) = rt.find(key).unwrap();
        rt.pointer_down(x, y);
        rt.frame(0.);
        assert_eq!(
            std::mem::discriminant(&rt.state.panel),
            std::mem::discriminant(&expected),
            "{key} did not open on mouse down"
        );
        rt.pointer_up(x, y);
        rt.frame(0.);
        assert_eq!(
            std::mem::discriminant(&rt.state.panel),
            std::mem::discriminant(&expected),
            "{key} activated again on release"
        );
        rt.key(Key::Escape.into());
        rt.frame(0.);
        assert!(matches!(rt.state.panel, Panel::Closed));
        rt.update(|_, tx| tx.focus(key, false));
        rt.frame(0.);
        rt.key(Key::Text(" ".into()).into());
        rt.frame(0.);
        assert_eq!(
            std::mem::discriminant(&rt.state.panel),
            std::mem::discriminant(&expected),
            "{key} lost keyboard activation"
        );
    }
}

#[test]
fn sidebar_hides_collapsed_descendants_and_keeps_orphans_and_cycles_reachable() {
    let mut s = base(5);
    s.pages[1].parent_id = Some("missing".into());
    s.pages[2].parent_id = Some(s.pages[3].id.clone());
    s.pages[3].parent_id = Some(s.pages[2].id.clone());
    s.pages[5].parent_id = Some(s.pages[4].id.clone());
    let tree = |s: &State| {
        s.sidebar_rows()
            .into_iter()
            .map(|r| (r.index, r.depth, r.has_children))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        tree(&s),
        [(0, 0, true), (1, 0, false), (2, 0, true), (3, 1, true)]
    );
    s.collapsed.clear();
    assert_eq!(
        tree(&s),
        [
            (0, 0, true),
            (4, 1, true),
            (5, 2, false),
            (1, 0, false),
            (2, 0, true),
            (3, 1, true)
        ]
    );
    s.pages[4].archived = true;
    assert!(tree(&s).contains(&(5, 0, false)));
}

#[test]
fn page_filter_and_commands_are_independent_and_recover_from_empty_search() {
    let mut rt = app(State::demo());
    tap(&mut rt, "search");
    rt.key(Key::Text("missing-page-xyz".into()).into());
    rt.frame(0.);
    assert!(rt.find("sidebar-empty").is_some());
    tap(&mut rt, "clear-search");
    assert!(rt.state.search.text.is_empty());
    assert!(rt.find("page-demo-home").is_some());
    rt.key(Key::Text("Meeting".into()).into());
    rt.frame(0.);
    assert_eq!(rt.state.search.text, "Meeting");
    tap(&mut rt, "open-commands");
    rt.key(Key::Text("no such command xyz".into()).into());
    rt.frame(0.);
    assert!(rt.find("palette-empty").is_some());
    rt.key(Key::Escape.into());
    rt.frame(0.);
    assert_eq!(rt.state.search.text, "Meeting");
    tap(&mut rt, "search");
    rt.key(Key::Escape.into());
    rt.frame(0.);
    assert!(rt.state.search.text.is_empty());
    tap(&mut rt, "open-dashboard");
    tap(&mut rt, "overview-search");
    rt.key(Key::Text("missing-note-xyz".into()).into());
    rt.frame(0.);
    assert!(rt.find("overview-empty").is_some());
    assert!(rt.find("overview-results").is_none());
    tap(&mut rt, "overview-show-all");
    assert!(rt.find("overview-results").is_some());
    assert!(rt.state.overview.search.text.is_empty());
}

#[test]
fn database_controls_remain_reachable_with_either_sidebar_width() {
    for sidebar in [180, 248, 360] {
        let mut s = base(3);
        s.workspace.preferences.sidebar_width = sidebar;
        s.collection_view(View::Board);
        let mut rt = Runtime::new(s, crate::ui::view, (920., 620.), Env::new(false, 1.));
        rt.frame(0.);
        for key in [
            "open-commands",
            "search",
            "new-page",
            "view-table",
            "view-board",
            "view-calendar",
            "view-dashboard",
            "collection-views",
            "collection-search",
            "collection-filter",
            "collection-sort",
            "collection-columns",
            "new-record",
        ] {
            let ([x, y, w, h], _) = rt.presented(key).unwrap_or_else(|| panic!("missing {key}"));
            let (left, right) = if matches!(key, "open-commands" | "search" | "new-page") {
                (0., sidebar as f32)
            } else {
                (sidebar as f32 + 4., 920.)
            };
            assert!(
                x >= left && x + w <= right + 0.5 && y + h < 581. && w >= 22.,
                "{key} at {x},{y} {w}×{h} with sidebar {sidebar}"
            );
        }
        let ([x, y, w, h], _) = rt.presented("column-Done").unwrap();
        if sidebar <= 248 {
            assert!(
                x + w <= 886. && y + h <= 581.,
                "clipped column {x},{y} {w}×{h}"
            );
        }
        tap(&mut rt, "view-table");
        assert!(rt.find("collection-table").is_some());
    }
}

#[test]
fn dashboard_makes_distant_records_reachable_without_building_all_rows() {
    let mut s = base(1_000);
    s.collection_view(View::Dashboard);
    let mut rt = app(s);
    assert!(rt.find("dashboard-row-record-00999").is_none());
    reveal(&mut rt, "dashboard-details-frame");
    reveal(&mut rt, "dashboard-slot-record-00999");
    let ([_, y, _, h], _) = rt.presented("record-record-00999").unwrap();
    let ([_, top, _, height], _) = rt.presented("dashboard-details").unwrap();
    assert!(y >= top && y + h <= top + height);
    tap(&mut rt, "record-record-00999");
    assert_eq!(rt.state.selected.as_deref(), Some("record-00999"));
}

#[test]
fn distant_board_cards_can_be_moved_between_columns() {
    use folio::collection::Status;
    let mut s = base(1_000);
    s.collection_view(View::Board);
    for page in s.pages.iter_mut().skip(1).step_by(2) {
        page.properties.tags = vec!["Design".into()];
        page.properties.due = Some("2026-11-15".into());
    }
    let mut rt = app(s);
    assert!(rt.find("board-forward-record-00999").is_none());
    reveal(&mut rt, "card-record-00999");
    tap(&mut rt, "board-forward-record-00999");
    assert_eq!(
        rt.state.pages.last().unwrap().properties.status,
        Status::InProgress
    );
    tap(&mut rt, "board-back-record-00999");
    assert_eq!(
        rt.state.pages.last().unwrap().properties.status,
        Status::Todo
    );
}

#[test]
fn sidebar_follows_the_current_page_in_compact_windows_and_large_notebooks() {
    for count in [10, 1_000] {
        let mut s = base(count);
        s.collapsed.clear();
        let mut rt = Runtime::new(s, crate::ui::view, (920., 620.), Env::new(false, 1.));
        rt.frame(0.);
        let last = format!("record-{:05}", count - 1);
        rt.update(|s, _| s.select(&last));
        for _ in 0..50 {
            rt.frame(1. / 60.);
        }
        let ([_, top, _, height], _) = rt.presented("pages-scroll").unwrap();
        let ([_, y, _, h], _) = rt.presented(&format!("page-{last}")).unwrap();
        assert!(
            y >= top - 1. && y + h <= top + height + 1.,
            "page {count} outside the visible sidebar"
        );
    }
}

#[test]
fn large_sidebar_can_select_a_distant_page_and_switch_to_a_short_list() {
    let mut s = base(1_000);
    s.collapsed.clear();
    let mut rt = app(s);
    assert!(rt.find("page-record-00999").is_none());
    reveal(&mut rt, "sidebar-slot-record-00999");
    tap(&mut rt, "page-record-00999");
    assert_eq!(rt.state.selected.as_deref(), Some("record-00999"));
    rt.update(|s, _| s.search = TextEdit::new("Fiche 00003"));
    rt.frame(0.);
    reveal(&mut rt, "page-record-00003");
    tap(&mut rt, "page-record-00003");
    assert_eq!(rt.state.selected.as_deref(), Some("record-00003"));
}

#[test]
fn virtual_table_reaches_unmounted_rows_and_keeps_selection_after_reordering() {
    let mut rt = app(base(1_000));
    assert!(mounted(&rt) < 100);
    assert!(rt.find("select-record-record-00999").is_none());
    // Scroll to the stable virtual row key, even though its controls do not exist yet.
    reveal(&mut rt, "table-row-record-00999");
    tap(&mut rt, "select-record-record-00999");
    assert!(rt.state.workspace.selected_records.contains("record-00999"));
    rt.update(|s, _| s.pages.last_mut().unwrap().title = "AAAA".into());
    reveal(&mut rt, "table-row-record-00999");
    tap(&mut rt, "select-record-record-00999");
    assert!(rt.state.workspace.selected_records.is_empty());
    tap(&mut rt, "select-all-records");
    assert_eq!(rt.state.workspace.selected_records.len(), 1_000);
    rt.update(|s, _| s.collection_search = TextEdit::new("Fiche 00001"));
    rt.frame(0.0);
    assert_eq!(rt.state.collection_items().len(), 1);
    tap(&mut rt, "select-all-records");
    assert_eq!(rt.state.workspace.selected_records.len(), 999);
    assert!(!rt.state.workspace.selected_records.contains("record-00001"));
    assert!(rt.state.workspace.selected_records.contains("record-00999"));
}

#[test]
fn virtual_table_preserves_focused_control_when_scrolled_away() {
    let mut rt = app(base(1_000));
    reveal(&mut rt, "table-row-record-00000");
    rt.update(|_, tx| tx.focus("select-record-record-00000", true));
    rt.frame(0.0);
    reveal(&mut rt, "table-row-record-00999");
    // Offscreen pinned rows are absent from the inspector, but retain keyboard focus.
    rt.key(Key::Text(" ".into()).into());
    rt.frame(0.0);
    assert!(rt.state.workspace.selected_records.contains("record-00000"));
    assert!(mounted(&rt) < 100);
}

#[test]
fn unicode_search_is_consistent_for_pages_commands_links_and_record_properties() {
    let mut s = base(2);
    s.pages[1].title = "Réunion Straße ＡＰＩ".into();
    s.pages[2].title = "Reunion".into();
    assert!(s.pages[1].matches("  REUNION  "));
    assert!(s.pages[1].matches("STRASSE"));
    assert!(s.pages[1].matches("api"));
    assert!(!s.pages[2].matches("réunion"));
    s.collection_search = TextEdit::new("reunion");
    assert_eq!(s.collection_items().len(), 2);
    s.collection_search = TextEdit::new("réunion");
    assert_eq!(s.collection_items().len(), 1);
    s.pages[2].properties.tags = vec!["Échéance".into()];
    s.collection_search = TextEdit::new("echeance");
    assert_eq!(s.collection_items()[0].id, "record-00001");
    s.pages[2]
        .properties
        .custom
        .insert("notes".into(), CellValue::Text("À préparer".into()));
    s.collection_search = TextEdit::new("preparer");
    assert_eq!(s.collection_items()[0].id, "record-00001");
    s.open_palette(Mode::Commands);
    s.palette_edit().text = "INSERT".into();
    assert!(
        s.palette_items()
            .iter()
            .any(|item| item.title == "Insert a database in the page")
    );
    s.open_palette(Mode::Mention {
        block: "unused".into(),
        start: 0,
        end: 0,
    });
    s.palette_edit().text = "reunion".into();
    assert_eq!(s.palette_items().len(), 2);
    s.palette_edit().text = "réunion".into();
    assert_eq!(s.palette_items().len(), 1);
    s.open_link_picker("unused".into(), false);
    let Panel::Link(form) = &mut s.panel else {
        unreachable!()
    };
    form.query.text = "reunion".into();
    assert_eq!(s.link_targets().len(), 2);
}

#[test]
fn headings_remain_editable_and_f6_cycles_between_navigation_and_main() {
    let mut s = base(0);
    s.pages[0].collection = None;
    s.pages[0].blocks = vec![NoteBlock::text(Kind::ToggleHeading2, "Échéances du projet")];
    s.selected = None;
    s.select("large-base");
    let block = s.blocks[0].data.id.clone();
    let mut rt = app(s);
    let elements = rt.elements();
    let heading = elements
        .iter()
        .find(|el| el.key.as_deref() == Some("page-heading"))
        .unwrap();
    assert_eq!(
        (heading.role, heading.level, heading.label.as_deref()),
        ("heading", Some(1), Some("Grande base"))
    );
    let heading = elements
        .iter()
        .find(|el| el.key.as_deref() == Some(&format!("block-{block}")))
        .unwrap();
    assert_eq!(
        (heading.role, heading.level, heading.label.as_deref()),
        ("heading", Some(3), Some("Échéances du projet"))
    );
    rt.update(|_, tx| tx.focus("page-title", true));
    rt.frame(0.0);
    rt.key(Key::Function(6).into());
    rt.frame(0.0);
    let focused = rt.elements().into_iter().find(|el| el.focused).unwrap();
    assert!(focused.path.contains("sidebar"), "{}", focused.path);
    rt.key(KeyEvent {
        key: Key::Function(6),
        mods: Mods {
            shift: true,
            ..Mods::default()
        },
    });
    rt.frame(0.0);
    assert!(
        rt.elements()
            .iter()
            .any(|el| el.key.as_deref() == Some("page-title") && el.focused)
    );
    rt.key(Key::Command('a').into());
    rt.key(Key::Text("Titre modifié".into()).into());
    rt.frame(0.0);
    assert_eq!(rt.state.title.text, "Titre modifié");
}

#[test]
fn saving_announces_completion_and_current_errors() {
    let mut rt = app(base(0));
    rt.state.pending.insert(
        "large-base".into(),
        Pending {
            revision: 2,
            error: None,
        },
    );
    rt.update(|s, tx| {
        crate::poll_updates(
            s,
            vec![Event::Saved {
                id: "large-base".into(),
                revision: 1,
            }],
            tx,
        );
    });
    assert!(
        !rt.accessibility_json()
            .to_string()
            .contains("All changes saved")
    );
    rt.update(|s, tx| {
        crate::poll_updates(
            s,
            vec![Event::Saved {
                id: "large-base".into(),
                revision: 2,
            }],
            tx,
        );
    });
    assert!(
        rt.accessibility_json()
            .to_string()
            .contains("All changes saved")
    );
    rt.state.pending.insert(
        "large-base".into(),
        Pending {
            revision: 3,
            error: None,
        },
    );
    rt.update(|s, tx| {
        crate::poll_updates(
            s,
            vec![Event::SaveFailed {
                id: "large-base".into(),
                revision: 3,
                message: "Disque plein".into(),
            }],
            tx,
        );
    });
    assert!(
        rt.accessibility_json()
            .to_string()
            .contains("Save failed: Disque plein")
    );
}

#[test]
fn measure_large_views() {
    for count in [1_000, 10_000] {
        let s = base(count);
        let start = Instant::now();
        let mut rt = app(s);
        let first = start.elapsed();
        let start = Instant::now();
        rt.update(|s, _| s.dark = !s.dark);
        rt.frame(0.0);
        let update = start.elapsed();
        eprintln!(
            "table: {count} records, first frame {first:?}, theme update {update:?}, {} mounted rows",
            mounted(&rt)
        );
        assert!(mounted(&rt) < 100);
    }
    let mut s = base(0);
    s.pages[0].collection = None;
    s.selected = None;
    s.select("large-base");
    s.blocks = (0..500)
        .map(|i| {
            EditorBlock::from(NoteBlock::text(
                Kind::Text,
                &format!("Paragraphe {i} à mesurer."),
            ))
        })
        .collect();
    s.commit_blocks(false);
    let start = Instant::now();
    let mut rt = app(s);
    let first = start.elapsed();
    let start = Instant::now();
    rt.update(|s, _| s.dark = !s.dark);
    rt.frame(0.0);
    eprintln!(
        "document: 500 blocks, first frame {first:?}, theme update {:?}",
        start.elapsed()
    );
}
