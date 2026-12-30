# `lemonfiber restore`

Generated from the command line's own declarations. Run `just reference` to rewrite it.
Part of the [command reference](../commands.md).

## `lemonfiber restore`

```text
Restore your configuration from a backup archive.

Lists what the archive holds, then backs up what it replaces. A different data root is refused until `--repoint`. Name nothing to be told which backups there are.

Usage: lemonfiber restore [OPTIONS] [ARCHIVE]

Arguments:
  [ARCHIVE]
          The archive to restore from

Options:
      --json
          Print machine-readable output

      --repoint
          Accept re-pointing to this machine's data root where it differs

      --dry-run
          Say what would happen, and change nothing

      --without-backup <WITHOUT_BACKUP>
          Go on without that backup, as the refusal named it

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
