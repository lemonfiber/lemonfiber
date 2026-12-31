//! Somebody invited going in as a person does: the link of their invitation opened, and a
//! password chosen on its page.

use super::core::{strings_under, Ran};
use super::http;

/// What the page says once a password is set.
const SET: &str = "Your password is set";

/// The personal link `invited`, what an `invite` answered, hands out.
///
/// # Panics
///
/// Where it hands out none.
pub(super) fn link(invited: &Ran) -> String {
    let link = strings_under(&invited.said, "link").into_iter().next();
    assert!(link.is_some(), "no link handed out:\n{}", invited.printed);
    link.unwrap_or_default()
}

/// The password `member` chooses on the page `link` opens.
///
/// # Panics
///
/// Where the link opens no page for them, or the page sets no password, naming neither the
/// link nor the password.
pub(super) fn chosen(link: &str, member: &str) -> String {
    let opened = placed(link);
    assert!(opened.is_some(), "the link names no address and page");
    let Some((at, page)) = opened else {
        return String::new();
    };
    let shown = http::call_at(at, ("GET", page), "", "");
    let theirs = shown
        .is_ok_and(|shown| shown.status == 200 && shown.body.contains(&format!("\"{member}\"")));
    assert!(theirs, "the link opens no page for {member}");
    let password = lemonfiber_fixtures::passwords::a_password();
    let form = format!("password={password}&again={password}");
    let set = http::posted_at(at, &format!("{page}/password"), &form);
    let set = set.is_ok_and(|set| set.status == 200 && set.body.contains(SET));
    assert!(set, "the page sets no password for {member}");
    password
}

/// The address and port `link` is answered at, and the path of its page.
fn placed(link: &str) -> Option<((&str, u16), &str)> {
    let rest = link.strip_prefix("http://")?;
    let (at, _) = rest.split_once('/')?;
    let (address, port) = at.rsplit_once(':')?;
    Some(((address, port.parse().ok()?), rest.get(at.len()..)?))
}

#[test]
fn a_link_is_opened_at_the_address_port_and_page_it_names() {
    assert_eq!(
        placed("http://172.17.0.1:5056/invitation/a"),
        Some((("172.17.0.1", 5056), "/invitation/a"))
    );
    assert_eq!(placed("http://172.17.0.1/invitation/a"), None);
}
