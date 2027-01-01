//! The other places somebody signs in at: the request service, at the address it publishes and
//! under its household name, and the household's address under its own.

use std::io::Write as _;
use std::process::{Command, Stdio};

use super::super::applied::{hostname_of, tls_port, DOMAIN};
use super::super::core::Core;
use super::super::{invited, published, step, MEMBER};
use super::{presenting, Behind};

/// The request service, and where it takes an account of the media server.
const REQUESTS: (&str, &str) = ("seerr", "/api/v1/auth/jellyfin");

/// The guard of the household's streams, and where the server behind it takes an account.
const WATCHES: (&str, &str) = ("door", "/Users/AuthenticateByName");

/// Who is invited, one for each place, so nobody's account gathers what another place refused.
const INVITED: [&str; 3] = [MEMBER, "beside", "later"];

/// A place somebody signs in at.
#[derive(Debug)]
struct Place {
    /// Where the name and the password are sent.
    url: String,
    /// What `curl` is told to reach it and to be answered.
    args: Vec<String>,
    /// What the name and the password are sent as.
    fields: [&'static str; 2],
}

impl Place {
    /// The status `member` is answered with, giving `word` as their password.
    ///
    /// # Errors
    ///
    /// Why nothing was answered.
    fn answers(&self, member: &str, word: &str) -> Result<u16, String> {
        let [name, password] = self.fields;
        let body = serde_json::json!({ (name): member, (password): word }).to_string();
        let mut asking = Command::new("curl")
            .args(["--silent", "--show-error", "--insecure"])
            .args(["--max-time", "60", "--output", "/dev/null"])
            .args(["--write-out", "%{http_code}"])
            .args(["--header", "Content-Type: application/json"])
            .args(["--data", "@-"])
            .args(&self.args)
            .arg(&self.url)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|why| format!("curl: {why}"))?;
        if let Some(mut stdin) = asking.stdin.take() {
            stdin
                .write_all(body.as_bytes())
                .map_err(|why| format!("curl: {why}"))?;
        }
        let answered = asking
            .wait_with_output()
            .map_err(|why| format!("curl: {why}"))?;
        if !answered.status.success() {
            return Err(String::from_utf8_lossy(&answered.stderr).into_owned());
        }
        let status = String::from_utf8_lossy(&answered.stdout).into_owned();
        status.trim().parse().map_err(|_| status)
    }

    /// Hold it to refusing `member` without a password, `when`.
    fn refuses(&self, member: &str, when: &str) {
        let status = self.answers(member, "");
        println!("{} without a password, {when}: {status:?}", self.url);
        assert!(
            matches!(status, Ok(400..=499)),
            "{} without a password, {when}: {status:?}",
            self.url
        );
    }
}

/// The household service of the bundle's `plugin` under its household name, asked for `path`
/// through the port `at` the proxy serves TLS on at `household`, with what `curl` is told to
/// find it there.
fn fronted(
    (plugin, path): (&str, &str),
    at: u16,
    household: &str,
) -> Option<(String, [String; 2])> {
    let name = format!("{}.{DOMAIN}", hostname_of(plugin)?);
    let found = format!("{name}:{at}:{household}");
    let url = format!("https://{name}:{at}{path}");
    Some((url, ["--resolve".to_owned(), found]))
}

/// Hold each of those places of the stack `core` runs with `forms`, the household reaching it at
/// `household` and through the bundle's `proxy`, to refusing somebody invited who gives no
/// password, before they chose one and after, and to signing them in with the one they chose.
///
/// # Panics
///
/// At the first of those that is not so, or where a place is not declared.
pub fn refused_elsewhere(core: &Core, (forms, household): (&[&str], &str), proxy: &str) {
    let presented = Behind::of(core, forms, &[])
        .and_then(|behind| behind.presented(core, INVITED[0]))
        .map(|presented| presenting(presented, "").trim_end().to_owned());
    let (requests, tls) = (published(REQUESTS.0, REQUESTS.0), tls_port(proxy));
    let named = |which| fronted(which, tls?, household);
    let found = (presented, requests, named(REQUESTS), named(WATCHES));
    let (Some(presented), Some(requests), Some(asked), Some(watched)) = found else {
        unreachable!("a place somebody signs in at is not declared");
    };
    let own = ["username", "password"];
    let places = [
        Place {
            url: format!("http://{household}:{requests}{}", REQUESTS.1),
            args: Vec::new(),
            fields: own,
        },
        Place {
            url: asked.0,
            args: asked.1.to_vec(),
            fields: own,
        },
        Place {
            url: watched.0,
            args: [watched.1.to_vec(), vec!["--header".to_owned(), presented]].concat(),
            fields: ["Username", "Pw"],
        },
    ];
    for (place, member) in places.iter().zip(INVITED) {
        let answered = core.run(&["invite", member], "");
        step(&answered, "invite");
        place.refuses(member, "before one was chosen");
        let chosen = invited::chosen(&invited::link(&answered), member);
        assert_eq!(place.answers(member, &chosen), Ok(200), "{}", place.url);
        place.refuses(member, "once one was chosen");
    }
}
