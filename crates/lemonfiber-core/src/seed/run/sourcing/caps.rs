//! The categories the operator's indexer serves, read from its own `t=caps` answer.
//!
//! Read only where the operator lets lemonfiber reach the indexer, with the key the
//! indexer takes. Nothing it answers is guessed at: an answer that names no category, or
//! is not its categories at all, hands nothing on. The key never reaches a report: what
//! the transport or the indexer says is put through the same withholding every service's
//! words are, with the key itself taken out first.

use crate::config::REACH_INDEXER_KEY;
use crate::ports::http::{Method, Request};
use crate::seed::State;

use super::Ctx;

#[cfg(test)]
mod tests;

/// The categories the indexer at `url` serves, asked with `key`, or what asking came to.
pub(super) async fn categories(ctx: &Ctx, url: &str, key: &str) -> Result<Vec<u32>, State> {
    if let Some((setting, value)) = ctx.settings.reaching.held_by(REACH_INDEXER_KEY) {
        return Err(State::Unmatched {
            reason: format!(
                "reaching your indexer is switched off by {setting}, so the categories it \
                 serves cannot be read and it is not handed to the indexer search; \
                 lemonfiber config set {setting} {value} lets it be read"
            ),
        });
    }
    let Ok(mut asked) = url::Url::parse(url) else {
        return Err(State::Failed {
            detail: "your indexer's address is not one that can be asked".to_owned(),
        });
    };
    asked
        .query_pairs_mut()
        .append_pair("t", "caps")
        .append_pair("apikey", key);
    let request = Request {
        method: Method::Get,
        url: asked.into(),
        headers: Vec::new(),
        body: None,
        pinned: None,
        deadline: None,
    };
    match ctx.seams.http.send(&request).await {
        Err(unreachable) => Err(State::Skipped {
            reason: format!(
                "your indexer could not be asked the categories it serves, so it is not handed \
                 to the indexer search; a later run will try again: {}",
                scrubbed(&unreachable.reason, key)
            ),
        }),
        Ok(response) => read(response.status, &response.body).map_err(|why| State::Failed {
            detail: format!(
                "your indexer is not handed to the indexer search: {}",
                scrubbed(&why, key)
            ),
        }),
    }
}

/// `said` as a report may carry it: `key` taken out, then withheld as every service's
/// words are.
fn scrubbed(said: &str, key: &str) -> String {
    crate::config::store::withheld_text(&said.replace(key, crate::config::store::REDACTED))
}

/// The categories a `t=caps` answer names, each by number, every category and every
/// subcategory once, or why it names none.
fn read(status: u16, body: &str) -> Result<Vec<u32>, String> {
    if let Some(code) = crate::validate::error_attr(body, "code") {
        let said = crate::validate::error_attr(body, "description")
            .unwrap_or_else(|| "no reason given".to_owned());
        return Err(format!(
            "it refused to say the categories it serves ({code}: {said})"
        ));
    }
    if !(200..300).contains(&status) {
        return Err(format!(
            "it answered {status} when asked the categories it serves"
        ));
    }
    let lower = body.to_ascii_lowercase();
    if !lower.contains("<caps") {
        return Err("it answered, but not with the categories it serves".to_owned());
    }
    let mut categories: Vec<u32> = ["<category", "<subcat"]
        .into_iter()
        .flat_map(|opening| tags(&lower, opening))
        .filter_map(id)
        .collect();
    categories.sort_unstable();
    categories.dedup();
    if categories.is_empty() {
        return Err("it names no category it serves".to_owned());
    }
    Ok(categories)
}

/// Every tag in `body` that `opening` begins, up to its closing `>`.
fn tags<'a>(body: &'a str, opening: &'a str) -> impl Iterator<Item = &'a str> + 'a {
    body.match_indices(opening).filter_map(move |(at, _)| {
        let tag = body.get(at + opening.len()..)?;
        let ends = tag.find('>')?;
        tag.get(..ends)
            .filter(|attributes| attributes.starts_with(char::is_whitespace))
    })
}

/// The number the `id` attribute of a tag's `attributes` holds, where it holds one.
fn id(attributes: &str) -> Option<u32> {
    attributes.match_indices("id").find_map(|(at, _)| {
        if !attributes.get(..at)?.ends_with(char::is_whitespace) {
            return None;
        }
        let value = attributes
            .get(at + 2..)?
            .trim_start()
            .strip_prefix('=')?
            .trim_start();
        let quote = value
            .chars()
            .next()
            .filter(|one| matches!(one, '"' | '\''))?;
        let rest = value.get(1..)?;
        rest.get(..rest.find(quote)?)?.trim().parse().ok()
    })
}
