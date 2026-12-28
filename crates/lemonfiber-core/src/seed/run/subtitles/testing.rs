use crate::app::Ctx;
use crate::ports::media::Kind;
use crate::ports::service::{CuratorId, FoundItem};
use crate::test_support::a_context;
use crate::test_support::adapted::answered;
use crate::test_support::curators::{self, TELEVISION};
use crate::test_support::subtitles;
use lemonfiber_fixtures::http::Answer;

pub(super) fn items(held: &[i64]) -> Answer {
    found(held, Some(true))
}

pub(super) fn found(held: &[i64], has_file: Option<bool>) -> Answer {
    let found: Vec<FoundItem> = held
        .iter()
        .map(|id| FoundItem {
            id: CuratorId::integer(*id),
            title: format!("title {id}"),
            year: None,
            monitored: true,
            has_file,
            reference: None,
        })
        .collect();
    answered(&found)
}

pub(super) fn stack(name: &str) -> Ctx {
    curators::reaching(scratch(name), &[TELEVISION, subtitles::MOVED])
}

pub(super) fn older(name: &str) -> Ctx {
    let ctx = stack(name);
    subtitles::MOVED.speaking(&ctx, "subtitles.fetch@1");
    ctx
}

pub(super) fn unwatching(name: &str) -> Ctx {
    curators::reaching(scratch(name), &[subtitles::MOVED])
}

fn scratch(name: &str) -> Ctx {
    let dir_scratch = lemonfiber_fixtures::scratch::Scratch::named(name);
    let dir = dir_scratch.to_path_buf();
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
    let env = dir.join(".env");
    let _ = std::fs::write(&env, "");
    let mut ctx = a_context().holding(dir_scratch).build();
    ctx.settings.env_file = Some(env);
    ctx.settings.stack_dir = Some(dir.join("data").join("stack"));
    ctx
}

pub(crate) fn television_at(ctx: &Ctx) -> (String, u16) {
    let found = crate::seed::run::settled_fillers(ctx).and_then(|fillers| {
        super::watching(&fillers)
            .into_iter()
            .flat_map(|one| one.curators)
            .find_map(|(_, which, at)| (which == Kind::Tv).then(|| (at.host.clone(), at.port)))
    });
    assert!(found.is_some(), "the finder watches no television curator");
    found.unwrap_or_default()
}
