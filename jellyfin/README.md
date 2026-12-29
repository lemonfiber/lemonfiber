# Jellyfin for lemonfiber

**Plays your library on TVs, phones and browsers.** This is Jellyfin as a
first-party lemonfiber plugin: the media server the household watches on, and the
identity source its members sign in with.

Without it, files on disk, no way to watch them.

## What it runs

Two services, declared in [`plugin.toml`](plugin.toml).

| Service | Image | What it is |
| --- | --- | --- |
| `jellyfin` | `docker.io/jellyfin/jellyfin`, `10.11.11`, by digest | Jellyfin itself. It answers other services in its own API, which the manifest declares as `native = "jellyfin"`, on port 8096 inside the stack's network. |
| `jellyfin-adapter` | `ghcr.io/lemonfiber-plugins/jellyfin`, by digest | The adapter. It speaks lemonfiber's `media.serve@1` and `identity.source@1` contracts on port 8080 and asks `jellyfin` for every answer. |

Neither service publishes a port to the household. `jellyfin` publishes 8095
on this machine's loopback, the port the bundled Jellyfin is published on, and
lemonfiber reaches the adapter on the loopback at a port the engine assigns. The
household reaches Jellyfin through the stack's stream guard, as it reaches the
bundled one.

The adapter also answers, on that same port, how many streams play, by whether each is
played as it is or transcoded, and how many films, series, episodes, albums, songs and
books the library holds. lemonfiber draws both over time. They are counts alone: who
watches, and what, is never among them.

## What it keeps from the bundled Jellyfin

An install that runs the bundled Jellyfin moves to this plugin in place, on
update (ADR-0042). The upstream keeps:

- **The container name** `jellyfin`, which is the service's id.
- **The configuration directory** `config/jellyfin` in the stack directory,
  mounted at `/config`, which holds Jellyfin's database, accounts and settings.
- **The data root**, mounted at `/data`, as the bundled service mounts it.
- **The user it runs as**, the operator's uid and gid, so everything it wrote
  under the bundled service stays its own.
- **The published port**, 8095 on this machine's loopback.

The bundled service mounts `config/jellyfin/cache` at `/cache`. This one mounts
`/cache` from its own mount tree, `mounts/jellyfin/cache`. The old directory
stays on disk, and Jellyfin builds its cache again in the new one.

## What the adapter holds

- **The plugin's key**, which lemonfiber mints for this plugin alone and writes
  to `config/jellyfin-adapter/lemonfiber.key`. The adapter answers nothing
  without it.
- **Jellyfin's administrator credential**, which lemonfiber writes to
  `config/jellyfin-adapter/upstream.json` as `{"username", "password"}`, from
  the password it minted for this server. The adapter reads it for every sign-in,
  never writes it, and never puts any of it in a log or an answer.
- **The key it tells lemonfiber what happened with**, which lemonfiber mints and
  writes to `config/jellyfin-adapter/events.key` each time it wires the stack.
- **Its cursor**, in `config/jellyfin-adapter/events.json`: where lemonfiber is
  told to send, the newest item and activity entry already sent, and the secret
  path Jellyfin pushes at where it pushes.

Every one of these files is owner-only. lemonfiber runs the adapter as the operator's uid, so
the adapter can read them; the image's own user cannot. The image is distroless,
non-root, with no shell and no package manager.

## Live TV and the browser

- **Channels.** The adapter answers a member's channels only where that member's
  own Jellyfin account may watch live TV (`EnableLiveTvAccess`), read from the
  account's policy. Asking Jellyfin with the administrator's session and the
  member's id would skip that switch. Each channel comes with the programme on
  it now and that programme's certificate, so lemonfiber can hold it to the
  member's limits.
- **Tuning.** A channel is opened as a live stream on the member's account. The
  answer gives the id it is closed by, the path of Jellyfin's own buffer of the
  tuner (`/LiveTv/LiveStreamFiles/<id>/stream.<ext>`), and an HLS master
  playlist that names the live stream in `LiveStreamId`. Where Jellyfin streams
  straight from the tuner and keeps no buffer of its own, the stream is closed
  and the request refused.
- **The guard.** The declaration has a live-stream path on the buffer. It has
  another on the transcoding routes, which reads the live stream from
  `LiveStreamId`. Every byte path still refuses `LiveStreamId` on any other
  route.
- **The browser.** An item plays in a browser from an HLS master playlist with
  H.264 video, stereo AAC audio and fMP4 segments. `allow_origins` sets
  Jellyfin's `CorsHosts` to exactly the origins lemonfiber gives it, the front
  door's and the console's. It never writes an empty list or a wildcard: Jellyfin
  reads an empty list as letting every origin in.

## How it tells lemonfiber what happened

Asked by lemonfiber's `events`, the adapter tells it each film or episode Jellyfin
adds to a library, and each problem Jellyfin logs about itself at a warning or an
error. An entry about a sign-in, an account, a session, playback, or a subtitle or
lyric download for a title is read past and never told, whatever its level, so a
name typed at the sign-in page never leaves Jellyfin. It never tells what anybody
watches.

- **Where Jellyfin's Webhook plugin is installed and running,** the adapter keeps
  one generic destination in it, named `lemonfiber`, posting on `ItemAdded`
  alone to `http://jellyfin-adapter:8080/events/<secret>`. A post there only
  makes the adapter read Jellyfin's items and activity log at once. It also
  reads them when it starts, and once a day.
- **Otherwise,** it reads them every interval lemonfiber asks
  (`LEMONFIBER_EVENTS_POLL`, 60 seconds where unset).

The adapter never installs the Webhook plugin. The first ask sends nothing older
than that moment, and a stop drops the cursor and removes the destination.

## What it needs

- A lemonfiber that installs plugins whose services speak contracts.
- Disk space for both images, and for Jellyfin's own data in `config/jellyfin`.
- Access to `docker.io` and `ghcr.io` the first time it starts.
- No accounts anywhere else.

## Install

```sh
git clone https://github.com/lemonfiber-plugins/jellyfin
lemonfiber plugin install ./jellyfin --dry-run
lemonfiber plugin install ./jellyfin
```

`--dry-run` settles everything a real install settles and writes nothing.

## What is proved here

- **Conformance.** Every case of both contracts is recorded under
  [`conformance/`](conformance), answered by this repository's adapter in front of
  Jellyfin at the pinned digest. `lemonfiber plugin conform` judges them without
  running anything. `lemonfiber plugin record .` takes them, and the `recordings`
  check takes them again on every pull request with the adapter built from the
  tree and compares.
- **Proofs.** Two `[[proof]]` entries in the manifest hold the pinned Jellyfin to
  answering which server it is to anybody, and to refusing its account list to
  anybody who presents nothing. Their recordings are in [`fixtures/`](fixtures).
- **The adapter.** The crate's tests drive every operation against a fake
  Jellyfin, and CI holds it to the core's lints and to every reachable line being
  reached.

## Licence

Jellyfin is GPL-2.0-only. This repository is under the licence in
[`LICENSE`](LICENSE).
