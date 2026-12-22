use crate::{
    state::{Panel, Phase, State},
    worker::Worker,
};
use rune::{Env, Key, Runtime};
use std::{
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};
fn app(path: &Path) -> Runtime<State> {
    let mut s = State::new();
    s.worker = Some(Worker::start(path.into(), Arc::new(|| {})));
    let mut rt = Runtime::new(s, crate::ui::view, (1100., 820.), Env::new(false, 1.));
    rt.on_key = Some(crate::on_key);
    rt.frame(0.);
    wait(&mut rt, |s| {
        matches!(s.phase, Phase::Ready) && s.library.loaded
    });
    rt
}
fn wait(rt: &mut Runtime<State>, condition: impl Fn(&State) -> bool) {
    let end = Instant::now() + Duration::from_secs(25);
    loop {
        rt.update_if(|s, tx| crate::poll(s, 0., tx));
        rt.frame(1. / 60.);
        if condition(&rt.state) {
            return;
        }
        assert!(
            Instant::now() < end,
            "Library timeout: {:?} / {:?}",
            rt.state.library.error,
            rt.state.export_message
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}
fn tap(rt: &mut Runtime<State>, key: &str) {
    rt.update(|_, tx| tx.scroll_into_view(key));
    for _ in 0..35 {
        rt.frame(1. / 60.);
    }
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("Missing {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.);
}
fn raw(id: &str, version: &str) -> serde_json::Value {
    serde_json::json!({"format":1,"id":id,"name":"Lifecycle fixture","version":version,"author":"Tests","folio":">=0.13.0","api":1,"runtime":"manifest","data_version":1,"permissions":["storage"]})
}
#[test]
fn library_installs_disables_uninstalls_reinstalls_and_confirms_data_deletion_through_the_ui() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("folio.db");
    let file = dir.path().join("module.json");
    let id = "org.example.lifecycle";
    std::fs::write(&file, raw(id, "1.0.0").to_string()).unwrap();
    let mut rt = app(&db);
    let original = rt.state.pages.clone();
    tap(&mut rt, "library");
    assert!(rt.find("library-page").is_some());
    assert!(rt.state.library.registry.records.is_empty());
    tap(&mut rt, "library-add");
    assert!(rt.file_dialog().is_some());
    rt.resolve_file_dialog(Some(file.clone())).unwrap();
    rt.frame(0.);
    wait(&mut rt, |s| matches!(s.panel, Panel::ModuleReview));
    assert!(!rt.state.library.registry.records.contains_key(id));
    tap(&mut rt, "library-confirm-install");
    wait(&mut rt, |s| {
        s.library.registry.records.contains_key(id) && !s.library.pending
    });
    tap(&mut rt, "library-tab-installed");
    assert!(!rt.state.library.registry.records[id].active());
    tap(&mut rt, &format!("library-toggle-{id}"));
    wait(&mut rt, |s| s.library.registry.records[id].active());
    tap(&mut rt, &format!("library-toggle-{id}"));
    wait(&mut rt, |s| {
        !s.library.registry.records[id].enabled && !s.library.pending
    });
    tap(&mut rt, &format!("library-uninstall-{id}"));
    tap(&mut rt, "library-cancel-remove");
    assert!(rt.state.library.registry.records[id].installed);
    tap(&mut rt, &format!("library-uninstall-{id}"));
    tap(&mut rt, "library-confirm-remove");
    wait(&mut rt, |s| {
        !s.library.registry.records[id].installed && !s.library.pending
    });
    assert_eq!(rt.state.pages, original);
    drop(rt);
    std::fs::remove_file(&file).unwrap();
    let mut rt = app(&db);
    tap(&mut rt, "library");
    tap(&mut rt, "library-tab-retained");
    tap(&mut rt, &format!("library-reinstall-{id}"));
    tap(&mut rt, "library-confirm-install");
    wait(&mut rt, |s| {
        s.library.registry.records[id].installed && !s.library.pending
    });
    assert!(!rt.state.library.registry.records[id].enabled);
    tap(&mut rt, "library-tab-installed");
    tap(&mut rt, &format!("library-uninstall-{id}"));
    tap(&mut rt, "library-confirm-remove");
    wait(&mut rt, |s| {
        !s.library.registry.records[id].installed && !s.library.pending
    });
    tap(&mut rt, "library-tab-retained");
    tap(&mut rt, &format!("library-purge-{id}"));
    tap(&mut rt, "library-cancel-remove");
    assert!(rt.state.library.registry.records.contains_key(id));
    tap(&mut rt, &format!("library-purge-{id}"));
    tap(&mut rt, "library-confirm-remove");
    wait(&mut rt, |s| {
        !s.library.registry.records.contains_key(id) && !s.library.pending
    });
    let saved = std::fs::read_dir(db.with_extension("backups").join("recovery"))
        .unwrap()
        .filter_map(Result::ok)
        .map(|e| e.path())
        .find(|p| {
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("before-module-delete-")
                && p.extension().is_some_and(|e| e == "folio")
        })
        .unwrap();
    folio::storage::recovery::BackupProof::verify(&saved).unwrap();
    assert!(
        folio::workspace::Notebook::read(&saved)
            .unwrap()
            .modules
            .records
            .contains_key(id)
    );
}
#[test]
fn catalog_import_updates_and_removal_keep_installed_definitions() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("folio.db");
    let file = dir.path().join("catalog.json");
    let id = "org.example.catalogmodule";
    let catalog = "org.example.source";
    let data = serde_json::json!({"format":1,"id":catalog,"name":"Local catalog","modules":[raw(id,"1.0.0")]});
    std::fs::write(&file, data.to_string()).unwrap();
    let mut rt = app(&db);
    tap(&mut rt, "library");
    tap(&mut rt, "library-catalogs");
    tap(&mut rt, "library-add-catalog");
    rt.resolve_file_dialog(Some(file)).unwrap();
    rt.frame(0.);
    wait(&mut rt, |s| {
        s.library.registry.catalogs.contains_key(catalog) && !s.library.pending
    });
    tap(&mut rt, &format!("library-install-{catalog}-{id}"));
    tap(&mut rt, "library-confirm-install");
    wait(&mut rt, |s| {
        s.library.registry.records.contains_key(id) && !s.library.pending
    });
    tap(&mut rt, &format!("library-remove-catalog-{catalog}"));
    wait(&mut rt, |s| {
        s.library.registry.catalogs.is_empty() && !s.library.pending
    });
    assert!(rt.state.library.registry.records[id].installed);
}
#[test]
fn unsupported_packages_leave_the_notebook_unchanged_and_show_a_library_error() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("folio.db");
    let file = dir.path().join("bad.json");
    let mut value = raw("org.example.bad", "1.0.0");
    value["runtime"] = "native".into();
    std::fs::write(&file, value.to_string()).unwrap();
    let mut rt = app(&db);
    let pages = rt.state.pages.clone();
    tap(&mut rt, "library");
    tap(&mut rt, "library-add");
    rt.resolve_file_dialog(Some(file)).unwrap();
    rt.frame(0.);
    wait(&mut rt, |s| s.library.error.is_some() && !s.library.pending);
    assert!(rt.state.library.registry.is_empty());
    assert_eq!(rt.state.pages, pages);
    assert!(matches!(rt.state.panel, Panel::Library));
    assert!(!rt.state.workspace.busy);
}
#[test]
fn library_is_usable_at_minimum_size_and_demo_leaves_modules_uninstalled() {
    let mut state = State::demo();
    state.open_library();
    let mut rt = Runtime::new(state, crate::ui::view, (920., 620.), Env::new(false, 1.));
    rt.on_key = Some(crate::on_key);
    rt.frame(0.);
    for key in [
        "library",
        "library-page",
        "library-add",
        "library-tab-discover",
        "library-tab-installed",
        "library-tab-retained",
        "library-close",
    ] {
        assert!(rt.find(key).is_some(), "{key}");
    }
    assert!(rt.state.library.registry.is_empty());
    assert!(
        rt.find("library-install-org.folio.library-org.folio.versions")
            .is_some()
    );
    tap(&mut rt, "library-tab-retained");
    rt.key(Key::Escape.into());
    rt.frame(0.);
    assert!(matches!(rt.state.panel, Panel::Closed));
}

#[test]
fn module_only_changes_are_backed_up_encrypted_and_vault_lock_clears_the_library() {
    use folio::vault::{Action, Vault};
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("folio.db");
    const PASSWORD: &str = "public module test password 2026";
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let key = runtime.block_on(async {
        let mut vault = Vault::start(db.clone()).await.unwrap();
        vault.store().unwrap().load_or_seed().await.unwrap();
        vault
            .action(Action::Enable(zeroize::Zeroizing::new(PASSWORD.into())))
            .await
            .unwrap();
        vault.key.as_ref().unwrap().clone()
    });
    let mut state = State::new();
    state.worker = Some(Worker::start(db.clone(), Arc::new(|| {})));
    let mut rt = Runtime::new(state, crate::ui::view, (1100., 820.), Env::new(false, 1.));
    rt.on_key = Some(crate::on_key);
    rt.frame(0.);
    wait(&mut rt, |s| s.settings.locked);
    let unlock = |rt: &mut Runtime<State>| {
        rt.update(|_, tx| tx.focus("security-secret", false));
        rt.frame(0.);
        rt.key(Key::Text(PASSWORD.into()).into());
        rt.frame(0.);
        tap(rt, "submit-security");
        wait(rt, |s| {
            !s.settings.locked && s.library.loaded && !s.settings.busy
        });
    };
    unlock(&mut rt);
    tap(&mut rt, "library");
    let id = "org.example.encrypted";
    rt.update(|s, _| s.review_module(raw(id, "1.0.0")));
    rt.frame(0.);
    tap(&mut rt, "library-confirm-install");
    wait(&mut rt, |s| {
        s.library.registry.records.contains_key(id) && !s.library.pending
    });
    rt.update(|s, _| s.lock_notebook());
    wait(&mut rt, |s| s.settings.locked && !s.settings.busy);
    assert!(!rt.state.library.loaded);
    assert!(rt.state.library.registry.is_empty());
    assert!(rt.find("library-page").is_none());
    let backups = || {
        std::fs::read_dir(db.with_extension("backups"))
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "folio"))
            .map(|p| folio::security::read_backup(&p, Some(&key), None).unwrap())
            .collect::<Vec<_>>()
    };
    assert!(
        backups().iter().any(|b| b.modules.records.contains_key(id)),
        "module-only changes need an automatic backup before locking"
    );
    unlock(&mut rt);
    assert!(rt.state.library.registry.records[id].installed);
    tap(&mut rt, "library");
    tap(&mut rt, "library-tab-installed");
    tap(&mut rt, &format!("library-uninstall-{id}"));
    tap(&mut rt, "library-confirm-remove");
    wait(&mut rt, |s| {
        !s.library.registry.records[id].installed && !s.library.pending
    });
    drop(rt);
    assert!(
        backups()
            .iter()
            .any(|b| b.modules.records.get(id).is_some_and(|r| !r.installed)),
        "module-only changes need an automatic backup on exit"
    );
}

#[test]
fn large_catalogs_render_in_batches_and_search_resets_the_batch() {
    let mut state = State::demo();
    let catalog = folio::modules::Catalog {
        format: 1,
        id: "org.example.large".into(),
        name: "Large test catalog".into(),
        modules: (0..100)
            .map(|i| {
                let mut value = raw(&format!("org.example.item{i:03}"), "1.0.0");
                value["name"] = format!("Module {i:03}").into();
                value
            })
            .collect(),
    };
    state
        .library
        .registry
        .apply(folio::modules::Action::Catalog(catalog))
        .unwrap();
    state.open_library();
    let mut rt = Runtime::new(state, crate::ui::view, (1100., 820.), Env::new(false, 1.));
    rt.frame(0.);
    let count = |rt: &Runtime<State>| {
        rt.elements()
            .iter()
            .filter(|e| {
                e.key
                    .as_deref()
                    .is_some_and(|k| k.starts_with("library-install-"))
            })
            .count()
    };
    assert_eq!(count(&rt), 40);
    tap(&mut rt, "library-show-more");
    assert_eq!(count(&rt), 80);
    tap(&mut rt, "library-show-more");
    assert_eq!(count(&rt), 101);
    rt.update(|_, tx| {
        tx.scroll_into_view("library-search");
        tx.focus("library-search", false);
    });
    rt.frame(0.);
    rt.key(Key::Text("Module 042".into()).into());
    rt.frame(0.);
    assert_eq!(count(&rt), 1);
    assert!(rt.find("library-show-more").is_none());
}

#[test]
fn online_extensions_are_reviewed_individually_and_survive_offline_restarts() {
    use crate::{module_library::online, versions::Tab};
    use folio::modules::{Catalog, VERSIONS_ID};
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("folio.db");
    let repos = dir.path().join("repos");
    let project = repos.join("app");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(
        project.join("Cargo.toml"),
        "[dependencies]\nexample='=1.2.3'",
    )
    .unwrap();
    let mut rt = app(&db);
    tap(&mut rt, "library");
    assert!(rt.state.library.online.requested);

    // Install the original Versions definition and persist actual review decisions.
    let legacy = serde_json::from_str(include_str!("modules/versions_1_0.json")).unwrap();
    rt.update(|s, _| s.review_module(legacy));
    rt.frame(0.);
    tap(&mut rt, "library-confirm-install");
    wait(&mut rt, |s| !s.library.pending);
    tap(&mut rt, "library-toggle-org.folio.versions");
    wait(&mut rt, State::versions_enabled);
    rt.update(|s, _| s.library.versions.watch.folder = Some(repos.clone()));
    tap(&mut rt, "library-open-versions");
    wait(&mut rt, |s| s.library.versions.inventory.is_some());
    rt.update(|s, _| s.review_versions(&["rust".into()], Tab::Tracking));
    wait(&mut rt, State::versions_ready);
    tap(&mut rt, "versions-close");
    let before = rt.state.library.registry.clone();

    let mut versions: serde_json::Value = serde_json::from_str(folio_versions::DEFINITION).unwrap();
    versions["version"] = "1.2.0".into();
    versions["configuration"]["cargo"]["example/repo"] = serde_json::json!(["example"]);
    let other = "org.example.extra";
    let catalog = Catalog {
        format: 1,
        id: online::ID.into(),
        name: "Folio Extensions".into(),
        modules: vec![versions.clone(), raw(other, "1.0.0")],
    };
    rt.update(|s, _| {
        s.library.online.requested = false;
        s.library.online.request.request(catalog.clone(), Ok);
    });
    wait(&mut rt, |s| s.library.online.catalog.is_some());
    assert_eq!(rt.state.library.registry, before);
    tap(&mut rt, "library-tab-discover");
    assert!(
        rt.find("library-install-org.folio.library-org.folio.versions")
            .is_none()
    );
    assert!(
        rt.find("library-install-org.folio.extensions-org.folio.versions")
            .is_some()
    );
    tap(
        &mut rt,
        "library-install-org.folio.extensions-org.example.extra",
    );
    tap(&mut rt, "library-confirm-install");
    wait(&mut rt, |s| s.library.registry.records.contains_key(other));
    tap(&mut rt, "library-toggle-org.example.extra");
    wait(&mut rt, |s| s.library.registry.records[other].active());
    tap(&mut rt, "library-update-org.folio.versions");
    tap(&mut rt, "library-cancel-review");
    assert_eq!(
        rt.state.library.registry.records[VERSIONS_ID],
        before.records[VERSIONS_ID]
    );
    tap(&mut rt, "library-update-org.folio.versions");
    tap(&mut rt, "library-confirm-install");
    wait(&mut rt, |s| !s.library.pending);
    let updated = &rt.state.library.registry.records[VERSIONS_ID];
    assert_eq!(updated.manifest, versions);
    assert_eq!(updated.data, before.records[VERSIONS_ID].data);
    assert!(!updated.enabled);
    assert!(rt.state.library.registry.records[other].active());
    assert!(rt.find("library-update-org.folio.versions").is_none());
    tap(&mut rt, "library-toggle-org.folio.versions");
    wait(&mut rt, State::versions_enabled);
    tap(&mut rt, "library-toggle-org.example.extra");
    wait(&mut rt, |s| !s.library.registry.records[other].active());
    assert!(rt.state.versions_enabled());
    tap(&mut rt, "library-refresh");
    assert!(rt.state.library.online.requested);
    rt.update(|s, _| {
        s.library
            .online
            .request
            .request((), |()| Err("offline".into()))
    });
    wait(&mut rt, |s| s.library.online.error.is_some());
    assert_eq!(rt.state.library.online.catalog.as_ref(), Some(&catalog));
    assert!(rt.state.library.registry.catalogs.is_empty());
    drop(rt);

    let mut rt = app(&db);
    assert!(rt.state.library.online.catalog.is_none());
    assert!(!rt.state.library.registry.records[other].active());
    tap(&mut rt, "versions");
    wait(&mut rt, |s| s.library.versions.inventory.is_some());
    let saved = &rt.state.library.versions;
    assert!(saved.watch.tab("rust") == Tab::Tracking);
    assert_eq!(saved.watch.folder(), repos);
    assert!(
        saved
            .inventory
            .as_ref()
            .unwrap()
            .items
            .contains_key("cargo:example/repo")
    );
}

#[test]
fn tracking_lists_only_chosen_items_and_groups_shared_dependency_versions() {
    use crate::versions::{
        Tab,
        github::{Kind, Remote},
    };
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("folio.db");
    let repos = dir.path().join("repos");
    for name in ["chosen-app", "other-app", "ignored-app"] {
        let project = repos.join(name);
        std::fs::create_dir_all(project.join(".git")).unwrap();
        std::fs::write(
            project.join(".git/config"),
            format!("[remote \"origin\"]\nurl = https://github.com/example/{name}.git\n"),
        )
        .unwrap();
        std::fs::write(
            project.join("Cargo.toml"),
            "[package]\nversion='1.0.0'\n[dependencies]\nturso='=0.8.3'\n",
        )
        .unwrap();
        std::fs::write(
            project.join("rust-toolchain.toml"),
            "[toolchain]\nchannel='1.99.1'",
        )
        .unwrap();
    }
    // Eleven uses of the same version should produce one row and a two-digit badge.
    for index in 0..8 {
        let member = repos.join("other-app").join(format!("member-{index}"));
        std::fs::create_dir(&member).unwrap();
        std::fs::write(member.join("Cargo.toml"), "[dependencies]\nturso='=0.8.3'").unwrap();
    }
    let mut rt = app(&db);
    tap(&mut rt, "library");
    tap(
        &mut rt,
        "library-install-org.folio.library-org.folio.versions",
    );
    tap(&mut rt, "library-confirm-install");
    wait(&mut rt, |s| !s.library.pending);
    tap(&mut rt, "library-toggle-org.folio.versions");
    wait(&mut rt, State::versions_enabled);
    rt.update(|s, _| s.library.versions.watch.folder = Some(repos.clone()));
    tap(&mut rt, "versions");
    wait(&mut rt, State::versions_ready);
    tap(&mut rt, "versions-ignore-project:example/ignored-app");
    wait(&mut rt, State::versions_ready);
    tap(&mut rt, "versions-track-project:example/chosen-app");
    wait(&mut rt, State::versions_ready);
    tap(&mut rt, "versions-track-turso");
    wait(&mut rt, State::versions_ready);
    tap(&mut rt, "versions-tab-tracking");

    let assert_selection = |rt: &Runtime<State>| {
        let v = &rt.state.library.versions;
        assert!(v.tab == Tab::Tracking);
        assert_eq!(v.watch.tracked(), 2);
        assert_eq!(
            v.sources()
                .iter()
                .map(|s| s.slug.as_str())
                .collect::<Vec<_>>(),
            ["example/chosen-app", "tursodatabase/turso"]
        );
        let elements = rt.elements();
        let keys: Vec<_> = elements
            .iter()
            .filter_map(|el| el.key.as_deref())
            .filter(|key| key.starts_with("versions-item-"))
            .collect();
        assert_eq!(
            keys,
            [
                "versions-item-turso",
                "versions-item-project:example/chosen-app"
            ]
        );
        let text = elements
            .iter()
            .filter_map(|el| el.text.as_deref())
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(text.matches("Local  0.8.3").count(), 1);
        for absent in ["other-app", "ignored-app", "Rust", "1.99.1"] {
            assert!(
                !text.contains(absent),
                "{absent} leaked into Tracking: {text}"
            );
        }
    };
    assert_selection(&rt);
    assert!(rt.find("versions-count").is_none());
    rt.update(|s, _| {
        let v = &mut s.library.versions;
        for source in v.sources() {
            v.results.insert(
                source,
                Ok(Remote {
                    kind: Kind::Release,
                    value: "v0.8.4".into(),
                }),
            );
        }
    });
    for _ in 0..35 {
        rt.frame(1. / 60.);
    }
    assert_selection(&rt);
    assert!(rt.elements().iter().any(|e| {
        e.key.as_deref() == Some("versions-count") && e.text.as_deref() == Some("11")
    }));
    let (_, row_y) = rt.find("versions").unwrap();
    let (_, count_y) = rt.find("versions-count").unwrap();
    assert!(
        (count_y - row_y).abs() <= 1.,
        "badge {count_y}, row {row_y}"
    );
    assert!(rt.find("versions-turso-0-prompt").is_some());
    assert!(rt.find("versions-turso-1-prompt").is_none());
    drop(rt);

    let mut rt = app(&db);
    tap(&mut rt, "versions");
    wait(&mut rt, State::versions_ready);
    assert_selection(&rt);
    tap(&mut rt, "versions-reset-turso");
    wait(&mut rt, State::versions_ready);
    assert!(rt.find("versions-item-turso").is_none());
    assert_eq!(rt.state.library.versions.sources().len(), 1);
}

#[test]
fn versions_requires_enable_and_retains_reviewed_sources_across_restarts() {
    use crate::versions::{
        Tab,
        github::{Kind, Remote},
    };
    use folio::modules::VERSIONS_ID;
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("folio.db");
    let repos = dir.path().join("repositories");
    let project = repos.join("app");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(
        project.join("rust-toolchain.toml"),
        "[toolchain]\nchannel='1.97.1'",
    )
    .unwrap();
    std::fs::write(project.join("Cargo.toml"), "[dependencies]\nturso='=0.8.3'").unwrap();
    let mut rt = app(&db);
    let original = rt.state.pages.clone();
    tap(&mut rt, "library");
    tap(
        &mut rt,
        "library-install-org.folio.library-org.folio.versions",
    );
    tap(&mut rt, "library-confirm-install");
    wait(&mut rt, |s| {
        s.library.registry.records.contains_key(VERSIONS_ID) && !s.library.pending
    });
    assert!(rt.find("versions").is_none());
    assert!(rt.find("extensions-header").is_none());
    tap(&mut rt, "library-tab-installed");
    tap(&mut rt, "library-toggle-org.folio.versions");
    wait(&mut rt, State::versions_enabled);
    assert!(rt.find("extensions-header").is_some());
    tap(&mut rt, "add-extension");
    assert!(matches!(rt.state.panel, Panel::Library));
    assert!(rt.state.library.tab == crate::module_library::Tab::Discover);
    tap(&mut rt, "library-tab-installed");
    rt.update(|s, _| s.library.versions.watch.folder = Some(dir.path().into()));
    tap(&mut rt, "library-open-versions");
    wait(&mut rt, |s| s.library.versions.inventory.is_some());
    tap(&mut rt, "versions-folder");
    rt.resolve_file_dialog(Some(repos.clone())).unwrap();
    wait(&mut rt, |s| {
        s.versions_ready() && s.library.versions.watch.folder() == repos
    });
    assert!(rt.find("versions-page").is_some());
    assert!(rt.state.library.versions.sources().is_empty());
    assert!(rt.state.library.versions.results.is_empty());
    tap(&mut rt, "versions-ignore-rust");
    wait(&mut rt, State::versions_ready);
    tap(&mut rt, "versions-track-turso");
    wait(&mut rt, State::versions_ready);
    assert!(rt.state.library.versions.watch.tab("rust") == Tab::Ignored);
    let sources = rt.state.library.versions.sources();
    assert_eq!(sources.len(), 1);
    let source = sources.first().unwrap().clone();
    assert_eq!(source.slug, "tursodatabase/turso");
    assert_eq!(rt.state.pages, original);
    drop(rt);

    let mut rt = app(&db);
    rt.set_viewport((920., 620.), 1.);
    tap(&mut rt, "versions");
    wait(&mut rt, |s| s.library.versions.inventory.is_some());
    let elements = rt.elements();
    let rect = |key| {
        elements
            .iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap()
            .rect
    };
    assert!(
        rect("pages-scroll")[3] >= 34.,
        "a notebook row must still fit"
    );
    assert_eq!(rect("add-extension")[0], rect("new-page")[0]);
    assert!(rect("extensions-header")[1] < rect("versions")[1]);
    assert!(rect("versions")[1] < rect("library")[1]);
    assert!(rt.state.library.versions.watch.tab("rust") == Tab::Ignored);
    assert_eq!(rt.state.library.versions.sources(), sources);
    assert_eq!(rt.state.library.versions.watch.folder(), repos);
    rt.update(|s, _| {
        s.library.versions.results.insert(
            source.clone(),
            Ok(Remote {
                kind: Kind::Release,
                value: "v0.8.4".into(),
            }),
        );
    });
    rt.frame(0.);
    assert_eq!(rt.state.library.versions.changes().count(), 1);
    for _ in 0..40 {
        rt.frame(1. / 60.);
    }
    for key in [
        "extensions-header",
        "add-extension",
        "versions",
        "library",
        "versions-check",
        "versions-folder",
        "versions-scan",
        "versions-tab-suggestions",
        "versions-tab-tracking",
        "versions-tab-ignored",
        "versions-turso-0-prompt",
    ] {
        let control = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some(key))
            .unwrap();
        assert!(
            control.rect[0] + control.rect[2] <= 921.,
            "{key} is outside the window"
        );
    }
    tap(&mut rt, "versions-turso-0-prompt");
    assert!(
        rt.state
            .export_message
            .as_ref()
            .is_some_and(|s| s.contains("copied"))
    );
    tap(&mut rt, "versions-tab-changes");
    tap(&mut rt, "versions-group-prompt-0");
    let text = crate::versions::prompt(rt.state.library.versions.changes());
    for expected in [
        "app",
        "Cargo.toml",
        "0.8.3",
        "v0.8.4",
        "https://github.com/tursodatabase/turso/releases/tag/v0.8.4",
    ] {
        assert!(text.contains(expected), "{expected}");
    }
    assert!(!text.contains("1.97.1"));
    tap(&mut rt, "versions-tab-ignored");
    tap(&mut rt, "versions-reset-rust");
    wait(&mut rt, State::versions_ready);
    tap(&mut rt, "versions-tab-suggestions");
    tap(&mut rt, "versions-track-rust");
    wait(&mut rt, State::versions_ready);
    assert_eq!(rt.state.library.versions.sources().len(), 2);
    tap(&mut rt, "versions-tab-tracking");
    std::fs::write(project.join("Cargo.toml"), "[dependencies]\nturso='=0.8.4'").unwrap();
    tap(&mut rt, "versions-scan");
    assert!(rt.state.library.versions.scan.is_busy());
    assert!(rt.find("versions-scan-loader").is_some());
    assert!(rt.find("versions-item-turso").is_some());
    let phase = |rt: &Runtime<State>| {
        rt.elements()
            .into_iter()
            .find_map(|e| {
                e.path
                    .contains("versions-scan-loader")
                    .then_some(e.loop_phase)
                    .flatten()
            })
            .expect("rotating scan indicator")
    };
    let start = phase(&rt);
    for _ in 0..8 {
        rt.frame(1. / 60.);
    }
    assert_ne!(phase(&rt), start);
    wait(&mut rt, State::versions_ready);
    wait(&mut rt, |s| !s.library.versions.show_scan_icon());
    assert!(rt.find("versions-scan-loader").is_none());
    assert!(rt.state.library.versions.results.is_empty());
    assert_eq!(
        rt.state.library.versions.inventory.as_ref().unwrap().items["turso"]
            .uses
            .first()
            .unwrap()
            .version,
        "0.8.4"
    );
    tap(&mut rt, "versions-close");
    tap(&mut rt, "library-tab-installed");
    tap(&mut rt, "library-toggle-org.folio.versions");
    wait(&mut rt, |s| !s.versions_enabled());
    assert!(rt.find("versions").is_none());
    assert!(rt.find("sidebar-extensions").is_none());
    assert!(rt.state.library.versions.inventory.is_none());
    assert!(rt.state.library.registry.records[VERSIONS_ID].has_data());
}
