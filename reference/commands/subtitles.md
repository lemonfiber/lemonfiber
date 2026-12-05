# `lemonfiber subtitles`

Generated from the command line's own declarations. Run `just reference` to rewrite it.
Part of the [command reference](../commands.md).

## `lemonfiber subtitles`

```text
Show the subtitle finder, fetch subtitles now, prove its wiring, or show the household's subtitle languages

Usage: lemonfiber subtitles [OPTIONS] <COMMAND>

Commands:
  show       Show where the subtitle finder stands, the language profile, each provider, each item missing a wanted language, and the proof of its wiring
  fetch      Fetch subtitles now: for one item, or for every item missing a wanted language
  prove      Prove the wiring: each provider's state, every curator watched, the language profile, and a test fetch for an item lemonfiber picks from the library
  languages  Show the household's subtitle languages, each by its name, most wanted first
  help       Print this message or the help of the given subcommand(s)

Options:
      --json
          Print machine-readable output

      --dry-run
          Say what would happen, and change nothing

      --force
          Take the stack from a run that claimed it and did not give it back

      --stack-dir <PATH>
          Operate a stack directory of your own instead of the built-in one

      --config-dir <PATH>
          Keep lemonfiber's own configuration under a directory of your own

      --data-dir <PATH>
          Keep lemonfiber's own data under a directory of your own

  -h, --help
          Print help
```

## `lemonfiber subtitles show`

```text
Show where the subtitle finder stands, the language profile, each provider, each item missing a wanted language, and the proof of its wiring

Usage: lemonfiber subtitles show [OPTIONS]

Options:
      --json
          Print machine-readable output

      --dry-run
          Say what would happen, and change nothing

      --force
          Take the stack from a run that claimed it and did not give it back

      --stack-dir <PATH>
          Operate a stack directory of your own instead of the built-in one

      --config-dir <PATH>
          Keep lemonfiber's own configuration under a directory of your own

      --data-dir <PATH>
          Keep lemonfiber's own data under a directory of your own

  -h, --help
          Print help
```

## `lemonfiber subtitles fetch`

```text
Fetch subtitles now: for one item, or for every item missing a wanted language

Usage: lemonfiber subtitles fetch [OPTIONS]

Options:
      --for <MEDIA_TYPE>
          The media type of the one item to fetch for: tv or movies

      --json
          Print machine-readable output

      --dry-run
          Say what would happen, and change nothing

      --item-id <ITEM_ID>
          The curator's own id of the one item to fetch for

      --force
          Take the stack from a run that claimed it and did not give it back

      --stack-dir <PATH>
          Operate a stack directory of your own instead of the built-in one

      --config-dir <PATH>
          Keep lemonfiber's own configuration under a directory of your own

      --data-dir <PATH>
          Keep lemonfiber's own data under a directory of your own

  -h, --help
          Print help
```

## `lemonfiber subtitles prove`

```text
Prove the wiring: each provider's state, every curator watched, the language profile, and a test fetch for an item lemonfiber picks from the library

Usage: lemonfiber subtitles prove [OPTIONS]

Options:
      --json
          Print machine-readable output

      --dry-run
          Say what would happen, and change nothing

      --force
          Take the stack from a run that claimed it and did not give it back

      --stack-dir <PATH>
          Operate a stack directory of your own instead of the built-in one

      --config-dir <PATH>
          Keep lemonfiber's own configuration under a directory of your own

      --data-dir <PATH>
          Keep lemonfiber's own data under a directory of your own

  -h, --help
          Print help
```

## `lemonfiber subtitles languages`

```text
Show the household's subtitle languages, each by its name, most wanted first

Usage: lemonfiber subtitles languages [OPTIONS]

Options:
      --json
          Print machine-readable output

      --dry-run
          Say what would happen, and change nothing

      --force
          Take the stack from a run that claimed it and did not give it back

      --stack-dir <PATH>
          Operate a stack directory of your own instead of the built-in one

      --config-dir <PATH>
          Keep lemonfiber's own configuration under a directory of your own

      --data-dir <PATH>
          Keep lemonfiber's own data under a directory of your own

  -h, --help
          Print help
```
