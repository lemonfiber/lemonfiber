# `lemonfiber playback-stats`

Generated from the command line's own declarations. Run `just reference` to rewrite it.
Part of the [command reference](../commands.md).

## `lemonfiber playback-stats`

```text
Show whether the record of viewing works, ask for a backfill, prove it, or record

Usage: lemonfiber playback-stats [OPTIONS] <COMMAND>

Commands:
  show      Show where playback statistics stand, whether the recorder is hosted, the backfill, the days kept and each day's totals, naming nobody and no title
  backfill  Ask the recorder to backfill from the media server's playback reporting at its next wake, answering at once
  prove     Prove the record: the play recorded last read back and held against what the media server said of it
  forget    Delete the viewing history kept of every member, for good
  record    Record what the media server plays, waking every 30 seconds for as long as it runs; what `hosting install playback` keeps running
  help      Print this message or the help of the given subcommand(s)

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

## `lemonfiber playback-stats show`

```text
Show where playback statistics stand, whether the recorder is hosted, the backfill, the days kept and each day's totals, naming nobody and no title

Usage: lemonfiber playback-stats show [OPTIONS]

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

## `lemonfiber playback-stats backfill`

```text
Ask the recorder to backfill from the media server's playback reporting at its next wake, answering at once

Usage: lemonfiber playback-stats backfill [OPTIONS]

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

## `lemonfiber playback-stats prove`

```text
Prove the record: the play recorded last read back and held against what the media server said of it

Usage: lemonfiber playback-stats prove [OPTIONS]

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

## `lemonfiber playback-stats forget`

```text
Delete the viewing history kept of every member, for good.

Each day's totals stay, and whether history is kept from here on is not changed. It only says how many plays would go until `--confirm`. What the media server keeps of its own is not touched, nor is a backup made before. A title playing meanwhile, and the next one in its session where that runs exactly as long, count as one play.

Usage: lemonfiber playback-stats forget [OPTIONS]

Options:
      --confirm
          Go ahead and delete it, having seen how many plays would go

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
          Print help (see a summary with '-h')
```

## `lemonfiber playback-stats record`

```text
Record what the media server plays, waking every 30 seconds for as long as it runs; what `hosting install playback` keeps running

Usage: lemonfiber playback-stats record [OPTIONS]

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
