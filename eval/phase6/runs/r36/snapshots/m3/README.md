# budget

`budget` reports on a personal budget kept in text files, one per account.

    budget summary FILE...
    budget month YYYY-MM FILE...
    budget check LIMITS YYYY-MM FILE...

Every command takes one or more budget files at the end of the command line and works on the
entries of all of them together. `fixtures/budget.txt` and `fixtures/extra.txt` are example budget
files and `fixtures/limits.txt` is an example limits file.

## The budget file

Each line is an entry `DATE AMOUNT CATEGORY`, optionally followed by a note:

    2026-03-01 +2500.00 salary March pay
    2026-03-02 -54.20 food weekly shop

- Fields are separated by one or more spaces (a tab is not a separator). Anything after the
  category is a note and is ignored. Empty lines, lines of spaces and lines whose first field
  starts with `#` are ignored.
- DATE is `YYYY-MM-DD`: a date that exists, with a year from 2000 to 2099.
- AMOUNT is an optional `+` or `-`, 1 to 7 digits, a point and exactly two digits, and is not zero.
  Negative amounts are spending, positive amounts income.
- CATEGORY is 1 to 20 characters, each a lowercase letter, a digit or `-`.
- Entries are in date order: an entry dated before the entry above it is an error. Entries may
  share a date. Each file must be in date order by itself; the entries of different files may
  interleave.

A file that breaks these rules is an error `PATH line N: PROBLEM`, where PATH is the file as given
on the command line and N is the line's number (the first line is line 1). The problem, checking
the line in this order, is `expected DATE AMOUNT CATEGORY` (fewer than three fields), `bad date`,
`bad amount`, `bad category` or `out of date order`. Only the first bad line of a file is reported.

## Commands

`budget summary FILE...` prints the number of entries, the total income, the total spending (as a
positive amount) and the balance (income minus spending):

    $ budget summary fixtures/budget.txt
    entries 9
    income 5000.00
    spending 2189.70
    balance 2810.30

`budget month YYYY-MM FILE...` prints the total of each category that has entries in that month,
lowest total first and equal totals by name, then the month's total as `TOTAL`. Each line is the
name left-aligned in 20 characters, a space, and the amount right-aligned in 10:

    $ budget month 2026-03 fixtures/budget.txt fixtures/extra.txt
    rent                    -950.00
    food                    -279.30
    fun                      -40.00
    transport                -23.00
    salary                  2500.00
    TOTAL                   1207.70

A month without entries prints only the `TOTAL` line, with `0.00`. Amounts always have at least
one digit before the point, exactly two after it, and a `-` when negative. The month must be
`YYYY-MM` with a year from 2000 to 2099 and a month from 01 to 12.

`budget check LIMITS YYYY-MM FILE...` compares a month's spending with spending limits. LIMITS is a
text file with one limit per line, `CATEGORY AMOUNT`:

    # monthly limits
    food 200.00
    transport 30.00
    rent 950.00
    fun 50.00

Empty lines, lines of spaces and lines whose first field starts with `#` are ignored, as in
budget files. CATEGORY follows the rules of budget files. AMOUNT is 1 to 7 digits, a point and
exactly two digits, with no sign, and is not zero. A category has at most one limit. A line has
exactly two fields: a note is not allowed.

A category's spending in the month is the sum of its negative amounts in that month, over all the
files, without the sign; income does not count. `check` prints a line for each category whose
spending is over its limit, the largest excess first and equal excesses by name; categories without
a limit are not checked:

    $ budget check fixtures/limits.txt 2026-03 fixtures/budget.txt
    food over by 54.20 (spent 254.20 of 200.00)

If no category is over its limit it prints `within limits`.

## Errors

Errors go to stderr, nothing is printed on stdout, and the exit status is 1. The message is one of:

- `PATH line N: PROBLEM`, for a bad budget file (above), with PATH as given on the command line;
- `PATH line N: PROBLEM` for a bad limits file too. Its problem, checking the line in this order, is
  `expected CATEGORY AMOUNT` (not exactly two fields), `bad category`, `bad amount` or
  `duplicate category`. Only the first bad line is reported;
- `cannot read PATH`, with PATH as given, for any file that cannot be read;
- `usage: budget summary FILE... | budget month YYYY-MM FILE... | budget check LIMITS YYYY-MM FILE...`,
  for an unknown command, a missing file, a wrong number of arguments or a bad month.

The arguments are checked first. Then the files are read and checked in the order they are named
(for `check`, the limits file first), and the first error is reported.

Thorn's only way to write to stderr is the top-level `?` in `src/main.th`, which prefixes the
message with `PATH/src/main.th:2: error: `; the message itself follows the last `error: `.

## Code

- `src/main.th`: runs `budget.run(args)` and prints the result, or fails with its error.
- `src/budget.th`: everything else. Amounts are kept as integer cents.
  - `parse(text)` returns the `[Entry]` (`Entry(date,cents,cat)`) or the `line N: PROBLEM` message;
    `date_ok`, `cents` (0 when the amount is bad), `cat_ok` and `month_ok` validate fields.
  - `parse_limits(text)` returns a map category -> limit in cents, or a `line N: PROBLEM` message.
  - `summary(entries)`, `month(entries,ym)` and `check(entries,limits,ym)` build the report text;
    `money(cents)` formats an amount.
  - `load(file)`, `load_all(files)` and `load_limits(file)` read and parse files, adding the file name
    to a parse error and giving the `cannot read` error.
  - `run(argv)` dispatches a command and returns the text to print or the error message.
- `tests/parse.th`: budget file format and the error for each rule and their order.
- `tests/report.th`: `summary` and `month`, formatting, usage, read errors, and several files
  (using the files in `fixtures/`).
- `tests/limits.th`: limits file format and errors, `check`, ordering of the output, several
  files, and the order of argument and file errors.

## Build, run and test

A Thorn v1 project (`thorn.toml`); `THORN.md` is the reference for the language and the
`thorn` tool. From the project directory:

    thorn run -- summary fixtures/budget.txt fixtures/extra.txt
    thorn run -- month 2026-03 fixtures/budget.txt fixtures/extra.txt
    thorn run -- check fixtures/limits.txt 2026-03 fixtures/budget.txt
    thorn test                 # runs each test in tests/
    thorn build                # writes target/budget (target\budget.exe on Windows)
