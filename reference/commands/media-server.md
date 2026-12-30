# `lemonfiber media-server`

Generated from the command line's own declarations. Run `just reference` to rewrite it.
Part of the [command reference](../commands.md).

## `lemonfiber media-server`

```text
Show how a media server you run yourself stands, or connect one

Usage: lemonfiber media-server [OPTIONS] [COMMAND]

Commands:
  connect     Connect a media server you run yourself
  address     Reach the connected server at another address
  let-in      Go on once you approved the code at your server, or sign in there once
  folder      Say under which path your server knows the folder lemonfiber keeps its media in
  disconnect  Leave the connected server, and go back to the one lemonfiber runs
  help        Print this message or the help of the given subcommand(s)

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

## `lemonfiber media-server connect`

```text
Connect a media server you run yourself.

Named on its own it reads your server and says what lemonfiber would make there, changes nothing, and prints a name for that offer; answering with that name is the yes. Your server is never started, stopped, updated or set up by lemonfiber.

Usage: lemonfiber media-server connect [OPTIONS] <ADDRESS>

Arguments:
  <ADDRESS>
          Its address, as other devices at home open it, such as `http://192.168.1.20:8096`

Options:
      --household <ADDRESS>
          The address the household opens, where that is another

      --json
          Print machine-readable output

      --certificate <SHA256>
          The SHA-256 of its certificate, where no public authority vouches for it and you compared it with the one your server shows

      --dry-run
          Say what would happen, and change nothing

      --agree-start-over
          Agree that the request service starts over, where the offer says it does: every request, everybody it knows and the settings made in it are forgotten

      --force
          Take the stack from a run that claimed it and did not give it back

      --offer <NAME>
          The offer being answered, as the run that made it printed it

      --stack-dir <PATH>
          Operate a stack directory of your own instead of the built-in one

      --config-dir <PATH>
          Keep lemonfiber's own configuration under a directory of your own

      --data-dir <PATH>
          Keep lemonfiber's own data under a directory of your own

  -h, --help
          Print help (see a summary with '-h')
```

## `lemonfiber media-server address`

```text
Reach the connected server at another address.

Named on its own it reads the server there, changes nothing, and prints a name for that offer; answering with that name is the yes. Only the server that is connected can be moved to.

Usage: lemonfiber media-server address [OPTIONS] <ADDRESS>

Arguments:
  <ADDRESS>
          Its address, as other devices at home open it, such as `http://192.168.1.20:8096`

Options:
      --household <ADDRESS>
          The address the household opens, where that is another

      --json
          Print machine-readable output

      --certificate <SHA256>
          The SHA-256 of its certificate, where no public authority vouches for it and you compared it with the one your server shows

      --dry-run
          Say what would happen, and change nothing

      --force
          Take the stack from a run that claimed it and did not give it back

      --offer <NAME>
          The offer being answered, as the run that made it printed it

      --stack-dir <PATH>
          Operate a stack directory of your own instead of the built-in one

      --config-dir <PATH>
          Keep lemonfiber's own configuration under a directory of your own

      --data-dir <PATH>
          Keep lemonfiber's own data under a directory of your own

  -h, --help
          Print help (see a summary with '-h')
```

## `lemonfiber media-server let-in`

```text
Go on once you approved the code at your server, or sign in there once.

With `--name` your password is asked for, used for that one sign-in and kept nowhere.

Usage: lemonfiber media-server let-in [OPTIONS]

Options:
      --json
          Print machine-readable output

      --name <NAME>
          Sign in once as this administrator of your server, in place of the code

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

## `lemonfiber media-server folder`

```text
Say under which path your server knows the folder lemonfiber keeps its media in.

Needed where that is another path than here, for example where your server runs in a container. Your server is asked whether it sees a file that is there already; nothing is made or removed there or in the folder. `lemonfiber history` lists the change with the run that `lemonfiber undo` takes back.

Usage: lemonfiber media-server folder [OPTIONS] <PATH>

Arguments:
  <PATH>
          The path your server knows it under, such as `/media`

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

## `lemonfiber media-server disconnect`

```text
Leave the connected server, and go back to the one lemonfiber runs.

Named on its own it lists what lemonfiber made there and whose accounts would stay, changes nothing, and prints a name for that offer; answering with that name is the yes. Everybody keeps their account there unless you name them.

Usage: lemonfiber media-server disconnect [OPTIONS]

Options:
      --json
          Print machine-readable output

      --remove <NAME>
          Remove this person's account there too. May be given more than once

      --dry-run
          Say what would happen, and change nothing

      --forget
          End the connection though the server does not answer or something stays there

      --agree-start-over
          Agree that the request service starts over, where the offer says it does: every request, everybody it knows and the settings made in it are forgotten

      --force
          Take the stack from a run that claimed it and did not give it back

      --offer <NAME>
          The offer being answered, as the run that made it printed it

      --stack-dir <PATH>
          Operate a stack directory of your own instead of the built-in one

      --config-dir <PATH>
          Keep lemonfiber's own configuration under a directory of your own

      --data-dir <PATH>
          Keep lemonfiber's own data under a directory of your own

  -h, --help
          Print help (see a summary with '-h')
```
