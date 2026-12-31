//! A second egress guard put beside the bundle's while a torrent is coming down. The client
//! runs only inside the one guard chosen for it: with none chosen it is stopped, and with one
//! chosen it goes on with the same download inside that guard's network. The torrent's only
//! source is a server of this run, which sends slowly until it is let go and keeps the address
//! each connection to it came from, so where every byte left is known.

use std::collections::BTreeMap;
use std::io::{Read as _, Write as _};
use std::net::{IpAddr, TcpListener, TcpStream};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use super::core::{strings_under, Core};
use super::guarding::{docker, in_peer, outward, read_up, torrent_client, Peer, UP_WITHIN};
use super::starting::{brought_up, substituted, Told};
use super::{container, data_location, step, waited, Substitution, TORRENT};

const FIRST: &str = "gluetun";
const SECOND: &str = "wireguard";
const CAPABILITY: &str = "network.egress-guard";
const FIRST_ADDRESS: &str = "10.99.0.2";
const SECOND_ADDRESS: &str = "10.99.0.3";

/// Another guard the peer knows by a key and an address of its own.
const ALSO_KNOWN: &str = r#"set -eu
umask 077
wg genkey > /second.key
wg set wg0 peer "$(wg pubkey < /second.key)" allowed-ips 10.99.0.3/32 persistent-keepalive 25
iptables -t nat -A POSTROUTING -s 10.99.0.3/32 ! -o wg0 -j MASQUERADE
cat /second.key
"#;

const NAME: &str = "held.bin";
const FOLDER: &str = "held";
const PIECE: usize = 262_144;
const PIECES: usize = 256;
const SIZE: usize = PIECE * PIECES;
const FILLED: u8 = b'l';
const HASH: &str = "6e7c32e2981fb2ccbae1431c18783ce8f0e45367";
const SENT_AT_ONCE: usize = 16_384;
const BETWEEN: Duration = Duration::from_millis(250);

/// How much is down before anything is changed.
const UNDERWAY: u64 = 3 * 1024 * 1024;

const COMES_WITHIN: Duration = Duration::from_secs(5 * 60);
/// How long what was on its way to a client that stopped takes to be refused.
const SETTLES: Duration = Duration::from_secs(5);
const QUIET_FOR: Duration = Duration::from_secs(45);

/// Signs in to the client from inside its own container, its account read from standard input,
/// and asks it for `$1` with the form `$2` where there is one.
const ASKED: &str = r#"set -eu
umask 077
D=$(mktemp -d)
trap 'rm -rf "$D"' EXIT
IFS= read -r NAME
IFS= read -r WORD
printf %s "$NAME" > "$D/n"
printf %s "$WORD" > "$D/w"
AT=http://localhost:8081/api/v2
curl -s -o /dev/null -c "$D/jar" --data-urlencode "username@$D/n" --data-urlencode "password@$D/w" "$AT/auth/login"
if [ -n "${2:-}" ]; then curl -sf -b "$D/jar" --data "$2" "$AT/$1"; else curl -sf -b "$D/jar" "$AT/$1"; fi
"#;

/// As [`ASKED`], for Transmission: its RPC sent `$1`.
const CALLED: &str = r#"set -eu
umask 077
D=$(mktemp -d)
trap 'rm -rf "$D"' EXIT
IFS= read -r NAME
IFS= read -r WORD
printf 'user = "%s:%s"\n' "$NAME" "$WORD" > "$D/k"
AT=http://localhost:9091/transmission/rpc
ID=$(curl -s -o /dev/null -D - -K "$D/k" "$AT" | tr -d '\r' | sed -n 's/^[Xx]-[Tt]ransmission-[Ss]ession-[Ii]d: //p')
curl -sf -K "$D/k" -H "X-Transmission-Session-Id: $ID" --data "$1" "$AT"
"#;

/// The other torrent client.
const OTHER: &str = "transmission";

/// The torrent's one source.
struct Source {
    port: u16,
    let_go: Arc<AtomicBool>,
    sent: Arc<Mutex<BTreeMap<IpAddr, u64>>>,
}

impl Source {
    fn serving(host: &str) -> Result<Self, String> {
        let listener = TcpListener::bind(("0.0.0.0", 0)).map_err(|why| why.to_string())?;
        let port = listener.local_addr().map_err(|why| why.to_string())?.port();
        let torrent = Arc::new(torrent(&format!("http://{host}:{port}/{NAME}")));
        let let_go = Arc::new(AtomicBool::new(false));
        let sent = Arc::new(Mutex::new(BTreeMap::new()));
        let (going, kept) = (Arc::clone(&let_go), Arc::clone(&sent));
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (torrent, going, kept) =
                    (Arc::clone(&torrent), Arc::clone(&going), Arc::clone(&kept));
                std::thread::spawn(move || {
                    let _ = answering(stream, &torrent, &going, &kept);
                });
            }
        });
        Ok(Self { port, let_go, sent })
    }

    /// How much each address was sent, one that only connected included.
    fn sent(&self) -> BTreeMap<IpAddr, u64> {
        self.sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn all(&self) -> u64 {
        self.sent().values().sum()
    }
}

/// Answer every request on `stream`.
fn answering(
    mut stream: TcpStream,
    torrent: &[u8],
    let_go: &AtomicBool,
    sent: &Mutex<BTreeMap<IpAddr, u64>>,
) -> std::io::Result<()> {
    let from = stream.peer_addr()?.ip();
    let count = |bytes: usize| {
        let mut sent = sent.lock().unwrap_or_else(PoisonError::into_inner);
        *sent.entry(from).or_default() += u64::try_from(bytes).unwrap_or_default();
    };
    count(0);
    stream.set_read_timeout(Some(Duration::from_secs(600)))?;
    loop {
        let mut head = Vec::new();
        let mut one = [0; 1];
        while !head.ends_with(b"\r\n\r\n") {
            if stream.read(&mut one)? == 0 {
                return Ok(());
            }
            head.extend(one);
        }
        let head = String::from_utf8_lossy(&head).to_lowercase();
        if head.starts_with("get /arm.torrent") {
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/x-bittorrent\r\nContent-Length: {}\r\n\r\n",
                torrent.len()
            )?;
            stream.write_all(torrent)?;
            continue;
        }
        let asked = head
            .lines()
            .find_map(|line| line.strip_prefix("range: bytes="))
            .and_then(|range| range.trim().split_once('-'))
            .map(|(first, last)| {
                (
                    first.parse().unwrap_or(0),
                    last.parse().unwrap_or(SIZE - 1).min(SIZE - 1),
                )
            });
        let (first, last): (usize, usize) = asked.unwrap_or((0, SIZE - 1));
        let status = if asked.is_some() {
            format!("206 Partial Content\r\nContent-Range: bytes {first}-{last}/{SIZE}")
        } else {
            "200 OK".to_owned()
        };
        let mut left = (last + 1).saturating_sub(first);
        write!(
            stream,
            "HTTP/1.1 {status}\r\nAccept-Ranges: bytes\r\nContent-Type: application/octet-stream\r\nContent-Length: {left}\r\n\r\n"
        )?;
        while left > 0 {
            let now = left.min(SENT_AT_ONCE);
            stream.write_all(&vec![FILLED; now])?;
            count(now);
            left -= now;
            if !let_go.load(Ordering::SeqCst) {
                std::thread::sleep(BETWEEN);
            }
        }
    }
}

/// The torrent of one file whose every piece is the same, taken from `seed` alone.
fn torrent(seed: &str) -> Vec<u8> {
    let hash: Vec<u8> = (0..HASH.len())
        .step_by(2)
        .filter_map(|at| u8::from_str_radix(HASH.get(at..at + 2)?, 16).ok())
        .collect();
    let mut file = format!(
        "d4:infod6:lengthi{SIZE}e4:name{}:{NAME}12:piece lengthi{PIECE}e6:pieces{}:",
        NAME.len(),
        hash.len() * PIECES
    )
    .into_bytes();
    for _ in 0..PIECES {
        file.extend(&hash);
    }
    file.extend(format!("e8:url-list{}:{seed}e", seed.len()).into_bytes());
    file
}

/// The client's account, by its two lines, withheld wherever anything is printed.
fn account(core: &Core, client: &str) -> String {
    let [name, word] = ["upstream-username", "upstream-password"].map(|one| {
        core.run(
            &[
                "credentials",
                "--reveal",
                &format!("{client}:{one}"),
                "--confirm",
            ],
            "",
        )
        .said
        .pointer("/data/revealed/value")
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_owned()
    });
    assert!(
        !name.is_empty() && !word.is_empty(),
        "the client's account is not revealed"
    );
    format!("{name}\n{word}\n")
}

/// What `client` answers for `path`, sent `form` where there is one.
fn told(client: &str, account: &str, path: &str, form: &str) -> Result<String, String> {
    let mut child = Command::new("docker")
        .args([
            "exec",
            "-i",
            &container(client),
            "sh",
            "-c",
            if client == OTHER { CALLED } else { ASKED },
            "asked",
            path,
            form,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|why| why.to_string())?;
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(account.as_bytes());
    }
    let ran = child.wait_with_output().map_err(|why| why.to_string())?;
    if ran.status.success() {
        Ok(String::from_utf8_lossy(&ran.stdout).into_owned())
    } else {
        Err(format!(
            "{path}: {} {}",
            ran.status,
            String::from_utf8_lossy(&ran.stderr)
        ))
    }
}

/// How much of the torrent `client` holds, and what it says it is doing with it.
fn down(client: &str, account: &str) -> Option<(u64, String)> {
    if client == OTHER {
        let asked = r#"{"method":"torrent-get","arguments":{"fields":["name","haveValid","haveUnchecked","status","errorString"]}}"#;
        let answered = told(client, account, asked, "").ok()?;
        let answered: serde_json::Value = serde_json::from_str(&answered).ok()?;
        let one = answered.pointer("/arguments/torrents/0")?;
        return Some((
            one.get("haveValid")?.as_u64()? + one.get("haveUnchecked")?.as_u64()?,
            format!("{} {}", one.get("status")?, one.get("errorString")?),
        ));
    }
    let listed = told(client, account, "torrents/info", "").ok()?;
    let listed: serde_json::Value = serde_json::from_str(&listed).ok()?;
    let one = listed
        .as_array()?
        .iter()
        .find(|one| one.get("name").and_then(serde_json::Value::as_str) == Some(NAME))?;
    Some((
        one.get("completed")?.as_u64()?,
        one.get("state")?.as_str()?.to_owned(),
    ))
}

fn runs(service: &str) -> bool {
    docker(&["inspect", "-f", "{{.State.Running}}", &container(service)]).as_deref() == Ok("true")
}

/// The network `client` runs in, and each one the engine has it on.
fn standing_in(client: &str) -> String {
    let template = "{{.HostConfig.NetworkMode}}, on {{range $name, $_ := .NetworkSettings.Networks}}{{$name}} {{end}}";
    docker(&["inspect", "-f", template, &container(client)]).unwrap_or_else(|why| why)
}

/// `client` held to running in the network of `guard`.
fn inside(client: &str, guard: &str) {
    let mode = docker(&[
        "inspect",
        "-f",
        "{{.HostConfig.NetworkMode}}",
        &container(client),
    ]);
    let id = docker(&["inspect", "-f", "{{.Id}}", &container(guard)]);
    println!("{client}: {mode:?}; {guard}: {id:?}");
    assert!(
        matches!((&mode, &id), (Ok(mode), Ok(id)) if *mode == format!("container:{id}")),
        "{client} runs elsewhere than in {guard}"
    );
}

/// `client` held to standing still, and nothing sent to anybody, for [`QUIET_FOR`].
fn still(client: &str, source: &Source, when: &str) {
    if runs(client) {
        let before = source.sent();
        std::thread::sleep(SETTLES);
        println!(
            "{when}: {client} runs in {}; sent {before:?}, then {:?}",
            standing_in(client),
            source.sent()
        );
    }
    assert!(!runs(client), "{when}: {client} runs");
    std::thread::sleep(SETTLES);
    let before = source.sent();
    assert!(
        !waited(QUIET_FOR, || runs(client) || source.sent() != before),
        "{when}: {client} runs: {}; {before:?} became {:?}",
        runs(client),
        source.sent()
    );
}

/// `client` held to having gone on with the `before` bytes it held when `sent` had been sent,
/// rather than starting over: what it holds now.
fn went_on(client: &str, account: &str, source: &Source, (before, sent): (u64, u64)) -> u64 {
    let mut now = 0;
    let there = waited(COMES_WITHIN, || {
        now = down(client, account).map_or(0, |(held, _)| held);
        now >= before
    });
    let since = source.all() - sent;
    println!("held {before} before, {now} after, sent {since} since");
    assert!(there, "{client} holds {now} of the {before} it held");
    assert!(
        since < before,
        "{client} was sent {since} again to hold {before}"
    );
    assert!(
        waited(COMES_WITHIN, || down(client, account)
            .is_some_and(|(held, _)| held > now)),
        "{client} does not go on: {:?}",
        down(client, account)
    );
    now
}

/// `address` held to being the only one sent anything, or connecting, since `before`.
fn only(source: &Source, before: &BTreeMap<IpAddr, u64>, address: &str) {
    let now = source.sent();
    let since: Vec<String> = now
        .iter()
        .filter(|(from, bytes)| before.get(from) != Some(bytes))
        .map(|(from, _)| from.to_string())
        .collect();
    println!("sent through {since:?}");
    assert_eq!(since, [address], "{now:?}");
}

/// The folder of this machine `client` finds under its data directory, by the path it knows it by.
fn kept_in(client: &str, folder: &Path) -> Option<String> {
    let template = "{{range .Mounts}}{{println .Source .Destination}}{{end}}";
    let mounts = docker(&["inspect", "-f", template, &container(client)]).ok()?;
    let folder = folder.to_string_lossy();
    mounts.lines().find_map(|line| {
        let (source, target) = line.split_once(' ')?;
        let beneath = folder.strip_prefix(source)?;
        Some(format!("{}{beneath}", target.trim()))
    })
}

/// The bundle's guard told of `peer` as setup is told it.
fn answered(peer: &Peer) -> Told {
    let (host, port) = peer.endpoint.split_once(':').unwrap_or_default();
    Told {
        settings: vec![
            format!("{FIRST}:vpn-type=wireguard"),
            format!("{FIRST}:provider=custom"),
            format!("{FIRST}:addresses={FIRST_ADDRESS}/32"),
            format!("{FIRST}:endpoint-ip={host}"),
            format!("{FIRST}:endpoint-port={port}"),
            format!("{FIRST}:endpoint-key={}", peer.key),
        ],
        secret: format!("{FIRST}:wireguard-key={}", peer.minted),
    }
}

/// The second guard given what it waits for.
fn given(core: &Core, peer: &Peer, key: &str) {
    for (name, value) in [
        ("address", format!("{SECOND_ADDRESS}/32")),
        ("peer-key", peer.key.clone()),
        ("endpoint", peer.endpoint.clone()),
        ("dns", "10.99.0.1".to_owned()),
    ] {
        step(
            &core.agreed(&["settings", "set", &format!("{SECOND}:{name}={value}")]),
            name,
        );
    }
    step(
        &core.withholding(
            &["settings", "secret", &format!("{SECOND}:private-key")],
            &format!("{key}\n"),
            &[key],
        ),
        "the second guard's key",
    );
}

/// The torrent added to `client` and underway into `folder`: what is down and what was sent.
fn underway(client: &str, account: &str, source: &Source, (host, folder): (&str, &Path)) {
    let made = std::fs::create_dir_all(folder);
    let kept = kept_in(client, folder);
    assert!(made.is_ok() && kept.is_some(), "{made:?} {kept:?}");
    let (from, kept) = (
        format!("http://{host}:{}/arm.torrent", source.port),
        kept.unwrap_or_default(),
    );
    let added = if client == OTHER {
        let asked = serde_json::json!({
            "method": "torrent-add",
            "arguments": { "filename": from, "download-dir": kept },
        });
        told(client, account, &asked.to_string(), "")
    } else {
        let form = format!("urls={from}&savepath={kept}");
        told(client, account, "torrents/add", &form)
    };
    assert!(added.is_ok(), "{added:?}");
    assert!(
        waited(COMES_WITHIN, || down(client, account)
            .is_some_and(|(held, _)| held >= UNDERWAY)),
        "nothing comes down: {:?}, sent {:?}",
        down(client, account),
        source.sent()
    );
}

/// The guard in `tree` put beside the first with none chosen, given what it waits for, the
/// stack started again and `client` asked for by name: it is stopped throughout and nothing is
/// sent. What it held before, and what had been sent once it stopped.
fn unsettled(
    core: &Core,
    (client, account, source): (&str, &str, &Source),
    (peer, key): (&Peer, &str),
    (forms, tree): (&[&str], &Path),
) -> (u64, u64) {
    println!("== a second guard beside it, none chosen");
    let tree = tree.to_string_lossy();
    let install = ["plugin", "install", &tree];
    let said = core.shown(&install);
    println!("{said}");
    let held = down(client, account).map_or(0, |(held, _)| held);
    step(&core.approved_installs(&install), "the second guard");
    let sent = source.all();
    still(client, source, "installed");
    given(core, peer, key);
    still(client, source, "given its settings");
    let up: Vec<&str> = std::iter::once("up").chain(forms.iter().copied()).collect();
    let _ = core.approved_installs(&up);
    still(client, source, "started again");
    let _ = core.run(&["start", client], "");
    still(client, source, "asked for by name");
    let waiting = core.run(&["status"], "");
    assert!(
        strings_under(&waiting.said, "capability")
            .iter()
            .any(|one| one == CAPABILITY),
        "nothing says what {client} waits for"
    );
    (held, sent)
}

/// The peer, the second guard's key, this machine's address, the torrent's source and the stack
/// up behind the first guard.
fn standing(root: &Path, forms: &[&str]) -> Option<(Peer, String, String, Source, Core)> {
    let (peer, host) = (Peer::started(), outward());
    assert!(peer.is_ok(), "the peer: {:?}", peer.as_ref().err());
    let (peer, host) = (peer.ok()?, host?);
    let (key, source) = (in_peer(ALSO_KNOWN), Source::serving(&host));
    assert!(
        key.is_ok() && source.is_ok(),
        "the second key or the source"
    );
    let (key, source) = (key.ok()?, source.ok()?);
    let vpn = answered(&peer);
    let core = brought_up(
        Core::beneath(root),
        root,
        (forms, &[], true),
        TORRENT.protocol,
        Some(&vpn),
    )?;
    assert!(waited(UP_WITHIN, || read_up(&core)), "{FIRST} is not up");
    Some((peer, key, host, source, core))
}

/// Run the exchange of the bundle's guard for the one in `tree` and back.
///
/// # Panics
///
/// At the first step that does not come to what it should.
pub fn run(root: &Path, forms: &[&str], tree: &Path) {
    let (Some(client), Some((peer, key, host, source, core))) =
        (torrent_client(), standing(root, forms))
    else {
        return;
    };
    inside(&client, FIRST);

    println!("== the download underway inside the first guard");
    let account = account(&core, &client);
    let folder = data_location(root).join(FOLDER);
    underway(&client, &account, &source, (&host, &folder));
    only(&source, &BTreeMap::new(), FIRST_ADDRESS);

    let (mut held, mut sent) = unsettled(
        &core,
        (&client, &account, &source),
        (&peer, &key),
        (forms, tree),
    );
    let first = source.sent();

    println!("== the second guard chosen");
    let chosen = format!("{SECOND}-adapter");
    step(
        &core.agreed(&["wiring", "fill", CAPABILITY, &chosen]),
        "the choice",
    );
    assert!(waited(UP_WITHIN, || read_up(&core)), "{SECOND} is not up");
    inside(&client, SECOND);
    held = went_on(&client, &account, &source, (held, sent));
    only(&source, &first, SECOND_ADDRESS);

    println!("== the second guard removed");
    let second = source.sent();
    let said = core.shown(&["plugin", "remove", SECOND]);
    println!("{said}");
    assert!(
        said.contains(&client) && said.contains(NAME),
        "the reading does not name what is still coming down"
    );
    held = down(&client, &account).map_or(held, |(now, _)| now);
    step(&core.agreed(&["plugin", "remove", SECOND]), "the removal");
    sent = source.all();
    assert!(
        waited(UP_WITHIN, || read_up(&core)),
        "{FIRST} is not up again"
    );
    inside(&client, FIRST);
    went_on(&client, &account, &source, (held, sent));

    println!("== let go");
    source.let_go.store(true, Ordering::SeqCst);
    assert!(
        waited(COMES_WITHIN, || down(&client, &account).is_some_and(
            |(held, _)| held == u64::try_from(SIZE).unwrap_or_default()
        )),
        "not whole: {:?}",
        down(&client, &account)
    );
    let whole = std::fs::read(folder.join(NAME)).unwrap_or_default();
    assert!(
        whole.len() == SIZE && whole.iter().all(|byte| *byte == FILLED),
        "{} bytes, not the {SIZE} sent",
        whole.len()
    );
    let from: Vec<String> = source.sent().keys().map(ToString::to_string).collect();
    assert_eq!(from, [FIRST_ADDRESS, SECOND_ADDRESS]);
    assert!(second.len() == 2, "{second:?}");
}

/// Hold the client in `client`, chosen in place of the bundle's, to standing still while two
/// guards are installed and none is chosen.
///
/// # Panics
///
/// At the first step that does not come to what it should.
pub fn run_other(root: &Path, forms: &[&str], tree: &Path, client: &Path) {
    let (Some(bundled), Some((peer, key, host, source, core))) =
        (torrent_client(), standing(root, forms))
    else {
        return;
    };
    substituted(
        &core,
        &[Substitution {
            plugin: OTHER.to_owned(),
            capability: "download.torrent".to_owned(),
            also: Vec::new(),
            stands_in_for: bundled,
            settings: Vec::new(),
            tree: Some(client.to_owned()),
            imports: false,
            configured: Vec::new(),
            secrets: Vec::new(),
            after_what_it_stands_in_for: true,
        }],
    );
    inside(OTHER, FIRST);
    let account = account(&core, OTHER);
    let folder = data_location(root).join(FOLDER);
    underway(OTHER, &account, &source, (&host, &folder));
    only(&source, &BTreeMap::new(), FIRST_ADDRESS);
    let _ = unsettled(
        &core,
        (OTHER, &account, &source),
        (&peer, &key),
        (forms, tree),
    );
}
