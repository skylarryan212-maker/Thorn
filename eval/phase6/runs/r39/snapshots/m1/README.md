# budget

`budget` reports on a personal budget kept in a plain text file: a summary of all entries, or the
totals of each category in one month. It is written in Thorn (`THORN.md` is the language reference).

`fixtures/budget.txt` is an example budget file.

## The budget file

Each line is an entry `DATE AMOUNT CATEGORY`, optionally followed by a note:

    2026-03-01 +2500.00 salary March pay
    2026-03-02 -54.20 food weekly shop

- Fields are separated by one or more spaces. Anything after the category is a note; budget ignores it.
- Empty lines, lines of spaces and lines whose first field starts with `#` are ignored.
- `DATE` is `YYYY-MM-DD`: a date that exists, with a year from 2000 to 2099.
- `AMOUNT` is an optional `+` or `-`, 1 to 7 digits, a point and exactly two digits, and is not zero.
  Negative amounts are spending, positive amounts income.
- `CATEGORY` is 1 to 20 characters, each a lowercase letter, a digit or `-`.
- Entries are in date order. Entries may share a date.

## Commands

    budget summary FILE
    budget month FILE YYYY-MM

`summary` prints the number of entries, the total income, the total spending (as a positive amount)
and the balance (income minus spending):

    $ budget summary fixtures/budget.txt
    entries 9
    income 5000.00
    spending 2189.70
    balance 2810.30

`month` prints the total of each category that has entries in that month, the lowest total first and
equal totals by name, then the month's total as `TOTAL`. Names are left-aligned in 20 characters and
amounts right-aligned in 10:

    $ budget month fixtures/budget.txt 2026-03
    rent                    -950.00
    food                    -254.20
    transport                -23.00
    salary                  2500.00
    TOTAL                   1272.80

A month without entries prints only the `TOTAL` line, with `0.00`.

## Errors

Errors go to stderr, nothing goes to stdout, and the exit status is 1. The first bad line is the one
reported, as `line N: PROBLEM` (line 1 is the first line of the file). The problems, checked in this
order, are `expected DATE AMOUNT CATEGORY` (fewer than three fields), `bad date`, `bad amount`,
`bad category` and `out of date order`.

- `cannot read FILE`, with FILE as given, when the file cannot be read.
- The usage message, for an unknown command, a wrong number of arguments, or a month that is not
  `YYYY-MM` with a year from 2000 to 2099 and a month from 01 to 12:

      usage: budget summary FILE | budget month FILE YYYY-MM

Thorn v1 has no function for writing to stderr, so these errors are reported by a top-level `?`,
which puts the message after the source location of that `?`. An error appears as, for example:

    .../src/main.th:2: error: line 2: bad amount

## Layout

- `src/main.th`: the entry point; prints the text from `cli.run`, or stops with the error.
- `src/cli.th`: the command line. `run(args)` returns the text to print, or the error message.
- `src/ledger.th`: reads and checks the budget text into `Entry` records.
- `src/report.th`: the summary and month reports, and money formatting.
- `tests/`: one program per module, run by `thorn test`.

## Build, run and test

A Thorn v1 project (`thorn.toml`); `THORN.md` is the reference for the language and the
`thorn` tool. From the project directory:

    thorn run -- summary fixtures/budget.txt     # runs the program
    thorn test                                   # runs each test in tests/
    thorn build                                  # writes target/budget (target\budget.exe on Windows)
