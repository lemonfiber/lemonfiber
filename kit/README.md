# adapter-kit-jellyfin

**What lemonfiber's Jellyfin and Emby adapters share.**
Jellyfin and Emby speak one HTTP API family. This crate speaks it once: the client
that signs in as the server's administrator and keeps its session, and
`media.serve` and `identity.source` as Jellyfin and Emby answer them alike. What one
server says in words of its own, its adapter hands the kit.

## How an adapter takes it

```toml
[dependencies]
adapter-kit-jellyfin = { git = "https://github.com/lemonfiber/adapter-kit-jellyfin", rev = "<commit>" }
```

The adapter names the same core commit for its `lemonfiber-*` crates as this
crate's `Cargo.toml` does. Nothing here is published to a registry.

## Checks

The crate is held to its format, its lints, its tests, full line coverage and its
dependency policy. `just ci` runs them.

## Licence

The code in this repository is under the licence in `LICENSE`.
