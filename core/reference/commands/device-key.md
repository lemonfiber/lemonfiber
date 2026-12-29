# `lemonfiber device-key`

Generated from the command line's own declarations. Run `just reference` to rewrite it.
Part of the [command reference](../commands.md).

## `lemonfiber device-key`

```text
Import the authenticator metadata the keys a browser proves you with are read against

Usage: lemonfiber device-key [OPTIONS] <COMMAND>

Commands:
  metadata  Import the authenticator metadata a browser's key is read against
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

## `lemonfiber device-key metadata`

```text
Import the authenticator metadata a browser's key is read against.

The file the FIDO Alliance's Metadata Service publishes, as you downloaded it from <https://mds3.fidoalliance.org/>. Its signature is verified against the `GlobalSign` root certificate this build ships before anything is kept; it replaces the file kept, and every device key it says a compromised model made is revoked. Nothing is fetched.

Usage: lemonfiber device-key metadata [OPTIONS] <FILE>

Arguments:
  <FILE>
          The file, as it was downloaded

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
