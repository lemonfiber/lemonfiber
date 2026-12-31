//! A media server by the media it serves.

/// [`super::a_contracted_media_server`], serving `media`.
pub(crate) fn a_media_server_of(media: &[&str]) -> crate::plugin::Installed {
    let mut installed = super::a_contracted_media_server(None);
    for placed in &mut installed.services {
        placed.media_types = media.iter().map(|one| (*one).to_owned()).collect();
    }
    installed
}
