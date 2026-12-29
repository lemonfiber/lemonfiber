//! Making the account of somebody invited, so that none is left open where the making is
//! cut off: noted beneath the adapter's configuration directory before the server is
//! asked, and put right by that note until the account holds its password.

use std::path::Path;
use std::time::Duration;

use async_trait::async_trait;
use lemonfiber_ports::narration::Narrator;
use lemonfiber_ports::service::{Failure, Member};
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;

use crate::beneath::Beneath;

/// The file an account being made is noted in, in the adapter's configuration directory.
pub const NOTE_FILE: &str = "inviting.json";

/// How often a note is looked for that no invitation is putting right.
const EVERY: Duration = Duration::from_secs(10);

/// What a server does for an account being made.
#[async_trait]
pub trait Making: Send + Sync {
    /// What a failure is blamed on.
    fn service(&self) -> &'static str;

    /// Every account the server holds.
    async fn accounts(&self) -> Result<Vec<Member>, Failure>;

    /// Make the account `name`, asked to hold `password`.
    async fn made(&self, name: &str, password: &str) -> Result<Member, Failure>;

    /// Have the account `id` hold `password`, and be as an invited one is.
    async fn finished(&self, id: &str, password: &str) -> Result<(), Failure>;

    /// Take the account `id` away.
    async fn taken_away(&self, id: &str) -> Result<(), Failure>;

    /// Switch the account `id` off, and keep it.
    async fn switched_off(&self, id: &str) -> Result<(), Failure>;
}

/// An account whose making was begun and is not known to have ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Note {
    /// The name it was asked to have.
    name: String,
    /// The accounts the server held before.
    before: Vec<String>,
    /// Its id, once the server answered one.
    id: Option<String>,
    /// What was left of it, once it is as right as it can be put.
    left: Option<Left>,
}

/// What is left of an account that is not taken away.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Left {
    /// It is switched off.
    Off,
    /// It administers the server, and nothing of it was changed.
    Administrator,
}

impl Note {
    /// What the operator is told of what was `left`.
    fn says(&self, left: Left) -> String {
        let how = match left {
            Left::Off => {
                "it was signed in to since, or the server never said which account it made, so \
                 the account of that name was switched off and kept"
            }
            Left::Administrator => {
                "an account of that name administers the server now, so nothing of it was changed"
            }
        };
        format!(
            "making an account for {} was cut off earlier: {how}. Look at it at the media server",
            self.name
        )
    }
}

/// The accounts one adapter makes, one at a time.
pub struct Inviting {
    kept: Beneath<Note>,
    turn: Mutex<()>,
}

impl Inviting {
    /// The accounts made by the adapter whose configuration directory is `configuration`.
    #[must_use]
    pub fn in_directory(configuration: &Path) -> Self {
        Self {
            kept: Beneath::new(configuration, NOTE_FILE),
            turn: Mutex::new(()),
        }
    }

    /// Make the account `name` holding `password` at `server`, or leave none.
    ///
    /// # Errors
    ///
    /// Where the server cannot be asked or refuses, where an account of that name is there
    /// already, where the making cannot be noted, and where one cut off earlier is not put
    /// right or had to be left, which is told once.
    pub async fn invited(
        &self,
        server: &dyn Making,
        name: &str,
        password: &str,
    ) -> Result<Member, Failure> {
        let _turn = self.turn.lock().await;
        if let Some((note, left)) = self.settled(server).await? {
            self.let_go(server)?;
            return Err(refused(
                server,
                &format!("{}. Nobody was invited now, so ask again", note.says(left)),
            ));
        }
        let held = server.accounts().await?;
        if held.iter().any(|member| same(&member.name, name)) {
            return Err(refused(server, &format!("{name} has an account already")));
        }
        let note = Note {
            name: name.to_owned(),
            before: held.into_iter().map(|member| member.id).collect(),
            id: None,
            left: None,
        };
        self.noted(server, &note)?;
        match self.making(server, note, password).await {
            Ok(made) => Ok(made),
            Err(why) => Err(self.undone(server, name, why).await),
        }
    }

    /// Why the account `name` was not made, saying what is left of it where anything is.
    async fn undone(&self, server: &dyn Making, name: &str, why: Failure) -> Failure {
        match self.settled(server).await {
            Ok(None) => why,
            Ok(Some((note, left))) => {
                let _ = self.let_go(server);
                refused(server, &format!("{why}; {}", note.says(left)))
            }
            Err(_) => refused(
                server,
                &format!(
                    "{why}; an account for {name} may be there without its password, and is \
                     taken away as soon as the media server lets it"
                ),
            ),
        }
    }

    /// Put an account whose making was cut off right as soon as the server lets it, for as
    /// long as this runs, saying through `narrator` what was left of one.
    pub async fn put_right(&self, server: &dyn Making, narrator: &dyn Narrator) {
        let mut said = String::new();
        loop {
            let now = {
                let _turn = self.turn.lock().await;
                match self.settled(server).await {
                    Ok(None) => String::new(),
                    Ok(Some((note, left))) => note.says(left),
                    Err(why) => {
                        format!("an account whose making was cut off is not put right yet: {why}")
                    }
                }
            };
            if !now.is_empty() && now != said {
                narrator.say(&now).await;
            }
            said = now;
            tokio::time::sleep(EVERY).await;
        }
    }

    async fn making(
        &self,
        server: &dyn Making,
        mut note: Note,
        password: &str,
    ) -> Result<Member, Failure> {
        let made = server.made(&note.name, password).await?;
        note.id = Some(made.id.clone());
        self.noted(server, &note)?;
        server.finished(&made.id, password).await?;
        self.let_go(server)?;
        Ok(Member {
            claimed: true,
            ..made
        })
    }

    /// Put the account noted right: taken away where it is the one noted by its id and
    /// nobody signed in to it, and otherwise switched off, which is answered.
    async fn settled(&self, server: &dyn Making) -> Result<Option<(Note, Left)>, Failure> {
        let Some(mut note) = self.read(server)? else {
            return Ok(None);
        };
        if let Some(left) = note.left {
            return Ok(Some((note, left)));
        }
        let held = server.accounts().await?;
        let found = held.into_iter().find(|member| match &note.id {
            Some(id) => member.id == *id,
            None => same(&member.name, &note.name) && !note.before.contains(&member.id),
        });
        let Some(found) = found else {
            self.let_go(server)?;
            return Ok(None);
        };
        if note.id.is_some() && found.last_seen.is_none() && !found.access.administrator {
            server.taken_away(&found.id).await?;
            self.let_go(server)?;
            return Ok(None);
        }
        let left = if found.access.administrator {
            Left::Administrator
        } else {
            server.switched_off(&found.id).await?;
            Left::Off
        };
        note.left = Some(left);
        self.noted(server, &note)?;
        Ok(Some((note, left)))
    }

    fn read(&self, server: &dyn Making) -> Result<Option<Note>, Failure> {
        self.kept.read().map_err(|why| unkept(server, &why))
    }

    fn noted(&self, server: &dyn Making, note: &Note) -> Result<(), Failure> {
        self.kept.write(note).map_err(|why| unkept(server, &why))
    }

    fn let_go(&self, server: &dyn Making) -> Result<(), Failure> {
        self.kept.let_go().map_err(|why| unkept(server, &why))
    }
}

/// Whether two names are one to a server, which tells them apart whatever their case.
fn same(one: &str, other: &str) -> bool {
    one.to_lowercase() == other.to_lowercase()
}

fn refused(server: &dyn Making, detail: &str) -> Failure {
    Failure::Refused {
        service: server.service().to_owned(),
        detail: detail.to_owned(),
    }
}

fn unkept(server: &dyn Making, why: &str) -> Failure {
    refused(
        server,
        &format!("the note of an account being made could not be kept: {why}"),
    )
}

#[cfg(test)]
mod tests;
