# AGENTS.md — adapter-kit-jellyfin

> **Start at the roadmap and board on [lemonfiber.app](https://lemonfiber.app),
> rendered from the report of where every unreleased version stands. Then the
> rules** every repository shares:
> [working in the repositories](https://github.com/lemonfiber/spec/blob/main/50-governance/working-in-the-repositories.md)
> and [the rules for agents](https://github.com/lemonfiber/spec/blob/main/50-governance/ai-contributors.md).
> This file holds only what is true of this repository.

## What this repo is

What the adapters in front of Jellyfin and Emby share, as one Rust library
crate. Each adapter takes it as a git dependency at an exact
`rev`. It serves no contract, builds no image and has no binary
([spec](https://github.com/lemonfiber/spec/blob/main/30-repos/adapter-kit-jellyfin.md)).

## The rules you cannot break

- **Only what the Jellyfin and Emby adapters share** (`REPO-R115`). What one
  server alone answers, or answers in words of its own, stays in that server's
  adapter.
- **No adapter's release, digest, settings, recorder or recordings** (`REPO-R117`).
- **The core's crates move with the train.** Every `lemonfiber-*` crate in
  `Cargo.toml` names one core commit, and an adapter taking this kit names the
  same one (`REPO-R116`).
- **No `unwrap`, `expect`, `panic` or indexing** outside tests. The lints in
  `Cargo.toml` are the core's.
- **No credential in a refusal.** What an upstream says is withheld before it is
  carried into a failure, and only its own words are taken from it.
- **Every line is covered** (`REPO-R118`), over a fake HTTP transport.

## Checks

```
just ci
```
