# `lemonfiber setup`

Generated from the command line's own declarations. Run `just reference` to rewrite it.
Part of the [command reference](../commands.md).

## `lemonfiber setup`

```text
Set up the stack by answering a few questions.

Interactive by default. Given the flags below, it runs unattended: each answers a question the wizard would otherwise ask, and `--yes` stands in for the confirmation. A non-interactive run missing a flag it needs is told which, rather than left waiting on input that will not come.

`--yes` installs nothing. Where the stack's first start would install a part this machine has never run and nobody says yes to it, the settings are saved, nothing is started and setup exits 1, naming the `lemonfiber up` that installs and starts and the `lemonfiber seed` that connects the services after it. With `--json` it asks nothing, at a terminal either, and then prints the answer `lemonfiber up` gives, with its `offer` and each install's `approvals`.

Usage: lemonfiber setup [OPTIONS]

Options:
      --json
          Print machine-readable output

      --status
          Report where setup stands and ask nothing. Takes precedence over the answers below, so a run that asks where it is never also answers

      --dry-run
          Say what would happen, and change nothing

      --yes
          Apply without a prompt to confirm — required for an unattended run

      --force
          Take the stack from a run that claimed it and did not give it back

      --protocols <PROTOCOLS>
          How to fetch content: `both`, `usenet`, `torrent`, or `none`

      --data-location <PATH>
          Where the library and downloads live

      --stack-dir <PATH>
          Operate a stack directory of your own instead of the built-in one

      --config-dir <PATH>
          Keep lemonfiber's own configuration under a directory of your own

      --indexer-url <URL>
          An indexer's API base URL

      --data-dir <PATH>
          Keep lemonfiber's own data under a directory of your own

      --indexer-key <KEY>
          The indexer's API key

      --indexer-protocol <PROTOCOL>
          Whether the indexer serves `usenet` or `torrent`; asked only where both are chosen and an indexer given

      --usenet-host <HOST>
          The Usenet provider's hostname

      --usenet-port <PORT>
          The port the Usenet provider answers on (defaults to 563)

      --usenet-user <USER>
          The Usenet account username

      --usenet-pass <PASS>
          The Usenet account password

      --usenet-tls <BOOL>
          Whether the Usenet connection uses TLS (defaults to yes)

          [possible values: true, false]

      --library <MODE>
          How to serve the library: `docker`, `native`, or `none`

      --service-user <UID:GID>
          The container user, as `UID:GID`

      --vpn <BOOL>
          Whether a VPN carries the torrent traffic. Where torrents are chosen and this is absent, the run proceeds unprotected and records that it did

          [possible values: true, false]

      --vpn-setting <NAME=VALUE>
          One of the VPN's settings the egress guard asks for, as `NAME=VALUE`. Repeat it for each

      --vpn-secret <NAME=VALUE>
          One of the VPN's secrets the egress guard asks for, as `NAME=VALUE`, by the name the secret store holds it under. Repeat it for each

      --household <BOOL>
          Whether others in the home will use it

          [possible values: true, false]

      --notifications <APPETITE>
          What to be told about: `problems`, `completions`, or `everything`

      --autostart <BOOL>
          Whether to bring the stack back when this machine starts, which installs what does; a no where it is not given

          [possible values: true, false]

      --watch <BOOL>
          Whether to keep watch in the background, which installs the guard; a no where it is not given

          [possible values: true, false]

      --locale <TAG>
          The house's language and region as a `language-REGION` tag, such as `nl-NL`; the one the host's `LANG` names where it is not given

  -h, --help
          Print help (see a summary with '-h')
```
