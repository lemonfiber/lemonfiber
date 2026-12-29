# `lemonfiber announce`

Generated from the command line's own declarations. Run `just reference` to rewrite it.
Part of the [command reference](../commands.md).

## `lemonfiber announce`

```text
Show announce-driven grabbing, read its filters again, replay a line, or prove its wiring

Usage: lemonfiber announce [OPTIONS] <COMMAND>

Commands:
  show    Show where announce-driven grabbing stands, each channel, each filter, each match held, the lines left unparsed, and the proof of its wiring
  reload  Read the filters again
  replay  Decide an announce line against the filters, grabbing nothing
  prove   Prove the wiring: each destination's credential, and the line a filter last matched, replayed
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

## `lemonfiber announce show`

```text
Show where announce-driven grabbing stands, each channel, each filter, each match held, the lines left unparsed, and the proof of its wiring

Usage: lemonfiber announce show [OPTIONS]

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

## `lemonfiber announce reload`

```text
Read the filters again

Usage: lemonfiber announce reload [OPTIONS]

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

## `lemonfiber announce replay`

```text
Decide an announce line against the filters, grabbing nothing

Usage: lemonfiber announce replay [OPTIONS] --tracker <TRACKER> <LINE>

Arguments:
  <LINE>
          The announce line, as the channel delivered it

Options:
      --json
          Print machine-readable output

      --tracker <TRACKER>
          The tracker it was announced on

      --dry-run
          Say what would happen, and change nothing

      --filter <FILTER>
          The one filter to hold it against, rather than every filter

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

## `lemonfiber announce prove`

```text
Prove the wiring: each destination's credential, and the line a filter last matched, replayed

Usage: lemonfiber announce prove [OPTIONS]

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
