use crate::app::Ctx;
use crate::config::paths::PLUGINS;
use crate::plugin::Register;
use crate::ports::media::Kind;
use crate::ports::service::{CuratorId, FoundItem};
use crate::test_support::a_context;
use crate::test_support::adapted::answered;
use crate::test_support::curators::{self, TELEVISION};
use crate::test_support::subtitles;
use lemonfiber_contract::capabilities::subtitles::fetch;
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

/// The stack `name`, its finder one from before `subtitles.fetch` took a curator's id as text.
pub(super) fn older(name: &str) -> Ctx {
    let ctx = stack(name);
    let env = ctx.settings.env_file.as_deref();
    let kept = env.map(|env| env.with_file_name(PLUGINS));
    let held = kept
        .as_deref()
        .and_then(|at| std::fs::read_to_string(at).ok());
    let held = held.and_then(|text| Register::parse(&text).ok());
    let older = held.and_then(|mut held| {
        held.changing(subtitles::PLUGIN, |installed| {
            for placed in &mut installed.services {
                if placed.service == subtitles::ADAPTER {
                    let minor = super::SUBTITLE_TEXT_IDS - 1;
                    placed.speaks = vec![lemonfiber_contract::spoken_at(
                        fetch::CAPABILITY,
                        fetch::MAJOR,
                        minor,
                    )];
                }
            }
        });
        held.to_json()
    });
    let written = kept.zip(older).map(|(at, text)| std::fs::write(at, text));
    assert!(written.is_some_and(|done| done.is_ok()), "an older finder");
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
