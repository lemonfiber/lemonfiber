use std::sync::Arc;

use async_trait::async_trait;

use super::{OwnFoldersCheck, Seeing, CHECK};
use crate::doctor::{Category, Check, Finding, Verdict};
use crate::error::codes::connect::FOLDER_NOT_SEEN;
use crate::model::{ConnectionFolder, FolderSight};

fn folder(seen: FolderSight, libraries: &[&str]) -> ConnectionFolder {
    ConnectionFolder {
        path: "/srv/media/movies".to_owned(),
        there: "/media/movies".to_owned(),
        seen,
        libraries: libraries.iter().map(|name| (*name).to_owned()).collect(),
        compared_exactly: true,
    }
}

/// A server that answers these folders.
struct Told(Vec<ConnectionFolder>);

#[async_trait]
impl Seeing for Told {
    async fn folders(&self) -> Vec<ConnectionFolder> {
        self.0.clone()
    }
}

async fn ran(folders: Vec<ConnectionFolder>) -> Vec<Finding> {
    let check = OwnFoldersCheck::new(Some(("media".to_owned(), Arc::new(Told(folders)))));
    assert_eq!(check.category(), Category::Services);
    check.run().await
}

#[tokio::test]
async fn nothing_is_asked_where_none_is_connected_or_the_stack_keeps_no_folder() {
    let none = OwnFoldersCheck::new(None).run().await;
    for found in [none, ran(Vec::new()).await] {
        assert!(found.len() == 1 && found.iter().all(|one| one.check == CHECK));
        assert!(found
            .iter()
            .all(|one| matches!(one.verdict, Verdict::Skipped { .. })));
    }
}

#[tokio::test]
async fn each_of_the_four_is_told_apart_and_only_one_reads_as_not_seen() {
    let found = ran(vec![
        folder(FolderSight::Seen, &["Films"]),
        folder(FolderSight::Seen, &[]),
        folder(FolderSight::NotSeen, &[]),
        folder(FolderSight::Empty, &[]),
        folder(FolderSight::NotAsked, &[]),
    ])
    .await;

    assert!(found
        .iter()
        .all(|one| one.check == "services.own-folders.movies"));
    let verdicts: Vec<Verdict> = found.into_iter().map(|one| one.verdict).collect();
    assert!(matches!(
        verdicts.as_slice(),
        [
            Verdict::Pass { note: Some(read) },
            Verdict::Pass { note: Some(unread) },
            Verdict::Warn(problem),
            Verdict::Skipped { reason: empty },
            Verdict::Unverified { reason: silent, .. },
        ] if read.contains("by Films")
            && unread.contains("no library")
            && unread.contains("compared exactly")
            && problem.code == FOLDER_NOT_SEEN
            && problem.meaning.contains("/media/movies")
            && empty.contains("holds no file yet")
            && silent.contains("was not asked")
    ));
}

#[test]
fn nothing_is_said_of_exact_paths_where_the_server_says_its_system() {
    let said = ConnectionFolder {
        compared_exactly: false,
        ..folder(FolderSight::Seen, &[])
    };
    assert_eq!(said.as_written(), "");
}
