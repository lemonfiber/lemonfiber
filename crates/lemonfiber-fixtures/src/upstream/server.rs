//! The upstream as a server of somebody's own.

use async_trait::async_trait;
use lemonfiber_ports::service::{
    Answering, ApprovalCode, Connecting, Failure, FolderSeen, Guessing, LetIn, LetInBy, OwnAccount,
};

use super::Upstream;

/// How its owner let lemonfiber in, as it is written down.
fn by_whom(by: &LetInBy) -> String {
    match by {
        LetInBy::Code {} => "the code".to_owned(),
        LetInBy::SigningIn { name, password } => format!("{name} {password}"),
    }
}

#[async_trait]
impl Connecting for Upstream {
    async fn who(&self) -> Result<Answering, Failure> {
        self.tell("who".to_owned());
        Ok(Answering {
            id: "4815162342".to_owned(),
            name: "Living room".to_owned(),
            version: "10.11.11".to_owned(),
            supported: true,
            set_up: true,
        })
    }
    async fn guessing(&self, version: &str) -> Result<Guessing, Failure> {
        self.tell(format!("guessing {version}"));
        Ok(Guessing::LocksNone)
    }
    async fn ask_in(&self) -> Result<Option<ApprovalCode>, Failure> {
        self.tell("ask-in".to_owned());
        Ok(Some(ApprovalCode {
            code: "482917".to_owned(),
            lasts_s: 600,
        }))
    }
    async fn let_in(&self, by: &LetInBy, account: &OwnAccount) -> Result<LetIn, Failure> {
        self.tell(format!(
            "let-in {} {} {}",
            by_whom(by),
            account.name,
            account.password
        ));
        Ok(LetIn::Made {
            id: "0a1b".to_owned(),
        })
    }
    async fn sees(&self, folder: &str, entry: &str) -> Result<FolderSeen, Failure> {
        self.tell(format!("sees {folder} {entry}"));
        Ok(FolderSeen {
            seen: true,
            read_by: vec!["Films".to_owned()],
            exactly: true,
        })
    }
    async fn leave(&self, id: &str) -> Result<(), Failure> {
        self.tell(format!("leave {id}"));
        Ok(())
    }
}
