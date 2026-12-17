# `lemonfiber metrics`

Generated from the command line's own declarations. Run `just reference` to rewrite it.
Part of the [command reference](../commands.md).

## `lemonfiber metrics`

```text
Show where the metrics pipeline stands, or scrape

Usage: lemonfiber metrics [OPTIONS] <COMMAND>

Commands:
  show    Show where the metrics pipeline stands: each service scraped or unmonitored, whether it answered its last scrape, each series it declares that is missing, the days kept, the bytes held and the projected growth
  scrape  Scrape every exporter the stack declares every 30 seconds for as long as it runs, keeping what it reads; what `hosting install metrics` keeps running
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

## `lemonfiber metrics show`

```text
Show where the metrics pipeline stands: each service scraped or unmonitored, whether it answered its last scrape, each series it declares that is missing, the days kept, the bytes held and the projected growth

Usage: lemonfiber metrics show [OPTIONS]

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

## `lemonfiber metrics scrape`

```text
Scrape every exporter the stack declares every 30 seconds for as long as it runs, keeping what it reads; what `hosting install metrics` keeps running

Usage: lemonfiber metrics scrape [OPTIONS]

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
