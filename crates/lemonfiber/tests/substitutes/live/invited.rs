//! Somebody invited going in as a person does: the link of their invitation opened, and a
//! password chosen on its page.

use super::core::{Ran, strings_under};
use super::http;

/// What the page is headed once a password is set.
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
/// Where the link opens no page for them, or the page sets no password, with what it is headed
/// then, naming neither the link nor the password.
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
    let answered = http::posted_at(at, &format!("{page}/password"), &form);
    let body = answered.map(|answered| answered.body).unwrap_or_default();
    assert_eq!(headed(&body), Some(SET), "choosing a password for {member}");
    password
}

/// What `page` is headed.
fn headed(page: &str) -> Option<&str> {
    let (_, after) = page.split_once("<h1>")?;
    after.split_once("</h1>").map(|(heading, _)| heading)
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

#[test]
fn a_page_is_headed_by_its_first_heading() {
    assert_eq!(
        headed("<main><h1>Your invitation</h1><p>a</p>"),
        Some("Your invitation")
    );
    assert_eq!(headed("no page"), None);
}
