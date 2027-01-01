//! A curator service the seed driver wires root folders and download clients into, as a
//! test scripts it.

use std::sync::{Mutex, PoisonError};

use async_trait::async_trait;
use lemonfiber_ports::service::{
    Category, Client, ClientProbe, DownloadClient, Failure, Identity, QualityProfile,
    RegisteredClient, RegisteredFolder, RootFolder,
};

/// How the service answers — the script a test picks before it starts.
pub enum Mode {
    /// Answers normally; registering a folder adds it.
    Normal,
    /// Not answering — listing and registering both fail as unavailable.
    Down,
    /// Reachable but refuses the credential when listed.
    RefusesList,
    /// Reachable, lists fine, but rejects a registration with its own words.
    RejectsRegister,
    /// Accepts a registration but the folder never appears on read-back.
    Swallows,
    /// Lists fine to observe and registers fine, then stops answering on the
    /// read-back that would confirm the write.
    DropsAfterRegister,
    /// Reachable, but does not serve the API version this build speaks — the
    /// listing fails as unsupported, a conflict a re-run cannot lift.
    Unsupported,
    /// Reachable, but answers the listing as something it never does.
    Disallowed,
    /// Lists fine, but refuses an in-place update — the failure a reset's revert meets
    /// when the service will not take lemonfiber's category back.
    RefusesUpdate,
    /// Lists fine, but cannot take a download client back at all.
    KeepsClients,
    /// Lists fine, but will not let a download client go while an indexer is pinned to
    /// it, naming the indexers.
    PinsClients,
}

/// A service that answers the seed driver from a script.
pub struct Receiving {
    mode: Mode,
    folders: Mutex<Vec<RegisteredFolder>>,
    clients: Mutex<Vec<RegisteredClient>>,
    /// The name each client it registered was given, by its id: a name it already holds
    /// is refused, as the curators refuse it.
    names: Mutex<Vec<(String, String)>>,
    reads: Mutex<u32>,
    next_id: Mutex<u32>,
    /// The client-test verdicts to answer with, or `None` to fail the test call —
    /// the signal a drift-severity escalation reads. Absent by default, since only a
    /// drift asks for it.
    probes: Mutex<Option<Vec<ClientProbe>>>,
}

impl Receiving {
    /// A service answering in this mode, already holding these root folders.
    #[must_use]
    pub fn with(mode: Mode, folders: Vec<RegisteredFolder>) -> Self {
        Self {
            mode,
            folders: Mutex::new(folders),
            clients: Mutex::new(Vec::new()),
            names: Mutex::new(Vec::new()),
            reads: Mutex::new(0),
            next_id: Mutex::new(100),
            probes: Mutex::new(None),
        }
    }

    /// A service answering in this mode, already holding these download clients.
    #[must_use]
    pub fn with_clients(mode: Mode, clients: Vec<RegisteredClient>) -> Self {
        Self {
            mode,
            folders: Mutex::new(Vec::new()),
            clients: Mutex::new(clients),
            names: Mutex::new(Vec::new()),
            reads: Mutex::new(0),
            next_id: Mutex::new(100),
            probes: Mutex::new(None),
        }
    }

    /// The client-test verdicts this service answers with when its clients are
    /// tested — how a drift is driven to reachable or unreachable.
    #[must_use]
    pub fn probing(self, probes: Vec<ClientProbe>) -> Self {
        Self {
            probes: Mutex::new(Some(probes)),
            ..self
        }
    }

    /// The folders the service is holding — what a run registered and the service
    /// kept, so a next run can be given the state an interrupted one left behind.
    #[must_use]
    pub fn registered(&self) -> Vec<RegisteredFolder> {
        self.folders
            .lock()
            .map(|folders| folders.clone())
            .unwrap_or_default()
    }
}

/// The failure a service that is not answering produces, in its own words.
#[must_use]
pub fn down(service: &str) -> Failure {
    Failure::Unavailable {
        service: service.to_owned(),
    }
}

#[async_trait]
impl Client for Receiving {
    async fn identity(&self) -> Result<Identity, Failure> {
        Ok(Identity {
            name: "sonarr".to_owned(),
            version: "4".to_owned(),
        })
    }

    async fn register_download_client(&self, client: &DownloadClient) -> Result<(), Failure> {
        register_download_client(self, client)
    }

    async fn update_download_client(
        &self,
        id: &str,
        client: &DownloadClient,
    ) -> Result<(), Failure> {
        update_download_client(self, id, client)
    }

    async fn set_client_field(
        &self,
        id: &str,
        field: &str,
        value: Option<&str>,
    ) -> Result<(), Failure> {
        set_client_field(self, id, field, value)
    }

    async fn forget_download_client(&self, id: &str) -> Result<(), Failure> {
        forget_download_client(self, id)
    }

    async fn test_download_clients(&self) -> Result<Vec<ClientProbe>, Failure> {
        self.probes
            .lock()
            .ok()
            .and_then(|probes| probes.clone())
            .map_or_else(|| Err(down("sonarr")), Ok)
    }

    async fn quality_profiles(&self) -> Result<Vec<QualityProfile>, Failure> {
        Ok(vec![QualityProfile {
            id: 1,
            name: "Any".to_owned(),
        }])
    }

    async fn download_clients(&self) -> Result<Vec<RegisteredClient>, Failure> {
        download_clients(self)
    }

    async fn register_root_folder(&self, folder: &RootFolder) -> Result<(), Failure> {
        register_root_folder(self, folder)
    }

    async fn root_folders(&self) -> Result<Vec<RegisteredFolder>, Failure> {
        root_folders(self)
    }
}

/// How `Receiving` answers `register_download_client`.
fn register_download_client(fake: &Receiving, client: &DownloadClient) -> Result<(), Failure> {
    match fake.mode {
        Mode::Down => Err(down("sonarr")),
        Mode::RejectsRegister => Err(Failure::Refused {
            service: "sonarr".to_owned(),
            detail: "HTTP 400: unknown implementation".to_owned(),
        }),
        Mode::Swallows => Ok(()),
        _ => {
            let mut names = fake.names.lock().unwrap_or_else(PoisonError::into_inner);
            if names.iter().any(|(_, name)| *name == client.name) {
                return Err(Failure::Refused {
                    service: "sonarr".to_owned(),
                    detail: "HTTP 400: Should be unique".to_owned(),
                });
            }
            if let (Ok(mut clients), Ok(mut id)) = (fake.clients.lock(), fake.next_id.lock()) {
                names.push((id.to_string(), client.name.clone()));
                clients.push(RegisteredClient {
                    id: id.to_string(),
                    host: client.host.clone(),
                    port: client.port,
                    category: Some(client.category.clone()),
                    completed: client.completed.clone(),
                });
                *id += 1;
            }
            Ok(())
        }
    }
}

/// How `Receiving` answers `update_download_client`.
fn update_download_client(
    fake: &Receiving,
    id: &str,
    client: &DownloadClient,
) -> Result<(), Failure> {
    if matches!(fake.mode, Mode::Down) {
        return Err(down("sonarr"));
    }
    if matches!(fake.mode, Mode::RefusesUpdate) {
        return Err(Failure::Refused {
            service: "sonarr".to_owned(),
            detail: "HTTP 400: cannot update".to_owned(),
        });
    }
    let mut clients = fake.clients.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(existing) = clients.iter_mut().find(|held| held.id == id) {
        existing.category = Some(client.category.clone());
        existing.completed.clone_from(&client.completed);
    }
    Ok(())
}

/// How `Receiving` answers `set_client_field`.
fn set_client_field(
    fake: &Receiving,
    id: &str,
    field: &str,
    value: Option<&str>,
) -> Result<(), Failure> {
    if matches!(fake.mode, Mode::Down) {
        return Err(down("sonarr"));
    }
    let mut clients = fake.clients.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(existing) = clients.iter_mut().find(|held| held.id == id) {
        existing.category = value.map(|value| Category {
            field: field.to_owned(),
            value: value.to_owned(),
        });
    }
    Ok(())
}

/// How `Receiving` answers `forget_download_client`.
fn forget_download_client(fake: &Receiving, id: &str) -> Result<(), Failure> {
    match fake.mode {
        Mode::Down => return Err(down("sonarr")),
        Mode::KeepsClients => {
            return Err(Failure::Unsupported {
                service: "sonarr".to_owned(),
                detail: "it takes no download client back".to_owned(),
                behind: None,
            });
        }
        Mode::PinsClients => {
            return Err(Failure::Refused {
                service: "sonarr".to_owned(),
                detail: "HTTP 409: indexers Nyaa, Tracker pinned to it".to_owned(),
            });
        }
        _ => {}
    }
    fake.clients
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .retain(|held| held.id != id);
    fake.names
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .retain(|(held, _)| held != id);
    Ok(())
}

/// How `Receiving` answers `download_clients`.
fn download_clients(fake: &Receiving) -> Result<Vec<RegisteredClient>, Failure> {
    let count = crate::counted(&fake.reads);
    match fake.mode {
        Mode::Down => Err(down("sonarr")),
        Mode::RefusesList => Err(Failure::Unauthorised {
            service: "sonarr".to_owned(),
        }),
        Mode::DropsAfterRegister if count >= 2 => Err(down("sonarr")),
        _ => Ok(fake
            .clients
            .lock()
            .map(|clients| clients.clone())
            .unwrap_or_default()),
    }
}

/// How `Receiving` answers `register_root_folder`.
fn register_root_folder(fake: &Receiving, folder: &RootFolder) -> Result<(), Failure> {
    match fake.mode {
        Mode::Down => Err(down("sonarr")),
        Mode::RejectsRegister => Err(Failure::Refused {
            service: "sonarr".to_owned(),
            detail: "HTTP 400: path is already used".to_owned(),
        }),
        Mode::Swallows => Ok(()),
        _ => {
            if let (Ok(mut folders), Ok(mut id)) = (fake.folders.lock(), fake.next_id.lock()) {
                folders.push(RegisteredFolder {
                    id: id.to_string(),
                    path: folder.path.trim_end_matches('/').to_owned(),
                });
                *id += 1;
            }
            Ok(())
        }
    }
}

/// How `Receiving` answers `root_folders`.
fn root_folders(fake: &Receiving) -> Result<Vec<RegisteredFolder>, Failure> {
    let count = crate::counted(&fake.reads);
    match fake.mode {
        Mode::Down => Err(down("sonarr")),
        Mode::RefusesList => Err(Failure::Unauthorised {
            service: "sonarr".to_owned(),
        }),
        Mode::Unsupported => Err(Failure::Unsupported {
            service: "sonarr".to_owned(),
            detail: "there is no /api/v3".to_owned(),
            behind: None,
        }),
        Mode::Disallowed => Err(Failure::Disallowed {
            service: "sonarr".to_owned(),
            detail: "never a listing".to_owned(),
        }),
        Mode::DropsAfterRegister if count >= 2 => Err(down("sonarr")),
        _ => Ok(fake
            .folders
            .lock()
            .map(|folders| folders.clone())
            .unwrap_or_default()),
    }
}

#[cfg(test)]
mod tests;
