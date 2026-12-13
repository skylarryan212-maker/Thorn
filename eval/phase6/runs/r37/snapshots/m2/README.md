# budget

`budget` reports on a personal budget kept in a text file.

    budget summary FILE
    budget month FILE YYYY-MM
    budget check FILE LIMITS YYYY-MM

`fixtures/budget.txt` is an example budget file and `fixtures/limits.txt` an example limits file.

## Budget file

Each line is an entry `DATE AMOUNT CATEGORY`, optionally followed by a note:

    2026-03-01 +2500.00 salary March pay
    2026-03-02 -54.20 food weekly shop

- Fields are separated by one or more spaces. Anything after the category is a note and is
  ignored. Empty lines, lines of spaces and lines whose first field starts with `#` are ignored.
- DATE is `YYYY-MM-DD`: a date that exists, with a year from 2000 to 2099.
- AMOUNT is an optional `+` or `-`, 1 to 7 digits, a point and exactly two digits, and is not
  zero. Negative amounts are spending, positive amounts income.
- CATEGORY is 1 to 20 characters, each a lowercase letter, a digit or `-`.
- Entries are in date order: an entry dated before the entry above it is an error. Entries may
  share a date.

A broken file gives the error `line N: PROBLEM`, N counting from 1. PROBLEM is the first that
applies of `expected DATE AMOUNT CATEGORY` (fewer than three fields), `bad date`, `bad amount`,
`bad category`, `out of date order`. The first bad line is the one reported.

## Commands

`budget summary FILE` prints the number of entries, the total income, the total spending (as a
positive amount) and the balance (income minus spending):

    $ budget summary fixtures/budget.txt
    entries 9
    income 5000.00
    spending 2189.70
    balance 2810.30

`budget month FILE YYYY-MM` prints the total of each category with entries in that month, lowest
total first and equal totals by name, then the month's total as `TOTAL`. Each line is the name
left-aligned in 20 characters, a space, and the amount right-aligned in 10:

    $ budget month fixtures/budget.txt 2026-03
    rent                    -950.00
    food                    -254.20
    transport                -23.00
    salary                  2500.00
    TOTAL                   1272.80

A month without entries prints only the `TOTAL` line, with `0.00`. The year must be 2000 to 2099
and the month 01 to 12.

`budget check FILE LIMITS YYYY-MM` compares a month's spending with limits. A category's spending
in a month is the sum of its negative amounts in that month, without the sign; income does not
count. It prints a line for each category whose spending is over its limit, the largest excess
first and equal excesses by name; a category exactly at its limit is not over, and categories
without a limit are not checked:

    $ budget check fixtures/budget.txt fixtures/limits.txt 2026-03
    food over by 54.20 (spent 254.20 of 200.00)

If no category is over its limit it prints `within limits`.

## Limits file

One limit per line, `CATEGORY AMOUNT`, with exactly two fields:

    # monthly limits
    food 200.00
    transport 30.00

Empty lines, lines of spaces and lines whose first field starts with `#` are ignored. CATEGORY
follows the rules of budget files. AMOUNT is 1 to 7 digits, a point and exactly two digits, with
no sign, and is not zero. A category has at most one limit.

A broken limits file gives the error `limits line N: PROBLEM`, PROBLEM being the first that
applies of `expected CATEGORY AMOUNT` (not exactly two fields), `bad category`, `bad amount`,
`duplicate category`. The first bad line is reported.

## Errors

Errors go to stderr as `error: MESSAGE`, nothing is printed on stdout, and the exit status is 1.
Messages: the file errors above; `cannot read FILE` (FILE as given, also for an unreadable limits
file); and, for an unknown command, a wrong number of arguments or an invalid month, the usage
message:

    usage: budget summary FILE | budget month FILE YYYY-MM | budget check FILE LIMITS YYYY-MM

For `check` the arguments are checked first; then the budget file and then the limits file are
read and checked, and the first error is reported.

## Code

- `src/entry.rs` – `Entry`, `Date`, and the parser (`parse`, plus `parse_date`, `parse_amount`,
  `parse_month`, `valid_category`) with `ParseError`/`Problem`. Amounts are kept in cents.
- `src/limits.rs` – `Limit` and the limits file parser (`parse`) with its `ParseError`/`Problem`.
- `src/report.rs` – `summary`, `month`, `check` and `format_amount`, returning the text to print.
- `src/cli.rs` – `run`: argument handling, reading the file; returns stdout text or an error message.
- `src/main.rs` – prints the result or the error and sets the exit status.
- `tests/budget.rs` – unit-style tests of the parser and reports, and tests of the built binary.

## Build, run and test

A Cargo project that uses only the standard library. From the project directory:

    cargo run -- summary fixtures/budget.txt
    cargo run -- month fixtures/budget.txt 2026-03
    cargo run -- check fixtures/budget.txt fixtures/limits.txt 2026-03
    cargo test
    cargo build --release      # writes target/release/budget (budget.exe on Windows)
