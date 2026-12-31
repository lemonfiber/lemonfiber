"""Takes each refusal of `tried` out in turn and requires that the test named for it is red."""
import os
import re
import subprocess
import sys

AT = "crates/lemonfiber-plugin/src/refusing/trying.rs"
NOBODY = "a_secret_nobody_enters_for_the_service_is_not_tried"
URL = "a_request_is_asked_over_https_at_a_name_and_holds_nothing_in_its_url"
SAYS = "a_request_goes_only_where_its_service_says_it_does"
CARRIED = "a_request_goes_only_where_its_services_egress_carries_it"
STARTS = "a_secret_a_service_with_an_egress_needs_to_start_is_not_tried"
OWN = "a_request_presents_its_own_secret_and_no_other_services"
WRITTEN = "a_value_is_written_as_a_header_or_an_object_takes_it"
STATUS = "each_status_says_one_thing_and_is_an_answer"
WITH = "a_secret_is_tried_with_another_of_its_service_whose_request_presents_it"
USER = "!read.username().is_empty() || read.password().is_some()"
OUT = [
    ("a minted secret", "if secret.minted.is() {", "if false {", NOBODY),
    ("a code that lapses", "if secret.lapses_s.is_some() {", "if false {", NOBODY),
    ("a credential for a capability", "service.filter(|_| secret.serves.is_none())", "service", NOBODY),
    ("a credential of another service", 'broken.push(format!( "tries a credential that crosses from {}, which holds it already", secret.of ));', "", NOBODY),
    ("a secret not read", "if !reads(service, &secret.id) {", "if false {", NOBODY),
    ("one needed behind an egress", "if service.egress.is_some() && secret.needed_to_start() {", "if false {", STARTS),
    ("no address", 'return refused("is no address");', "return Ok(String::new());", URL),
    ("not https", 'if read.scheme() != "https" {', "if false {", URL),
    ("a user name", USER, "read.password().is_some()", URL),
    ("a password", USER, "!read.username().is_empty()", URL),
    ("a query", "if read.query().is_some() {", "if false {", URL),
    ("a fragment", "if read.fragment().is_some() {", "if false {", URL),
    ("no DNS name", ".filter(|host| is_host(host))", "", URL),
    ("not written as asked", "if read.as_str() != url && read.as_str().strip_suffix('/') != Some(url) {", "if false {", URL),
    ("a host reaches does not name", ".is_some_and(|said| names(said, host))", ".is_none_or(|_| true)", SAYS),
    ("a host within another name", "word.trim_matches('.').eq_ignore_ascii_case(host)", "word.contains(host)", SAYS),
    ("a host the egress leaves out", ".is_some_and(|egress| !egress.every_host().contains(host))", ".is_some_and(|_| false)", CARRIED),
    ("the secret left out", "if !request.secrets().contains(secret.id.as_str()) {", "if false {", OWN),
    ("what a request names, unread", "if let Err(message) = same_service(manifest, secret, named) {", "if let (Err(message), true) = (same_service(manifest, secret, named), false) {", OWN),
    ("another service's secret", "if other.of == secret.of {", "if other.of == secret.of || !secret.of.is_empty() {", OWN),
    ("a control character", "if text.chars().any(char::is_control) {", "if false {", WRITTEN),
    ("a place not held once", "Presented::Secret(_) if places != 1", "Presented::Secret(_) if places > 9", WRITTEN),
    ("a header name", ".filter(|name| !is_header(name))", ".filter(|name| !is_header(name) && name.len() > 99)", WRITTEN),
    ("an empty header name", "!name.is_empty() && name .bytes()", "name.bytes()", WRITTEN),
    ("an empty list", ".filter(|(_, statuses)| statuses.is_empty())", ".filter(|(_, statuses)| statuses.len() > 99)", STATUS),
    ("a status in both", ".filter(|status| request.refused.contains(status))", ".filter(|status| **status > 999 && request.refused.contains(status))", STATUS),
    ("a redirect", "if REDIRECTS.contains(status) {", "if false {", STATUS),
    ("a status outside", "} else if !STATUSES.contains(status) {", "} else if false {", STATUS),
    ("with itself", "if with == secret.id {", "if false {", WITH),
    ("with one not of this service", "Err(message) => return vec![message],", "Err(_) => return Vec::new(),", WITH),
    ("with one that leaves it out", "Some(Tried::Asked(request)) if request.secrets().contains(secret.id.as_str()) =>", "Some(Tried::Asked(request)) if request.secrets().len() < 99 =>", WITH),
    ("with one that has no request", 'vec![format!("is tried with {with}, which declares no request")]', "Vec::new()", WITH),
]


def put(text, out, new):
    """`text` with `out` written as `new`, white space apart, where it stands there once."""
    pattern = r"\s*".join(re.escape(part) for part in out.split())
    found = len(re.findall(pattern, text))
    if found != 1:
        sys.exit(f"{out!r} stands {found} times")
    return re.sub(pattern, lambda _: new, text)


def main():
    """Every refusal in turn; ends red naming those whose test stays green."""
    with open(AT) as file:
        whole = file.read()
    mutants = [(what, put(whole, out, new), test) for what, out, new, test in OUT]
    if sys.argv[1:] == ["--read"]:
        print(f"{len(mutants)} refusals, each found once")
        return
    kept = []
    for what, text, test in mutants:
        with open(AT, "w") as file:
            file.write(text)
        ran = subprocess.run(
            ["cargo", "test", "--locked", "-p", "lemonfiber-plugin", "--lib", "refusing::trying::"],
            capture_output=True, text=True, env={**os.environ, "RUSTFLAGS": "-Awarnings"},
        )
        said = ran.stdout + ran.stderr
        red = f"refusing::trying::tests::{test} ... FAILED" in said
        print(f"{'red' if red else 'NOT RED'}: {what} ({test})", flush=True)
        if not red:
            print(said[-3000:])
            kept.append(what)
    with open(AT, "w") as file:
        file.write(whole)
    if kept:
        sys.exit(f"without its refusal the test stays green or does not compile: {kept}")


main()
