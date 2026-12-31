# `lemonfiber support`

Generated from the command line's own declarations. Run `just reference` to rewrite it.
Part of the [command reference](../commands.md).

## `lemonfiber support`

```text
Gather everything a person helping you would ask for, with what looks like a password or a key, and the names lemonfiber knows, replaced by stand-ins.

A bare run writes nothing. It collects, redacts, and reads the result back looking for anything that still resembles a credential, then says what the bundle would hold and how large it is — so the decision to make a file worth attaching to a public thread is taken after seeing what goes in it. Run it again with `--write` to produce it.

What looks like a password or a key is replaced, and so are the names of members, devices and alert endpoints, the titles and the addresses lemonfiber knows, what this machine is called and whose home folder lemonfiber's files are in. This can still be in it: a title only a service holds, somebody who is not a member, the name of another home folder, a name of fewer than four letters, one that is also an ordinary word, or one that lemonfiber, its services or the system of this machine use too, a password that nothing marks as one. Read all of it before you share it.

Nothing is ever sent anywhere. The bundle is written here and stays here.

Usage: lemonfiber support [OPTIONS]

Options:
      --json
          Print machine-readable output

      --write
          Produce the bundle, having seen what it would hold

      --dry-run
          Say what would happen, and change nothing

      --out <PATH>
          Where to write it, instead of into this directory

      --force
          Take the stack from a run that claimed it and did not give it back

      --logs <LINES>
          How many log lines to take from each service

          [default: 200]

      --filenames
          Include media filenames and titles, which are otherwise replaced

      --stack-dir <PATH>
          Operate a stack directory of your own instead of the built-in one

      --config-dir <PATH>
          Keep lemonfiber's own configuration under a directory of your own

      --reveal <SETTING>
          Show one setting as it is, named exactly as the bundle names it.

          Repeatable, and refused without `--confirm` on the same run: a flag that publishes a credential is not one to honour because it turned up on a command line somebody copied.

      --confirm
          Confirm showing the settings named by `--reveal`

      --data-dir <PATH>
          Keep lemonfiber's own data under a directory of your own

  -h, --help
          Print help (see a summary with '-h')
```
