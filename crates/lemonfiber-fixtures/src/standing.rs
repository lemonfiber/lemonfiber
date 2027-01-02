//! An engine and the program that commands it, whose containers stop and start as they are told.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use async_trait::async_trait;
use lemonfiber_ports::docker::{
    Container, Engine, ExecOutput, Failure, Health, Lifecycle, LogLine, LogQuery, Stats,
};
use lemonfiber_ports::process::{Failure as Unran, Output, Runner};
use tokio::sync::mpsc::Receiver;

use crate::support::spoke;

/// Containers that stop and start as they are told, and the commands that told them.
#[derive(Debug, Default)]
pub struct Standing {
    /// Each service's container, whose id is the service's name.
    doing: Mutex<BTreeMap<String, Lifecycle>>,
    /// Each command, by its verb and what it names.
    told: Mutex<Vec<String>>,
    /// Whether a stop does nothing.
    is_stubborn: bool,
    /// Whether the engine does not answer.
    is_silent: bool,
}

impl Standing {
    /// A container of each of `services`, doing `lifecycle`.
    #[must_use]
    pub fn doing(services: &[&str], lifecycle: Lifecycle) -> Self {
        let doing = services
            .iter()
            .map(|service| ((*service).to_owned(), lifecycle))
            .collect();
        Self {
            doing: Mutex::new(doing),
            ..Self::default()
        }
    }

    /// The same containers, on which a stop does nothing.
    #[must_use]
    pub const fn stubborn(mut self) -> Self {
        self.is_stubborn = true;
        self
    }

    /// An engine that does not answer.
    #[must_use]
    pub fn silent() -> Self {
        Self {
            is_silent: true,
            ..Self::default()
        }
    }

    /// Have the container of `service` do `lifecycle`, made where there is none.
    pub fn does(&self, service: &str, lifecycle: Lifecycle) {
        let mut doing = self.doing.lock().unwrap_or_else(PoisonError::into_inner);
        doing.insert(service.to_owned(), lifecycle);
    }

    /// Have `service` keep no container.
    pub fn lost(&self, service: &str) {
        let mut doing = self.doing.lock().unwrap_or_else(PoisonError::into_inner);
        doing.remove(service);
    }

    /// What each command told.
    #[must_use]
    pub fn heard(&self) -> Vec<String> {
        let told = self.told.lock().unwrap_or_else(PoisonError::into_inner);
        told.clone()
    }

    /// What the container of `service` does now.
    #[must_use]
    pub fn of(&self, service: &str) -> Option<Lifecycle> {
        let doing = self.doing.lock().unwrap_or_else(PoisonError::into_inner);
        doing.get(service).copied()
    }

    /// A container of each service, in the project `project`.
    fn listed(&self, project: &str) -> Result<Vec<Container>, Failure> {
        if self.is_silent {
            return Err(Failure::Unreachable {
                reason: "it did not answer".to_owned(),
            });
        }
        let doing = self.doing.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(doing
            .iter()
            .map(|(service, lifecycle)| Container {
                id: service.clone(),
                project: project.to_owned(),
                service: service.clone(),
                lifecycle: *lifecycle,
                health: Health::None,
                published: Vec::new(),
                mounts: Vec::new(),
                exit: None,
                entry: None,
                networks: Vec::new(),
                inside: None,
                image_id: String::new(),
                one_off: false,
            })
            .collect())
    }

    /// Write down the command `argv` is, and do it.
    fn obeyed(&self, argv: &[String]) {
        let named = argv.last().cloned().unwrap_or_default();
        let verb = ["stop", "restart"]
            .into_iter()
            .find(|verb| argv.iter().any(|word| word == verb));
        let verb = verb.unwrap_or("else");
        if let Ok(mut told) = self.told.lock() {
            told.push(format!("{verb} {named}"));
        }
        let after = match verb {
            "stop" if !self.is_stubborn => Some(Lifecycle::Exited),
            "restart" => Some(Lifecycle::Running),
            _ => None,
        };
        if let (Some(after), Ok(mut doing)) = (after, self.doing.lock()) {
            doing.insert(named, after);
        }
    }
}

#[async_trait]
impl Engine for Standing {
    async fn list(&self, project: &str) -> Result<Vec<Container>, Failure> {
        self.listed(project)
    }

    async fn exec(&self, _: &str, _: &[String]) -> Result<ExecOutput, Failure> {
        Err(Failure::Unreachable {
            reason: "nothing is run".to_owned(),
        })
    }

    async fn stats(&self, _: &str) -> Result<Receiver<(String, Stats)>, Failure> {
        Err(Failure::Unreachable {
            reason: "nothing is measured".to_owned(),
        })
    }

    async fn logs(&self, _: &str, _: &[String], _: LogQuery) -> Result<Receiver<LogLine>, Failure> {
        Err(Failure::Unreachable {
            reason: "nothing is logged".to_owned(),
        })
    }
}

#[async_trait]
impl Runner for Standing {
    async fn run(&self, argv: &[String]) -> Result<Output, Unran> {
        self.obeyed(argv);
        Ok(spoke(""))
    }
}
