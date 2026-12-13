# budget

`budget` reports on a personal budget kept in plain text files, one per account: a summary of all
entries, the totals of each category in one month, or the categories over their monthly limits. A
report covers all the files named on the command line together. It is written in Thorn (`THORN.md`
is the language reference).

`fixtures/budget.txt` and `fixtures/extra.txt` are example budget files, and `fixtures/limits.txt`
an example limits file.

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
- Each file must be in date order by itself. Entries of different files may interleave, and entries
  may share a date.

## The limits file

Each line is a limit `CATEGORY AMOUNT`, the most to spend on that category in a month:

    # monthly limits
    food 200.00
    transport 30.00
    rent 950.00
    fun 50.00

- Empty lines, lines of spaces and lines whose first field starts with `#` are ignored.
- `CATEGORY` follows the rules of the budget file.
- `AMOUNT` is 1 to 7 digits, a point and exactly two digits, with no sign, and is not zero.
- A category has at most one limit.

## Commands

    budget summary FILE...
    budget month YYYY-MM FILE...
    budget check LIMITS YYYY-MM FILE...

Every command takes one or more budget files at the end of the command line, and works on the entries
of all of them together.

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

    $ budget month 2026-03 fixtures/budget.txt fixtures/extra.txt
    rent                    -950.00
    food                    -279.30
    fun                      -40.00
    transport                -23.00
    salary                  2500.00
    TOTAL                   1207.70

A month without entries prints only the `TOTAL` line, with `0.00`.

`check` compares a month's spending with the limits. A category's spending is the sum of its negative
amounts in that month, without the sign; income does not count. Each category over its limit gets a
line, the largest excess first and equal excesses by name. A category at exactly its limit is within
it, and categories without a limit are not checked. If none is over, it prints `within limits`:

    $ budget check fixtures/limits.txt 2026-03 fixtures/budget.txt
    food over by 54.20 (spent 254.20 of 200.00)

## Errors

Errors go to stderr, nothing goes to stdout, and the exit status is 1. The arguments are checked
first. Then the files are read and checked in the order they are named on the command line, and the
first error is reported. For `check`, the limits file is named before the budget files, so it is
read first.

- A budget file: `PATH line N: PROBLEM`, where PATH is the file as given on the command line and N
  is the line number (line 1 is the first line of the file). The problems, checked in this order,
  are `expected DATE AMOUNT CATEGORY` (fewer than three fields), `bad date`, `bad amount`,
  `bad category` and `out of date order`.
- A limits file: `PATH line N: PROBLEM`, with the same form. The problems, checked in this order,
  are `expected CATEGORY AMOUNT` (not exactly two fields), `bad category`, `bad amount` and
  `duplicate category`.
- `cannot read PATH`, with PATH as given, when a file cannot be read.
- The usage message, for an unknown command, too few arguments, or a month that is not `YYYY-MM`
  with a year from 2000 to 2099 and a month from 01 to 12:

      usage: budget summary FILE... | budget month YYYY-MM FILE... | budget check LIMITS YYYY-MM FILE...

Thorn v1 has no function for writing to stderr, so these errors are reported by a top-level `?`,
which puts the message after the source location of that `?`. An error appears as, for example:

    .../src/main.th:2: error: fixtures/bad.txt line 2: bad amount

## Layout

- `src/main.th`: the entry point; prints the text from `cli.run`, or stops with the error.
- `src/cli.th`: the command line. `run(args)` returns the text to print, or the error message.
- `src/ledger.th`: reads and checks the budget text into `Entry` records.
- `src/limits.th`: reads and checks the limits text into `Limit` records.
- `src/report.th`: the summary, month and check reports, and money formatting.
- `tests/`: one program per module, run by `thorn test`.

## Build, run and test

A Thorn v1 project (`thorn.toml`); `THORN.md` is the reference for the language and the
`thorn` tool. From the project directory:

    thorn run -- check fixtures/limits.txt 2026-03 fixtures/budget.txt fixtures/extra.txt   # runs the program
    thorn test                                                                              # runs each test in tests/
    thorn build                                                                             # writes target/budget (target\budget.exe on Windows)
