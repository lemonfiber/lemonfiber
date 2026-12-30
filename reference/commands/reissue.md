# `lemonfiber reissue`

Generated from the command line's own declarations. Run `just reference` to rewrite it.
Part of the [command reference](../commands.md).

## `lemonfiber reissue`

```text
Let somebody choose a new password, without you choosing or seeing it.

Their old password stops working and every device of theirs is signed out of the media server and of lemonfiber at once. What this prints is a new link to send them, where they choose the next one. Another administrator of the media server gets no link: a new password of theirs is shown here, this once.

Usage: lemonfiber reissue [OPTIONS] <NAME>

Arguments:
  <NAME>
          Whose account

Options:
      --code
          Give a one-time code too, for a television nobody can type a password on.

          It signs them in once at the media server. Whoever reads it can use it, so the link is the better way wherever a phone or a browser will do.

      --json
          Print machine-readable output

      --dry-run
          Say what would happen, and change nothing

      --lost
          A device of theirs is lost, so ask the request service to sign everybody out too.

          It can sign out nobody alone, so where it does, everybody in the household signs in there again. Without --confirm this says what it comes to and does nothing.

      --confirm
          Go ahead for a lost device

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
