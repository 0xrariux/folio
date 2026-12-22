# Modules and Library

Open **Library → Discover** to browse the public
[Folio Extensions](https://github.com/0xrariux/folio-extensions) catalog.
**Versions** is the first extension. Folio compiles its Rust engine from a pinned
Git revision. The installable package supplies the detection rules and suggested
watchlist. Extensions can also use the `manifest` runtime for private state and
lifecycle management. Neither runtime executes downloaded code.

## Versions

1. In **Library → Discover**, choose **Install** for Versions and review its access.
   Open **Installed**, enable Versions and choose **Open Versions**. Active
   extension pages appear under **Extensions** in the sidebar. Use **+** in
   this section to browse the catalog.
2. The first visit in a session starts a local scan. The default folder is
   `~/Developer/repos`. Use **Choose folder…** to select another parent directory
   or **Scan again** to refresh the local inventory without contacting GitHub.
   A rotating indicator shows the scan in progress. The previous list stays
   visible while Folio scans the same folder again.
3. Review the project names, local versions and GitHub sources. **Track** accepts a
   suggestion. **Ignore** moves it to **Ignored**. Restore a suggestion there or
   use **Stop tracking** under **Tracking**. The suggested watchlist offers a
   single confirmation for the detected Rust, Turso DB Local, Rune, Miden, Sculta
   and RSCode entries. Other projects and Git dependencies remain independent.
4. **Tracking** lists only the projects and dependencies you accepted in
   **Suggestions**. A shared dependency shows each distinct local version
   once per source. Tracking a dependency leaves its consuming projects
   unselected.
5. **Check GitHub** rereads the local files and checks only followed sources.
   Select a release, tag or commit to inspect it on GitHub. **Changes by project**
   identifies the repositories affected by a tracked dependency and groups
   the differences into one prompt per project. **Copy prompt** places the
   text on your clipboard for review. Folio never applies the prompt, changes a
   checkout, invokes a package manager or posts an issue.

### What the scanner reads

- The scanner looks at immediate project folders and reads Git metadata, Rust
  toolchain files, `Cargo.toml`, `Cargo.lock` and `package.json`. It includes
  manifests up to two directories below a project and nested `ui` packages.
  It skips hidden folders, build outputs, vendored code, tests, fixtures,
  examples and prototypes. A project with a GitHub origin can be followed
  independently. A project without one can still contribute dependency pins.
- Rust toolchain pins are distinct from minimum Rust requirements. Cargo
  workspace and member dependencies use exact pins or unambiguous lockfile
  resolutions. A local path to Rune uses the companion checkout's HEAD within
  the repositories folder. Git dependencies use the pinned or resolved commit.
  Miden SDK, protocol, VM, node and crypto versions are checked against their
  respective upstreams. The web SDK comes from the npm manifest.
- With the default folder, Folio also looks for `sculta-3d` under
  `~/.npm/_npx/*/node_modules` and RSCode under `/opt/homebrew/Caskroom/rscode`.
  The Sculta entry describes a cached package. The RSCode cask includes the
  fourth packaging number. These entries are labeled separately from checkouts.
- GitHub checks use public HTTPS requests without credentials. A request
  identifies the upstream repository. The check never sends local paths,
  pins, prompts or notebook content. Folio uses the latest stable numeric release,
  then the highest stable version among the first 100 tags if needed, then
  the default branch commit. Rune and Git pins use the commit directly.
  A different commit needs an ancestry check before updating. Unknown pins,
  missing checkouts, private repositories and network failures never count as
  up to date. GitHub may rate limit repeated checks.

The notebook stores the selected folder and review decisions in the module's
private state. Missing items keep their selection until you forget them.
Inventory and results stay in memory for the session. Disabling the module
or locking the notebook clears the page and its results. GitHub checks are
manual and independent of Folio's signed application updater.

## Using Library

Open **Library** in the sidebar. Folio requests the
[public catalog](https://raw.githubusercontent.com/0xrariux/folio-extensions/main/catalog.json)
in the background when the notebook is unlocked. **Refresh** repeats the check.
Folio sends no notebook data, list of installed extensions or credentials with
this request. Demo mode skips the request. Browsing the catalog never installs,
updates or activates an extension.

If GitHub is unavailable, Library keeps the last successful catalog for the
session. It also includes the package bundled with the compiled engine for
offline installation. Installed extensions work from the reviewed copy in the
notebook. Versions can scan offline and needs GitHub for upstream comparisons.

The page uses the full content pane. On wide windows a side panel summarizes
installed, enabled and retained modules and provides catalog controls. It moves
below the module list on smaller windows. The page header stays visible while
the content scrolls.

- **Discover** labels the source of each package. GitHub entries take precedence
  over bundled copies with the same ID. **Manage catalogs** adds or removes local
  JSON snapshots. Removing a catalog leaves its installed extensions in place.
- **Import file…** imports a local JSON definition. Review its author, version and
  requested permissions before installing. Installation starts disabled.
- **Installed** enables, disables and uninstalls individual extensions.
  **Review update** appears when a newer compatible GitHub package is available.
  Confirm **Update** and then **Enable**. Updating from Versions 1.0.0 preserves
  your chosen folder, tracked items and ignored suggestions.
- **Retained data** reinstalls an uninstalled definition without needing the
  original file, or deletes its saved definition and data after confirmation.

Uninstalling keeps private state. Deleting retained data first creates a complete,
verified recovery backup in the profile's `backups/recovery/` directory. Historical
and recovery backups keep their previous contents; deletion does not erase those
copies. Reinstalling or updating preserves data, and cannot silently downgrade a
module or guess a data migration. Library mutations are unavailable in demo mode
and while the notebook is locked.

The GitHub URL is fixed in Folio. The client accepts HTTPS responses with no
redirects and checks the catalog ID, format, size and uniqueness of module IDs.
The saved SHA-256 fingerprint identifies the reviewed JSON definition.
Publisher signatures are not supported. Names and authors are self-declared.
The public index stays in memory and is cleared when you lock the notebook.

## Definition format, API 1

This example shows a definition for the storage-only runtime.

```json
{
  "format": 1,
  "id": "org.example.extension",
  "name": "Example extension",
  "version": "1.0.0",
  "author": "Example author",
  "description": "A module definition, without executable code.",
  "folio": ">=0.17.0, <1.0.0",
  "api": 1,
  "runtime": "manifest",
  "data_version": 1,
  "permissions": ["storage"]
}
```

IDs use lowercase reverse-domain names. Versions and Folio requirements use
SemVer. `description` and `permissions` can be omitted. All other fields shown
above are required. Installation rejects unknown definition fields. Manifest
modules can request only `storage`. This grants access to the module's own
opaque JSON state. A definition with no storage permission can be installed
but cannot obtain a storage session. Definitions are limited to 32 KiB.

The host reserves `org.folio.versions` for the exact legacy 1.0.0 definition and
the `versions` runtime. Versions packages from 1.1.0 up to 2.0.0 exclusive
require a validated `configuration` with suggestion IDs and Cargo package
mappings to GitHub repositories. The permissions, name, author and data version
must match the host's supported values. Only this runtime can use the additional
`repositories`, `local-tools` and `github` permissions. The host chooses how to
access files and construct GitHub requests.

To publish a compatible update, follow the
[catalog maintenance instructions](https://github.com/0xrariux/folio-extensions#maintain-the-catalog).
Change the definition, increase the package version and regenerate the catalog.
Changes to the Rust engine require a reviewed revision change in Folio's
`Cargo.toml`, an updated lockfile and a new application build.

Each entry in the catalog's `modules` array contains a complete definition.

```json
{
  "format": 1,
  "id": "org.example.catalog",
  "name": "Example catalog",
  "modules": []
}
```

Catalogs are limited to 1 MiB and 512 distinct module IDs. The built-in catalog ID,
`org.folio.library`, is reserved. Importing the same catalog ID replaces its
discovery list without changing installed modules. Unsupported definitions may
be displayed in a catalog, but cannot be installed or activated.

## Lifecycle and host storage

`src/modules.rs` implements the lifecycle independently of the UI. Each action
validates a candidate registry before replacing the previous one. SQL changes
commit through the storage worker in one transaction.

| Action | Installed | Enabled | Private data |
|---|---|---|---|
| Install | Yes | No | Created or preserved |
| Enable | Yes | Yes, when compatible | Preserved |
| Disable | Yes | No | Preserved |
| Review and install a newer definition | Yes | No | Preserved |
| Uninstall | No | No | Preserved |
| Reinstall | Yes | No | Preserved |
| Delete retained data | Record removed | No | Removed from current profile after backup |

The host checks API/runtime support, Folio version, grants and data version
before activation. Reinstalling the same installed definition is idempotent.
Different bytes under an existing version, older versions and a changed
`data_version` are rejected. A future data migration must have a separately
implemented and tested handler before this restriction can be relaxed.

The core `Store::module_session`, `read_module_data` and `write_module_data`
methods are the storage boundary used by Versions. Sessions are
opaque, non-serializable capabilities bound to a profile instance, installation
identity, definition, permission grant and activation generation. Disable, uninstall, replacement,
restore, vault lock and reopening invalidate previous sessions. The registry
isolates state by module ID, limits data to 8 MiB per module and limits the full
registry to 64 MiB. No external module receives these Rust objects in this phase.
Adapters must keep future state writes on the serialized storage worker and mark
successful writes dirty so automatic backups include them.

The registry, grants, imported catalogs and module data live in the notebook's
Turso preferences, not the application bundle. They therefore use the existing
master-password encryption, verified backups, restore and pre-update protection.
Module-only lifecycle changes also trigger automatic backups on lock and exit.
Entering Library relocks an open PIN-protected page. Locking the notebook clears
Library state from the UI until a successful unlock reloads it.

## Compatibility and future work

SQL schema **4** registers module state as a supported preference. Existing
schema-3 profiles migrate transactionally after the normal raw recovery snapshot
and preflight. The document format stays at **7**. An older client refuses schema
4 rather than dropping module state. The original module release used storage contract
`turso-0.8.3-schema4-notebook7-vault1`; schema-3 clients need a reviewed manual
upgrade rather than bypassing the updater's contract check. Folio 0.16.1 uses
`turso-0.8.4-schema4-notebook7-vault1` after its engine update; the module API
and registry format are unchanged. See [dependency compatibility](RUNE_UPDATE.md).

Empty registries keep the existing portable notebook format **1**. Notebooks
containing module state use format **2**, carrying the full registry. Restore,
encryption conversion and backup rehearsal compare that state too. An unavailable
or future module's manifest and data remain opaque and preserved, with activation
denied until supported; this does not prevent reading other notebook content.
Malformed registry envelopes still fail closed.

Future work can add external view contributions, a sandboxed runtime, signed distribution,
permission-specific host APIs and transactional module-data migrations. Those
features must be designed before importing any executable package.

## Validation

```sh
cargo test --locked --test modules
cargo test --locked --bin folio module_library_tests
cargo test --locked --bin folio module_library::online
cargo test --locked --all-targets
python3 scripts/build-app.py --development --verify-storage
```

The release build gate runs both historical storage compatibility and module
lifecycle tests in the production release profile.
Run `cargo test --locked --bin folio public_catalog_offers_versions -- --ignored`
to check the live public catalog. The regular test suite works offline.
