//! Notebook adapter for the Versions extension.
use crate::{
    module_library::Job,
    state::{Panel, Phase, State},
};
use folio::modules::{Registry, VERSIONS_ID};
pub use folio_versions::{Change, Inventory, Item, Usage, github, prompt};
use folio_versions::{Profile, scan};
use github::Source;
use rune::{FileDialogOptions, Latest, Tx};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tab {
    #[default]
    Suggestions,
    Tracking,
    Ignored,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Watchlist {
    pub folder: Option<PathBuf>,
    decisions: BTreeMap<String, Tab>,
}

impl Watchlist {
    fn sources(&self, inventory: &Inventory) -> BTreeSet<Source> {
        inventory
            .items
            .iter()
            .filter(|(id, _)| self.tab(id) == Tab::Tracking)
            .flat_map(|(_, item)| item.uses.iter().map(|u| u.source.clone()))
            .collect()
    }

    pub fn tracked(&self) -> usize {
        self.decisions
            .values()
            .filter(|t| **t == Tab::Tracking)
            .count()
    }

    pub fn folder(&self) -> PathBuf {
        self.folder.clone().unwrap_or_else(scan::default_folder)
    }

    pub fn tab(&self, id: &str) -> Tab {
        self.decisions.get(id).copied().unwrap_or_default()
    }

    fn from_registry(registry: &Registry) -> anyhow::Result<Self> {
        let data = registry.read_data(&registry.session(VERSIONS_ID)?)?;
        Ok(serde_json::from_value(data)?)
    }
}

#[derive(Default)]
pub struct Versions {
    pub profile: Profile,
    pub watch: Watchlist,
    pub tab: Tab,
    pub inventory: Option<Inventory>,
    pub results: github::Results,
    pub checked: Option<String>,
    pub error: Option<String>,
    pub invalid: bool,
    pub scan: Latest<Result<Inventory, String>>,
    // Let even a fast local scan show a short turn without delaying its results.
    scan_icon_until: Option<Instant>,
    pub check: Latest<Result<(Inventory, github::Results), String>>,
    pub by_project: bool,
    // Stops the remaining HTTP requests when the module session is discarded.
    lifetime: Arc<()>,
}

impl Versions {
    pub fn load(registry: &Registry) -> Self {
        match Watchlist::from_registry(registry) {
            Ok(watch) => {
                let tracking = watch.tracked() > 0;
                let profile = registry
                    .records
                    .get(VERSIONS_ID)
                    .and_then(|r| r.metadata().ok()?.configuration)
                    .map(|p| *p)
                    .unwrap_or_default();
                Self {
                    profile,
                    watch,
                    tab: if tracking {
                        Tab::Tracking
                    } else {
                        Tab::Suggestions
                    },
                    ..Self::default()
                }
            }
            Err(_) => Self {
                invalid: true,
                error: Some(
                    "Cannot read the saved watchlist. The original data has been preserved.".into(),
                ),
                ..Self::default()
            },
        }
    }

    pub fn busy(&self) -> bool {
        self.scan.is_busy() || self.check.is_busy()
    }

    pub fn show_scan_icon(&self) -> bool {
        self.scan.is_busy() || self.scan_icon_until.is_some()
    }

    pub fn sources(&self) -> BTreeSet<Source> {
        self.inventory
            .as_ref()
            .map(|inv| self.watch.sources(inv))
            .unwrap_or_default()
    }

    pub fn changes(&self) -> impl Iterator<Item = Change<'_>> {
        self.inventory
            .iter()
            .flat_map(|inv| &inv.items)
            .filter(|(id, _)| self.watch.tab(id) == Tab::Tracking)
            .flat_map(move |(id, item)| {
                item.uses.iter().filter_map(move |usage| {
                    let remote = self.results.get(&usage.source)?.as_ref().ok()?;
                    usage.status(remote).actionable().then_some(Change {
                        name: &item.name,
                        usage,
                        remote,
                        project: id.starts_with("project:"),
                    })
                })
            })
    }

    pub fn missing(&self) -> impl Iterator<Item = &String> {
        self.watch.decisions.keys().filter(|id| {
            self.inventory
                .as_ref()
                .is_some_and(|inv| !inv.items.contains_key(*id))
        })
    }

    fn poll(&mut self, tx: &mut Tx) -> bool {
        if let Some(result) = self.scan.take() {
            match result {
                Ok(inventory) => {
                    self.inventory = Some(inventory);
                    if let Some(end) = self.scan_icon_until
                        && let Some(delay) = end.checked_duration_since(Instant::now())
                    {
                        tx.wake_after(delay);
                    } else {
                        self.scan_icon_until = None;
                    }
                }
                Err(message) => {
                    self.scan_icon_until = None;
                    self.inventory = None;
                    self.error = Some(message);
                }
            }
            return true;
        }
        if let Some(result) = self.check.take() {
            match result {
                Ok((inventory, results)) => {
                    self.inventory = Some(inventory);
                    self.checked = Some(chrono::Local::now().format("%d %b · %H:%M").to_string());
                    self.results = results;
                }
                Err(message) => self.error = Some(message),
            }
            return true;
        }
        self.scan_icon_until
            .take_if(|end| *end <= Instant::now())
            .is_some()
    }
}

impl State {
    pub fn versions_enabled(&self) -> bool {
        !self.demo
            && !self.settings.locked
            && self.library.loaded
            && matches!(self.phase, Phase::Ready)
            && self
                .library
                .registry
                .records
                .get(VERSIONS_ID)
                .is_some_and(|r| r.active())
    }

    pub fn open_versions(&mut self) {
        if !self.versions_enabled() || self.settings.busy || self.workspace.busy {
            return;
        }
        self.open_library();
        self.panel = Panel::Versions;
        self.start_scan_if_needed();
    }

    pub fn poll_versions(&mut self, tx: &mut Tx) -> bool {
        self.library.versions.poll(tx) || self.start_scan_if_needed()
    }

    fn start_scan_if_needed(&mut self) -> bool {
        // Opening from an unlocked private page may first need to wait for its PIN lock.
        if matches!(self.panel, Panel::Versions)
            && self.library.versions.inventory.is_none()
            && self.library.versions.error.is_none()
            && self.versions_ready()
        {
            self.scan_versions();
            return true;
        }
        false
    }

    pub fn versions_ready(&self) -> bool {
        self.versions_enabled()
            && matches!(self.panel, Panel::Versions)
            && !self.workspace.busy
            && !self.settings.busy
            && !self.library.versions.invalid
            && !self.library.versions.busy()
    }

    pub fn scan_versions(&mut self) {
        if !self.versions_ready() {
            return;
        }
        let v = &mut self.library.versions;
        v.error = None;
        v.results.clear();
        v.checked = None;
        v.by_project = false;
        // Keep the current list in place while refreshing the same folder.
        v.scan_icon_until = Some(Instant::now() + Duration::from_millis(450));
        if let Some(wake) = self.export_wake.clone() {
            v.scan.set_waker(wake);
        }
        v.scan.request(
            (v.watch.folder(), v.profile.clone()),
            |(folder, profile)| scan::scan(&folder, &profile).map_err(|e| format!("{e:#}")),
        );
    }

    pub fn choose_repositories(&mut self, tx: &mut Tx) {
        if !self.versions_ready() {
            return;
        }
        tx.open_folder(
            FileDialogOptions {
                title: "Choose the folder containing your repositories".into(),
                directory: Some(self.library.versions.watch.folder()),
                ..Default::default()
            },
            |s: &mut State, answer, _| {
                if !s.versions_ready() {
                    return;
                }
                match answer {
                    Ok(Some(folder)) => {
                        let mut watch = s.library.versions.watch.clone();
                        watch.folder = Some(folder);
                        s.library_job(Job::SaveVersions(watch));
                    }
                    Ok(None) => {}
                    Err(error) => s.library.versions.error = Some(error.to_string()),
                }
            },
        );
    }

    pub fn review_versions(&mut self, ids: &[String], tab: Tab) {
        if !self.versions_ready() {
            return;
        }
        let mut watch = self.library.versions.watch.clone();
        for id in ids {
            if tab == Tab::Suggestions {
                watch.decisions.remove(id);
            } else {
                watch.decisions.insert(id.clone(), tab);
            }
        }
        self.library_job(Job::SaveVersions(watch));
    }

    pub fn check_versions(&mut self) {
        if !self.versions_ready() {
            return;
        }
        let v = &mut self.library.versions;
        if v.sources().is_empty() {
            return;
        }
        v.error = None;
        v.tab = Tab::Tracking;
        v.scan_icon_until = None;
        v.results.clear();
        v.by_project = false;
        v.checked = None;
        if let Some(wake) = self.export_wake.clone() {
            v.check.set_waker(wake);
        }
        let active = Arc::downgrade(&v.lifetime);
        let profile = v.profile.clone();
        v.check.request(v.watch.clone(), move |watch| {
            // A prompt may have just updated a checkout. Re-read all local pins first.
            let inventory = scan::scan(&watch.folder(), &profile).map_err(|e| format!("{e:#}"))?;
            let results =
                github::check(watch.sources(&inventory), active).map_err(|e| e.to_string())?;
            Ok((inventory, results))
        });
    }
}
