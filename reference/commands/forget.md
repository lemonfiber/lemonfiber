# `lemonfiber forget`

Generated from the command line's own declarations. Run `just reference` to rewrite it.
Part of the [command reference](../commands.md).

## `lemonfiber forget`

```text
Remove everything lemonfiber keeps on this machine.

The services' own files and the backups too, making no backup. Your library, downloads and containers stay. Refused while a service runs; only listed until `--confirm`.

Usage: lemonfiber forget [OPTIONS]

Options:
      --confirm
          Go ahead and remove it

      --json
          Print machine-readable output

      --dry-run
          Say what would happen, and change nothing

      --unseen <NAME>
          Go ahead though Docker does not answer, by the name the listing gives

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
