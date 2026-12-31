use std::time::{Duration, SystemTime};

use lemonfiber_contract::{Handed, Withholding as _};
use lemonfiber_fixtures::scratch::Scratch;

use super::{secrets_in, Stored, CROSSED_AT_MOST, DOUBTED_AT_MOST};
use crate::app::Ctx;
use crate::config::paths::SECRETS;
use crate::test_support::{a_context, env_without_password};

fn keep(env: &Scratch, password: &str) {
    let kept = crate::settings::kept(
        &env.with_file_name(SECRETS),
        &[crate::settings::Keeping {
            name: "usenet-password",
            value: password,
            from: crate::settings::Source::Minted,
            at: 1,
        }],
        &lemonfiber_fixtures::ports::Chance::cycling(),
        &|_| Ok(()),
    );
    assert!(kept.is_ok());
}

/// A context whose store holds `password`, beside the file its environment is read from.
fn keeping(name: &str, password: &str) -> (Scratch, Ctx) {
    let env = env_without_password(name);
    keep(&env, password);
    let mut ctx = a_context().build();
    ctx.settings.env_file = Some(env.to_path_buf());
    (env, ctx)
}

/// `at` written an hour ago.
fn aged(at: &std::path::Path, from: SystemTime) {
    let file = std::fs::File::options().write(true).open(at);
    let written = file.and_then(|file| file.set_modified(from - Duration::from_secs(3600)));
    assert!(written.is_ok());
}

fn said(ctx: &Ctx, words: &str) -> String {
    let mut words = words.to_owned();
    Stored::of(ctx).withhold(vec![&mut words]);
    words
}

/// A value no store holds by chance.
fn a_value(begins: &str) -> String {
    [begins, "0f1e2d3c", "4b5a6978"].concat()
}

#[test]
fn a_value_replaced_since_is_withheld_from_the_next_words_and_so_is_the_one_before() {
    let (first, second) = (a_value("a"), a_value("b"));
    let (env, ctx) = keeping("withholding-replaced", &first);
    aged(&env, SystemTime::now());
    aged(&env.with_file_name(SECRETS), SystemTime::now());
    assert_eq!(said(&ctx, &format!("no to {first}")), "no to <withheld>");
    keep(&env, &second);
    assert_eq!(
        said(&ctx, &format!("{second}, not {first}")),
        "<withheld>, not <withheld>"
    );
}

#[test]
fn a_store_nobody_wrote_since_is_not_read_again() {
    let password = a_value("c");
    let (env, ctx) = keeping("withholding-standing", &password);
    let (secrets, now) = (env.with_file_name(SECRETS), SystemTime::now());
    aged(&env, now);
    aged(&secrets, now);
    let words = format!("no to {password}");
    assert_eq!(said(&ctx, &words), "no to <withheld>");
    let length = std::fs::metadata(&secrets).map_or(0, |found| found.len());
    let unreadable = "x".repeat(usize::try_from(length).unwrap_or(1));
    assert!(std::fs::write(&secrets, unreadable).is_ok());
    aged(&secrets, now);
    assert_eq!(said(&ctx.clone(), &words), "no to <withheld>");
}

#[test]
fn where_the_store_cannot_be_read_the_words_are_withheld_whole() {
    let (env, ctx) = keeping("withholding-unreadable", &a_value("d"));
    assert!(std::fs::write(env.with_file_name(SECRETS), "not a store").is_ok());
    assert_eq!(said(&ctx, "anything at all"), "<withheld>");
}

#[test]
fn a_value_handed_over_is_withheld_by_every_clone_though_no_store_holds_it() {
    let key = a_value("e");
    let ctx = a_context().build();
    let words = format!("Unable to connect with {key} to news.example");
    assert_eq!(said(&ctx, &words), words);
    Stored::of(&ctx).handed(vec![
        Handed::Secret(&key),
        Handed::Doubted(crate::config::TORRENT_USER),
    ]);
    assert_eq!(
        said(&ctx.clone(), &words),
        "Unable to connect with <withheld> to news.example"
    );
    let account = format!("signed in as {}", crate::config::TORRENT_USER);
    assert_eq!(said(&ctx, &account), account);
}

#[test]
fn of_an_address_only_what_may_be_a_secret_is_withheld() {
    let (password, key) = (a_value("f"), a_value("1"));
    let ctx = a_context().build();
    let address = format!("http://someone:{password}@feeds.example/api?t=caps&apikey={key}");
    Stored::of(&ctx).handed(vec![
        Handed::Doubted(&address),
        Handed::Doubted("http://sabnzbd:8080"),
    ]);
    assert_eq!(
        said(
            &ctx,
            &format!("caps of http://sabnzbd:8080 at feeds.example: {key}, {password}")
        ),
        "caps of http://sabnzbd:8080 at feeds.example: <withheld>, <withheld>"
    );
    assert!(secrets_in("a password").is_empty());
}

#[test]
fn a_password_is_withheld_whole_whatever_it_reads_like() {
    for password in ["a://b9c8d7", "ab:cd:ef12", "horse://battery:staple@x/y?z=1"] {
        for handed in [Handed::Secret(password), Handed::Doubted(password)] {
            let ctx = a_context().build();
            Stored::of(&ctx).handed(vec![handed]);
            assert_eq!(
                said(&ctx, &format!("no to {password}.")),
                "no to <withheld>."
            );
        }
    }
}

#[test]
fn a_password_in_an_address_is_withheld_as_it_is_written_and_as_it_is_meant() {
    for (written, meant) in [("ab:cd:ef12", "ab:cd:ef12"), ("p%40ss-word", "p@ss-word")] {
        let ctx = a_context().build();
        let address = format!("https://someone:{written}@feeds.example/api");
        Stored::of(&ctx).handed(vec![Handed::Doubted(&address)]);
        for password in [written, meant] {
            assert_eq!(
                said(&ctx, &format!("no to {password} here")),
                "no to <withheld> here"
            );
        }
    }
}

#[test]
fn words_that_repeat_nothing_are_said_to_be_unchanged() {
    let ctx = a_context().build();
    let mut words = "nothing in it".to_owned();
    assert!(!Stored::of(&ctx).withhold(vec![&mut words]));
    assert_eq!(words, "nothing in it");
}

#[test]
fn an_empty_or_a_short_value_blanks_no_words() {
    let ctx = a_context().build();
    let short = ["", "on", "tv"];
    Stored::of(&ctx).handed(
        short
            .iter()
            .flat_map(|one| [Handed::Secret(one), Handed::Doubted(one)])
            .collect(),
    );
    Stored::of(&ctx).handed(vec![Handed::Doubted(
        "http://:@feeds.example/api?key=&x=on",
    )]);
    ctx.withheld.learned("");
    let words = "the tv category is not on";
    assert_eq!(said(&ctx, words), words);
    assert!(ctx.withheld.certain().is_empty());
    assert_eq!(ctx.withheld.met(), 0);
}

#[test]
fn of_what_crossed_the_oldest_goes_and_what_was_read_from_a_file_never_does() {
    let ctx = a_context().build();
    let learned = a_value("g");
    ctx.withheld.learned(&learned);
    let one = |kind: &str, at: usize| format!("{kind}-{at:04}");
    let stored = Stored::of(&ctx);
    for at in 0..=CROSSED_AT_MOST {
        stored.handed(vec![Handed::Secret(&one("crossed", at))]);
        stored.handed(vec![Handed::Secret(&one("crossed", 1))]);
    }
    for at in 0..=DOUBTED_AT_MOST {
        stored.handed(vec![Handed::Doubted(&one("doubted", at))]);
    }
    assert_eq!(ctx.withheld.certain().len(), 1 + CROSSED_AT_MOST);
    for (is_held, value) in [
        (true, learned),
        (false, one("crossed", 0)),
        (true, one("crossed", 1)),
        (true, one("crossed", CROSSED_AT_MOST)),
        (false, one("doubted", 0)),
        (true, one("doubted", DOUBTED_AT_MOST)),
    ] {
        assert_eq!(said(&ctx, &value) != value, is_held, "{value}");
    }
}

#[test]
fn only_what_is_certain_is_held_for_a_log_or_a_bundle() {
    let ctx = a_context().build();
    let (secret, doubted) = (a_value("h"), a_value("i"));
    Stored::of(&ctx).handed(vec![Handed::Secret(&secret), Handed::Doubted(&doubted)]);
    assert_eq!(
        crate::app::engine::first::withheld::held(&ctx),
        Some(vec![secret])
    );
}
