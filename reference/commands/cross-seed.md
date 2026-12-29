# `lemonfiber cross-seed`

Generated from the command line's own declarations. Run `just reference` to rewrite it.
Part of the [command reference](../commands.md).

## `lemonfiber cross-seed`

```text
Show cross-seeding, start a pass, or prove its wiring

Usage: lemonfiber cross-seed [OPTIONS] <COMMAND>

Commands:
  show    Show where cross-seeding stands, the last pass, what it matched, whether the torrent client takes its credential, and the proof of its wiring
  search  Start a pass, answering at once; with --dry-run, a pass that adds nothing
  prove   Prove the wiring: the tool's credentials, an item the torrent client holds searched for, and a file linked from where it is. Where the client holds nothing, with a small file of lemonfiber's own, removed again
  help    Print this message or the help of the given subcommand(s)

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

## `lemonfiber cross-seed show`

```text
Show where cross-seeding stands, the last pass, what it matched, whether the torrent client takes its credential, and the proof of its wiring

Usage: lemonfiber cross-seed show [OPTIONS]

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

## `lemonfiber cross-seed search`

```text
Start a pass, answering at once; with --dry-run, a pass that adds nothing

Usage: lemonfiber cross-seed search [OPTIONS]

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

## `lemonfiber cross-seed prove`

```text
Prove the wiring: the tool's credentials, an item the torrent client holds searched for, and a file linked from where it is. Where the client holds nothing, with a small file of lemonfiber's own, removed again

Usage: lemonfiber cross-seed prove [OPTIONS]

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
