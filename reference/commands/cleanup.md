# `lemonfiber cleanup`

Generated from the command line's own declarations. Run `just reference` to rewrite it.
Part of the [command reference](../commands.md).

## `lemonfiber cleanup`

```text
Show library cleanup, draw a plan, apply one, or prove it

Usage: lemonfiber cleanup [OPTIONS] <COMMAND>

Commands:
  show   Show where cleanup stands, its proof, the plan drawn last and what the last apply came to, naming nobody
  plan   Draw a plan: each file nobody has played within the idle days, with the space it reclaims, the rule that chose it and its evidence, removing nothing
  apply  Apply the plan drawn as `id`, drawing it again first and removing nothing where it has changed
  prove  Prove cleanup: the record of playback, the media server, the request service and every curator read
  help   Print this message or the help of the given subcommand(s)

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

## `lemonfiber cleanup show`

```text
Show where cleanup stands, its proof, the plan drawn last and what the last apply came to, naming nobody

Usage: lemonfiber cleanup show [OPTIONS]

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

## `lemonfiber cleanup plan`

```text
Draw a plan: each file nobody has played within the idle days, with the space it reclaims, the rule that chose it and its evidence, removing nothing.

Where nobody listened to the media server for a while, that server is asked when each title was last played, and a title it cannot settle is left out. A title that was watched for the first time in that while and marked as unplayed afterwards leaves no trace there, so read the plan before you apply it.

Usage: lemonfiber cleanup plan [OPTIONS]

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
          Print help (see a summary with '-h')
```

## `lemonfiber cleanup apply`

```text
Apply the plan drawn as `id`, drawing it again first and removing nothing where it has changed

Usage: lemonfiber cleanup apply [OPTIONS] <ID>

Arguments:
  <ID>
          The plan's id, as `lemonfiber cleanup plan` answered it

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

## `lemonfiber cleanup prove`

```text
Prove cleanup: the record of playback, the media server, the request service and every curator read

Usage: lemonfiber cleanup prove [OPTIONS]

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
