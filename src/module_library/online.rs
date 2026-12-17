//! The public index is a session-local discovery source. Only reviewed definitions
//! are copied to the notebook, using the same lifecycle as a local install.
use anyhow::{Result, ensure};
use folio::modules::{Candidate, Catalog, MAX_CATALOG, Record};
use rune::Latest;
use std::{io::Read, time::Duration};

pub const REPOSITORY: &str = "https://github.com/0xrariux/folio-extensions";
pub const ID: &str = "org.folio.extensions";
const URL: &str = "https://raw.githubusercontent.com/0xrariux/folio-extensions/main/catalog.json";

fn read_catalog(reader: impl Read) -> Result<Catalog> {
    let mut bytes = Vec::new();
    reader.take(MAX_CATALOG + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= MAX_CATALOG, "Catalog exceeds 1 MiB");
    let catalog: Catalog = serde_json::from_slice(&bytes)?;
    ensure!(catalog.id == ID, "Unexpected catalog identity");
    catalog.validate()?;
    Ok(catalog)
}

fn fetch() -> Result<Catalog> {
    let response = reqwest::blocking::Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(15))
        .user_agent(concat!("Folio/", env!("CARGO_PKG_VERSION")))
        .build()?
        .get(URL)
        .send()?;
    ensure!(
        response.status().is_success(),
        "GitHub returned {}",
        response.status()
    );
    read_catalog(response)
}

#[derive(Default)]
pub struct Online {
    pub requested: bool,
    pub request: Latest<Result<Catalog, String>>,
    pub catalog: Option<Catalog>,
    pub checked: Option<String>,
    pub error: Option<String>,
}

impl Online {
    pub fn update_for(&self, id: &str, record: &Record) -> Option<Candidate> {
        let raw = self
            .catalog
            .as_ref()?
            .modules
            .iter()
            .find(|raw| raw["id"] == id)?;
        let candidate = Candidate::new(raw.clone()).ok()?;
        let current = semver::Version::parse(&record.metadata().ok()?.version).ok()?;
        let next = semver::Version::parse(&candidate.metadata.version).ok()?;
        (next > current && candidate.metadata.data_version == record.data_version)
            .then_some(candidate)
    }

    pub fn refresh(&mut self, wake: rune::Waker) {
        self.requested = false;
        if self.request.is_busy() {
            return;
        }
        self.error = None;
        self.request.set_waker(wake);
        self.request
            .request((), |()| fetch().map_err(|e| e.to_string()));
    }

    pub fn poll(&mut self) -> bool {
        let Some(result) = self.request.take() else {
            return false;
        };
        match result {
            Ok(catalog) => {
                self.error = None;
                self.catalog = Some(catalog);
                self.checked = Some(chrono::Local::now().format("%d %b · %H:%M").to_string());
            }
            Err(error) => self.error = Some(error),
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use folio::modules::VERSIONS_ID;

    #[test]
    fn public_catalog_is_bounded_and_identified() {
        let mut catalog = Catalog::built_in();
        let parse = |c: &Catalog| read_catalog(serde_json::to_vec(c).unwrap().as_slice());
        assert!(parse(&catalog).is_err());
        catalog.id = ID.into();
        assert_eq!(parse(&catalog).unwrap(), catalog);
        let mut padded = serde_json::to_vec(&catalog).unwrap();
        padded.resize(MAX_CATALOG as usize + 1, b' ');
        assert!(read_catalog(padded.as_slice()).is_err());
        catalog.modules.push(catalog.modules[0].clone());
        assert!(parse(&catalog).is_err());
        assert!(read_catalog(&b"invalid JSON"[..]).is_err());
    }

    #[test]
    #[ignore = "uses the public GitHub catalog"]
    fn public_catalog_offers_versions() {
        let catalog = fetch().unwrap();
        let raw = catalog
            .modules
            .into_iter()
            .find(|raw| raw["id"] == VERSIONS_ID)
            .unwrap();
        let candidate = Candidate::new(raw).unwrap();
        assert!(candidate.metadata.configuration.is_some());
        println!(
            "{} v{} · {}",
            candidate.metadata.name, candidate.metadata.version, candidate.fingerprint
        );
    }
}
