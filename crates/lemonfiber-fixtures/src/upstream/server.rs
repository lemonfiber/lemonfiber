//! The upstream as a server of somebody's own.

use async_trait::async_trait;
use lemonfiber_ports::service::{
    Answering, Connecting, Failure, FolderSeen, Guessing, LetIn, LetInBy, OwnAccount,
};

use super::Upstream;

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
            guessing: Guessing::LocksNone,
        })
    }
    async fn ask_in(&self) -> Result<Option<String>, Failure> {
        self.tell("ask-in".to_owned());
        Ok(Some("482917".to_owned()))
    }
    async fn let_in(&self, by: &LetInBy, account: &OwnAccount) -> Result<LetIn, Failure> {
        let as_whom = match by {
            LetInBy::Code {} => "the code".to_owned(),
            LetInBy::SigningIn { name, password } => format!("{name} {password}"),
        };
        self.tell(format!(
            "let-in {as_whom} {} {}",
            account.name, account.password
        ));
        Ok(LetIn::Made {
            id: "0a1b".to_owned(),
        })
    }
    async fn sees(&self, folder: &str, mark: &str) -> Result<FolderSeen, Failure> {
        self.tell(format!("sees {folder} {mark}"));
        Ok(FolderSeen {
            seen: true,
            read_by: vec!["Films".to_owned()],
        })
    }
    async fn leave(&self, id: &str) -> Result<(), Failure> {
        self.tell(format!("leave {id}"));
        Ok(())
    }
}
