# AGENTS.md — lemonfiber-plugins/jellyfin

> **Start at the roadmap and board on [lemonfiber.app](https://lemonfiber.app),
> rendered from the report of where every unreleased version stands. Then the
> rules** every repository shares:
> [working in the repositories](https://github.com/lemonfiber/spec/blob/main/50-governance/working-in-the-repositories.md)
> and [the rules for agents](https://github.com/lemonfiber/spec/blob/main/50-governance/ai-contributors.md).
> This file holds only what is true of this repository.

## What this repo is

Jellyfin as a first-party lemonfiber plugin (ADR-0041, ADR-0042): `plugin.toml`,
and the adapter that speaks the `media.serve@1` and `identity.source@1` contracts
in front of Jellyfin. The adapter is the Rust crate at the root, built on
`lemonfiber-adapter-kit` from the core and on `adapter-kit-jellyfin`, the client
the Jellyfin and Emby adapters share, each at the commit `Cargo.toml` pins, into
the image the `Dockerfile` builds. `release.yml` publishes that image from the
train's tag and proposes its digest to `plugin.toml`.

Jellyfin's digest has one home, `plugin.toml`. `build.rs` reads the digest of the
service the adapter fronts from it into `DIGEST`, so the pull request moving the pin
moves what the adapter declares with it. It reads the release the adapter
names from the same service's `tag` into `RELEASE`, so both have that one home.

`conformance/` holds one recording per case of each contract the adapter speaks,
written by `lemonfiber plugin record .`, at the commit `targets.toml` names,
against a throwaway Jellyfin at the digest `plugin.toml` pins and the adapter it
pins; CI takes every recording again with the adapter built from this tree.
Re-record whenever the adapter's answers or either digest change. `tests/conformance.rs` reads every recording with the core's own client,
and `tests/manifest.rs` holds `plugin.toml` to the pinned core's own rules.

## The rules you cannot break

- **No Python here.** The reader is spec's `first-party-plugin` workflow's.
- **No `unwrap`, `expect`, `panic` or indexing** outside tests. The lints in
  `Cargo.toml` are the core's.
- **Every value the core sends is held to its shape** (`src/shape.rs`) before it
  is written into a path, a query or a quoted header.
- **The adapter never writes its credential.** lemonfiber writes `upstream.json`
  into the adapter's configuration directory; the adapter reads it for every
  sign-in and never logs it.
- **Jellyfin's own metrics stay off.** It answers them without a key at the address the
  household reaches, and they say nothing of streams or the library. The adapter
  counts those itself (`src/jellyfin/metering.rs`) and answers them on its own port:
  counts alone, under names and labels written here, so no member, title, device or
  address of an answer can be one. The library is counted at most every fifteen
  minutes, since Jellyfin makes a query a kind for it. What could not be read is
  left out, never nought.
- **What the Jellyfin and Emby adapters share lives in `adapter-kit-jellyfin`**
  (`REPO-R115`). Only what Jellyfin alone answers, or answers in words of its own, is
  written here.
- **The core's crates move with the train.** The `rev` in `Cargo.toml` is the
  core commit the release train pins, the same for every `lemonfiber-*` crate and
  the one `adapter-kit-jellyfin` names at its own `rev` (`REPO-R116`).

## Checks

```
just ci
```

Every gate CI runs over this repository, in CI's order. The jobs it leaves out
are named in the `justfile` beside the recipe.
