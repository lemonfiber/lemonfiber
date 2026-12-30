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
  filter  Show, make, change, switch or remove the filters lemonfiber keeps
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

## `lemonfiber announce filter`

```text
Show, make, change, switch or remove the filters lemonfiber keeps

Usage: lemonfiber announce filter [OPTIONS] <COMMAND>

Commands:
  show    Show each filter, with its limit and what it grabbed inside it
  add     Make a filter. It needs a limit on what it downloads
  edit    Change a filter, leaving what is not named as it is. Of one made in the announce watcher's own screen a copy is made that is lemonfiber's own, and the original is switched off and stays there; without `--confirm` it only says so
  on      Switch a filter on
  off     Switch a filter off, keeping it
  remove  Remove a filter; without `--confirm` it says which and removes nothing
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

## `lemonfiber announce filter show`

```text
Show each filter, with its limit and what it grabbed inside it

Usage: lemonfiber announce filter show [OPTIONS]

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

## `lemonfiber announce filter add`

```text
Make a filter. It needs a limit on what it downloads

Usage: lemonfiber announce filter add [OPTIONS] --destination <DESTINATION> <NAME>

Arguments:
  <NAME>
          Its name

Options:
      --destination <DESTINATION>
          The destination it delivers to, as `lemonfiber announce show` lists it

      --json
          Print machine-readable output

      --dry-run
          Say what would happen, and change nothing

      --off
          Make it switched off

      --force
          Take the stack from a run that claimed it and did not give it back

      --limit <NUMBER/hour|day|week>
          The most it downloads in an hour, a day or a week, such as `5/day`

      --stack-dir <PATH>
          Operate a stack directory of your own instead of the built-in one

      --tracker <TRACKER>
          A tracker it is held against; name one or more

      --config-dir <PATH>
          Keep lemonfiber's own configuration under a directory of your own

      --word <WORD>
          A word the release's name holds; any one of those named

      --data-dir <PATH>
          Keep lemonfiber's own data under a directory of your own

      --without <WORD>
          A word the release's name does not hold

      --title <TITLE>
          A title; any one of those named

      --year <YEAR>
          A year; any one of those named

      --resolution <RESOLUTION>
          A resolution, such as `1080p`; any one of those named

      --source <SOURCE>
          A source, such as `WEB-DL`; any one of those named

      --codec <CODEC>
          A codec, such as `x265`; any one of those named

      --group <GROUP>
          A release group; any one of those named

      --without-group <GROUP>
          A release group it is not from

      --category <CATEGORY>
          A category, as the tracker names it; any one of those named

      --smallest <SIZE>
          The least the release holds, such as `2GiB`

      --largest <SIZE>
          The most the release holds, such as `20GiB`

      --freeleech[=<FREELEECH>]
          Whether it takes only what is freeleech

          [possible values: true, false]

      --priority <PRIORITY>
          The order it is asked in, the highest first

  -h, --help
          Print help
```

## `lemonfiber announce filter edit`

```text
Change a filter, leaving what is not named as it is. Of one made in the announce watcher's own screen a copy is made that is lemonfiber's own, and the original is switched off and stays there; without `--confirm` it only says so

Usage: lemonfiber announce filter edit [OPTIONS] <NAME>

Arguments:
  <NAME>
          The filter, by its name

Options:
      --json
          Print machine-readable output

      --rename <NAME>
          The name to give it

      --destination <DESTINATION>
          The destination it delivers to, as `lemonfiber announce show` lists it

      --dry-run
          Say what would happen, and change nothing

      --clear <CONDITION>
          Take a condition away; name one or more

          Possible values:
          - word:          The words its name holds
          - without:       The words its name does not hold
          - title:         The titles
          - year:          The years
          - resolution:    The resolutions
          - source:        The sources
          - codec:         The codecs
          - group:         The release groups
          - without-group: The release groups it is not from
          - category:      The categories
          - smallest:      The least it holds
          - largest:       The most it holds
          - freeleech:     Freeleech alone

      --force
          Take the stack from a run that claimed it and did not give it back

      --confirm
          Go ahead with a copy of one made in the announce watcher's own screen

      --stack-dir <PATH>
          Operate a stack directory of your own instead of the built-in one

      --config-dir <PATH>
          Keep lemonfiber's own configuration under a directory of your own

      --limit <NUMBER/hour|day|week>
          The most it downloads in an hour, a day or a week, such as `5/day`

      --data-dir <PATH>
          Keep lemonfiber's own data under a directory of your own

      --tracker <TRACKER>
          A tracker it is held against; name one or more

      --word <WORD>
          A word the release's name holds; any one of those named

      --without <WORD>
          A word the release's name does not hold

      --title <TITLE>
          A title; any one of those named

      --year <YEAR>
          A year; any one of those named

      --resolution <RESOLUTION>
          A resolution, such as `1080p`; any one of those named

      --source <SOURCE>
          A source, such as `WEB-DL`; any one of those named

      --codec <CODEC>
          A codec, such as `x265`; any one of those named

      --group <GROUP>
          A release group; any one of those named

      --without-group <GROUP>
          A release group it is not from

      --category <CATEGORY>
          A category, as the tracker names it; any one of those named

      --smallest <SIZE>
          The least the release holds, such as `2GiB`

      --largest <SIZE>
          The most the release holds, such as `20GiB`

      --freeleech[=<FREELEECH>]
          Whether it takes only what is freeleech

          [possible values: true, false]

      --priority <PRIORITY>
          The order it is asked in, the highest first

  -h, --help
          Print help (see a summary with '-h')
```

## `lemonfiber announce filter on`

```text
Switch a filter on

Usage: lemonfiber announce filter on [OPTIONS] <NAME>

Arguments:
  <NAME>
          The filter, by its name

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

## `lemonfiber announce filter off`

```text
Switch a filter off, keeping it

Usage: lemonfiber announce filter off [OPTIONS] <NAME>

Arguments:
  <NAME>
          The filter, by its name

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

## `lemonfiber announce filter remove`

```text
Remove a filter; without `--confirm` it says which and removes nothing

Usage: lemonfiber announce filter remove [OPTIONS] <NAME>

Arguments:
  <NAME>
          The filter, by its name

Options:
      --confirm
          Go ahead and remove it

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
