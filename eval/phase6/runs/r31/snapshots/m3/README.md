# budget

`budget` reports on a personal budget kept in text files, one per account. Every command takes one or
more budget files at the end of the command line and works on the entries of all of them together.

    $ budget summary fixtures/budget.txt
    entries 9
    income 5000.00
    spending 2189.70
    balance 2810.30

    $ budget month 2026-03 fixtures/budget.txt
    rent                    -950.00
    food                    -254.20
    transport                -23.00
    salary                  2500.00
    TOTAL                   1272.80

`fixtures/budget.txt` is an example budget file. With a second file, `fixtures/extra.txt`, the March
report covers both:

    $ budget month 2026-03 fixtures/budget.txt fixtures/extra.txt
    rent                    -950.00
    food                    -279.30
    fun                      -40.00
    transport                -23.00
    salary                  2500.00
    TOTAL                   1207.70

## Commands

- `budget summary FILE...` prints the number of entries, the total income, the total spending (as a
  positive amount) and the balance (income minus spending).
- `budget month YYYY-MM FILE...` prints the total of each category with entries in that month, lowest
  total first and equal totals by name, then the month's total as `TOTAL`. Each line is the name
  left-aligned in 20 characters, a space, and the amount right-aligned in 10. A month without
  entries prints only `TOTAL` with `0.00`. The year must be 2000-2099 and the month 01-12.

Amounts are printed with at least one digit before the point, exactly two after, and a `-` when
negative.

## Budget file format

Each line is an entry `DATE AMOUNT CATEGORY`, optionally followed by a note, which is ignored:

    2026-03-01 +2500.00 salary March pay
    2026-03-02 -54.20 food weekly shop

- Fields are separated by one or more spaces. Empty lines, lines of spaces and lines whose first
  field starts with `#` are ignored.
- DATE is `YYYY-MM-DD`, a date that exists, with a year from 2000 to 2099.
- AMOUNT is an optional `+` or `-`, 1 to 7 digits, a point and exactly two digits, and is not zero.
  Negative is spending, positive is income.
- CATEGORY is 1 to 20 characters, each a lowercase letter, a digit or `-`.
- Entries are in date order (entries may share a date). Each file must be in date order by itself;
  the entries of different files may interleave.

## Spending limits

`budget check LIMITS YYYY-MM FILE...` compares the month's spending with limits. LIMITS is a text
file with one limit per line, `CATEGORY AMOUNT`:

    # monthly limits
    food 200.00
    transport 30.00
    rent 950.00
    fun 50.00

- Empty lines, lines of spaces and lines whose first field starts with `#` are ignored.
- CATEGORY follows the rules of budget files. AMOUNT is 1 to 7 digits, a point and exactly two
  digits, with no sign, and is not zero. A category has at most one limit. There is no note.

A category's spending in a month is the sum of its negative amounts in that month, without the
sign; income does not count. `check` prints a line for each category whose spending is over its
limit (spending equal to the limit is within it), the largest excess first and equal excesses by
name. Categories without a limit are not checked.

    $ budget check fixtures/limits.txt 2026-03 fixtures/budget.txt
    food over by 54.20 (spent 254.20 of 200.00)

If no category is over its limit it prints `within limits`. `fixtures/limits.txt` is an example
limits file.

## Errors

Errors go to stderr as `error: MESSAGE`, nothing is printed on stdout, and the exit status is 1.

- `PATH line N: PROBLEM` for the first bad line of a budget file (N counts from 1), with PATH the
  file as given on the command line. PROBLEM is, checked in this order,
  `expected DATE AMOUNT CATEGORY` (fewer than three fields), `bad date`, `bad amount`,
  `bad category` or `out of date order`.
- `cannot read PATH`, with PATH the file as given.
- `PATH line N: PROBLEM` for the first bad line of the limits file (N counts from 1), with PATH the
  limits file as given. PROBLEM is,
  checked in this order, `expected CATEGORY AMOUNT` (not exactly two fields), `bad category`,
  `bad amount` or `duplicate category`.
- `usage: budget summary FILE... | budget month YYYY-MM FILE... | budget check LIMITS YYYY-MM FILE...`
  for an unknown command, a missing or misplaced argument (at least one budget file is needed) or
  an invalid month.

The arguments are checked first; then the files are read and checked in the order they are named
(for `check`, LIMITS first), and the first error is reported.

## Code

- `src/main.rs`: command line wrapper; reads the file, prints output or the error.
- `src/lib.rs`: `run` (argument dispatch, usage, reading the files) and month validation.
- `src/entry.rs`: `Entry` and the parser/validators (`parse_budget`). Amounts are kept in cents.
- `src/limits.rs`: `parse_limits` and `check_report`.
- `src/report.rs`: `summary_report`, `month_report` and `format_cents`.
- `tests/budget.rs`: unit-level tests of the library; `tests/cli.rs`: tests of the binary.

## Build, run and test

A Cargo project that uses only the standard library. From the project directory:

    cargo run -- summary fixtures/budget.txt fixtures/extra.txt
    cargo run -- month 2026-03 fixtures/budget.txt fixtures/extra.txt
    cargo run -- check fixtures/limits.txt 2026-03 fixtures/budget.txt
    cargo test
    cargo build --release      # writes target/release/budget (budget.exe on Windows)
