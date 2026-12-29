use async_trait::async_trait;

use super::Emby;
use adapter_kit_jellyfin::library;
use lemonfiber_ports::media::TitleKind;
use lemonfiber_ports::service::{Failure, Library};

#[async_trait]
impl Library for Emby {
    async fn has_item(&self, kind: TitleKind, term: &str) -> Result<bool, Failure> {
        library::has_item(&self.server, kind, term).await
    }

    async fn rescan(&self) -> Result<(), Failure> {
        library::rescan(&self.server).await
    }
}
