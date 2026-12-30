# `lemonfiber household`

Generated from the command line's own declarations. Run `just reference` to rewrite it.
Part of the [command reference](../commands.md).

## `lemonfiber household`

```text
Show who is in the household, what each may watch and ask for, and what each asked for.

Everybody the media server holds an account for — including those who have asked for nothing, and the invitations nobody has taken up yet. Each person carries what they may watch and when they were last seen; their requests read in the words they would use rather than the services' own, and each named one links to its full trace.

Each person also carries what they may ask for: how much a period allows them, how much of it is gone, and when there is room again. A request nobody has ruled on shows how long it has been waiting and about how much room it would want.

Name one of the four things underneath to change any of that, to answer one request that is waiting, or to arrange what becomes of the ones nobody answers.

Usage: lemonfiber household [OPTIONS] [COMMAND]

Commands:
  allow          Choose what happens to what the household asks for, and how much it may ask
  approve        Let one waiting request through, by the number the household list gives it
  decline        Turn one waiting request down, saying why
  expiring       Close the requests nobody has ruled on, once they have waited too long
  handoff        Hand somebody's phone or television the way onto the stack, and see whether it arrived
  grant          Open a session on somebody's own account for one of their devices
  keep-out       Keep out somebody the last restore brought back, before the media server starts
  agree          Say yes to everybody the last restore brings back
  watched        Record how far somebody got through a title, as their own progress
  subtitle-flag  Flag the subtitle placed for a title in one language as wrong, for somebody, so another is looked for
  kinds          Which kinds somebody in the house may ask for now, each with what a title of it is asked for as
  search         Search, as somebody in the house, for titles the house does not hold yet
  ask            Ask for a title on somebody's behalf, as their own ask
  help           Print this message or the help of the given subcommand(s)

Options:
      --json
          Print machine-readable output

      --member <MEMBER>
          One member, named the way you would say it

      --defaults
          Somebody invited with the household's defaults, read without asking about anybody's account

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

## `lemonfiber household allow`

```text
Choose what happens to what the household asks for, and how much it may ask.

Naming only a limit leaves the policy alone, and naming only a policy leaves the limit alone — saying nothing about something is not choosing it.

Television is counted a season at a time, because that is how the request service counts it: one ask for a six-season series spends six.

Usage: lemonfiber household allow [OPTIONS]

Options:
      --json
          Print machine-readable output

      --member <MEMBER>
          Set it for one person instead of for the whole household

      --dry-run
          Say what would happen, and change nothing

      --policy <POLICY>
          What happens to a request: trusted, within-a-limit, or everything-waits

      --force
          Take the stack from a run that claimed it and did not give it back

      --requests <REQUESTS>
          How many requests a period allows. Needs `--days` beside it

      --days <DAYS>
          How long that period is, in days. Needs `--requests` beside it

      --stack-dir <PATH>
          Operate a stack directory of your own instead of the built-in one

      --config-dir <PATH>
          Keep lemonfiber's own configuration under a directory of your own

      --data-dir <PATH>
          Keep lemonfiber's own data under a directory of your own

  -h, --help
          Print help (see a summary with '-h')
```

## `lemonfiber household approve`

```text
Let one waiting request through, by the number the household list gives it.

Refused where there is no room left on the disk, and said as the disk rather than as anybody's limit — raising a limit would change nothing.

Usage: lemonfiber household approve [OPTIONS] <REQUEST>

Arguments:
  <REQUEST>
          The request, by the reference beside it: a number, `tv-<n>`, `movies-<n>`, `music-<n>` or `books-<n>`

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

## `lemonfiber household decline`

```text
Turn one waiting request down, saying why.

The reason is required and it does not travel: the request service tells whoever asked that it was declined and carries no reason with it, so what you write here is yours to pass on.

Usage: lemonfiber household decline [OPTIONS] --reason <REASON> <REQUEST>

Arguments:
  <REQUEST>
          The request, by the reference beside it: a number, `tv-<n>`, `movies-<n>`, `music-<n>` or `books-<n>`

Options:
      --json
          Print machine-readable output

      --reason <REASON>
          Why, in a few words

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

## `lemonfiber household expiring`

```text
Close the requests nobody has ruled on, once they have waited too long.

Nothing is closed until you say how long is too long, and there is no period this chooses for you. Naming one records it and stops: the household is told about it, on the list you read and in the message each member is handed, before anything is closed.

Run with nothing named, it does the closing — and it holds this terminal until you stop it or arrange something else, because lemonfiber starts nothing by itself. Whoever asked is told why, at the address they already gave the request service.

Usage: lemonfiber household expiring [OPTIONS]

Options:
      --after <AFTER>
          How many days a request may wait before it is closed. Records it and stops

      --json
          Print machine-readable output

      --dry-run
          Say what would happen, and change nothing

      --never
          Stop closing anything for waiting, whatever was arranged before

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

## `lemonfiber household handoff`

```text
Hand somebody's phone or television the way onto the stack, and see whether it arrived.

The first run issues a code to scan, which carries the server's address and nothing that signs anybody in. Every run asks the media server which of their devices are signed in, so running it again says whether theirs has. Nobody is approved on their behalf, and no account is made: invite them first.

Usage: lemonfiber household handoff [OPTIONS] <NAME>

Arguments:
  <NAME>
          Who it is for, named the way they sign in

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

## `lemonfiber household grant`

```text
Open a session on somebody's own account for one of their devices.

What the device then plays is under their own limits, and nobody learns their password. The token it plays with is answered once, under `--json` alone, and nothing keeps it. The grant lasts thirty days from the last time their client spoke to lemonfiber.

Usage: lemonfiber household grant [OPTIONS] <NAME> <DEVICE>

Arguments:
  <NAME>
          Who the device plays as, named the way they sign in

  <DEVICE>
          The id the player keeps for the device: eight to sixty-four letters, digits and dashes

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

## `lemonfiber household keep-out`

```text
Keep out somebody the last restore brought back, before the media server starts.

For a restore that waits for a yes to who comes back. Their account is switched off before anybody can sign in.

Usage: lemonfiber household keep-out [OPTIONS] <NAME>

Arguments:
  <NAME>
          Who, as the restore names them

Options:
      --json
          Print machine-readable output

      --offer <OFFER>
          The offer being answered, as a run without one printed it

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

## `lemonfiber household agree`

```text
Say yes to everybody the last restore brings back.

For a restore on a computer that does not know who left since the backup, or whose media server's plugin cannot tell who has a password: the media server stays stopped until then. Whoever comes back switched off is named too. Keep out first whoever is not to come back, then answer the offer this prints with the names. Nothing starts: `lemonfiber up` goes on.

Usage: lemonfiber household agree [OPTIONS]

Options:
      --json
          Print machine-readable output

      --offer <OFFER>
          The offer being answered, as a run without one printed it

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

## `lemonfiber household watched`

```text
Record how far somebody got through a title, as their own progress

Usage: lemonfiber household watched [OPTIONS] --at <AT> <NAME> <ID>

Arguments:
  <NAME>
          Whose progress, named the way they sign in

  <ID>
          The title or episode, by the id the shelf lists it under

Options:
      --at <AT>
          How far in, in whole seconds

      --json
          Print machine-readable output

      --dry-run
          Say what would happen, and change nothing

      --ended
          Record it as finished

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

## `lemonfiber household subtitle-flag`

```text
Flag the subtitle placed for a title in one language as wrong, for somebody, so another is looked for

Usage: lemonfiber household subtitle-flag [OPTIONS] <NAME> <ID> <LANGUAGE>

Arguments:
  <NAME>
          Whose shelf the title is on, named the way they sign in

  <ID>
          The title or episode, by the id the shelf lists it under

  <LANGUAGE>
          The subtitle's language, as an ISO 639-1 code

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

## `lemonfiber household kinds`

```text
Which kinds somebody in the house may ask for now, each with what a title of it is asked for as

Usage: lemonfiber household kinds [OPTIONS] <NAME>

Arguments:
  <NAME>
          Who is asking, named the way they sign in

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

## `lemonfiber household search`

```text
Search, as somebody in the house, for titles the house does not hold yet.

Only what they may ask for is shown, under their own limits, among the kinds the house can fetch now. A page ends with where the next one begins.

Usage: lemonfiber household search [OPTIONS] <NAME> <TERM>...

Arguments:
  <NAME>
          Who is searching, named the way they sign in

  <TERM>...
          The title, as they would say it

Options:
      --after <AFTER>
          Go on from where the previous page said the next one begins

      --json
          Print machine-readable output

      --dry-run
          Say what would happen, and change nothing

      --kind <KIND>
          Look for music or books instead of series and films

          Possible values:
          - music: Albums or artists
          - books: Books, authors or series of books

      --force
          Take the stack from a run that claimed it and did not give it back

      --unit <UNIT>
          What to look for within music or books: an album (the default for music) or an artist, a book (the default for books), an author or a series

          Possible values:
          - album:  One album
          - artist: A whole artist
          - book:   One book
          - author: A whole author
          - series: A series of books

      --stack-dir <PATH>
          Operate a stack directory of your own instead of the built-in one

      --config-dir <PATH>
          Keep lemonfiber's own configuration under a directory of your own

      --data-dir <PATH>
          Keep lemonfiber's own data under a directory of your own

  -h, --help
          Print help (see a summary with '-h')
```

## `lemonfiber household ask`

```text
Ask for a title on somebody's behalf, as their own ask.

With `--dry-run` it says what asking would leave of their allowance and whether it waits for approval, and asks for nothing.

Usage: lemonfiber household ask [OPTIONS] --kind <KIND> <NAME> <ID>

Arguments:
  <NAME>
          Who is asking, named the way they sign in

  <ID>
          The title, by the id their search listed it under

Options:
      --json
          Print machine-readable output

      --kind <KIND>
          Whether it is a series, a film, music or books

          Possible values:
          - tv:     A series
          - movies: A film
          - music:  An album or an artist
          - books:  A book, an author or a series of books

      --dry-run
          Say what would happen, and change nothing

      --unit <UNIT>
          What is asked for within music or books, as their search listed it: an album (the default for music) or an artist, a book (the default for books), an author or a series

          Possible values:
          - album:  One album
          - artist: A whole artist
          - book:   One book
          - author: A whole author
          - series: A series of books

      --force
          Take the stack from a run that claimed it and did not give it back

      --season <SEASONS>
          A season to ask for, given once for each. None asks for every season not already here or on its way

      --found <FOUND>
          The token their search listed the title with, so a title it just found is looked up again before it is called unknown

      --stack-dir <PATH>
          Operate a stack directory of your own instead of the built-in one

      --config-dir <PATH>
          Keep lemonfiber's own configuration under a directory of your own

      --data-dir <PATH>
          Keep lemonfiber's own data under a directory of your own

  -h, --help
          Print help (see a summary with '-h')
```
