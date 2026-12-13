# budget

`budget` reports on a personal budget kept in a text file.

    $ budget summary fixtures/budget.txt
    entries 9
    income 5000.00
    spending 2189.70
    balance 2810.30

    $ budget month fixtures/budget.txt 2026-03
    rent                    -950.00
    food                    -254.20
    transport                -23.00
    salary                  2500.00
    TOTAL                   1272.80

`fixtures/budget.txt` is an example budget file and `fixtures/limits.txt` an example limits file.

## Usage

    budget summary FILE
    budget month FILE YYYY-MM
    budget check FILE LIMITS YYYY-MM

- `summary` prints the number of entries, the total income, the total spending (as a positive
  amount) and the balance (income minus spending).
- `month` prints the total of each category with entries in that month, lowest total first and equal
  totals by name, then the month's total as `TOTAL`. Each line is the name left-aligned in 20
  characters, a space, and the amount right-aligned in 10. A month without entries prints only
  `TOTAL  0.00`. The month must be `YYYY-MM`, year 2000 to 2099, month 01 to 12.

- `check` compares the month's spending with the limits in LIMITS (see below) and prints a line
  `CATEGORY over by EXCESS (spent SPENT of LIMIT)` for each category over its limit, the largest
  excess first and equal excesses by name, or `within limits` if there is none. A category's
  spending is the sum of its negative amounts in the month, without the sign; income does not count.
  Categories without a limit are not checked.

Amounts are printed with at least one digit before the point, two after, and a `-` when negative.

Errors go to stderr as `error: MESSAGE` (nothing on stdout) and the exit status is 1. Messages:
`cannot read FILE` (also for an unreadable LIMITS file), the usage message
`usage: budget summary FILE | budget month FILE YYYY-MM | budget check FILE LIMITS YYYY-MM`
(unknown command, wrong number of arguments, bad month), a budget file error `line N: PROBLEM`, or a
limits file error `limits line N: PROBLEM`. Arguments are checked first, then the files are read in
the order named (FILE, then LIMITS) and the first error is reported.

## Budget file format

Each line is an entry `DATE AMOUNT CATEGORY`, optionally followed by a note (ignored):

    2026-03-01 +2500.00 salary March pay
    2026-03-02 -54.20 food weekly shop

- Fields are separated by one or more spaces. Empty lines, lines of spaces and lines whose first
  field starts with `#` are ignored.
- DATE is `YYYY-MM-DD`, an existing date with a year from 2000 to 2099.
- AMOUNT is an optional `+` or `-`, 1 to 7 digits, a point and exactly two digits; it is not zero.
  Negative amounts are spending, positive amounts income.
- CATEGORY is 1 to 20 characters, each a lowercase letter, a digit or `-`.
- Entries are in date order (the same date may repeat).

The first bad line is reported as `line N: PROBLEM` (N counts from 1), where PROBLEM, checked in this
order, is `expected DATE AMOUNT CATEGORY` (fewer than three fields), `bad date`, `bad amount`,
`bad category` or `out of date order`.

## Code

- `src/lib.rs`: parsing and validation (`parse_budget`, `parse_limits`, `parse_date`, `parse_amount`,
  `valid_category`, `parse_month`), reports (`summary`, `month_report`, `check_report`), `format_cents`, and `run`,
  which executes a command from its arguments. Amounts are held as integer cents.
- `src/main.rs`: calls `run`, prints the output, or the error on stderr with exit status 1.
- `tests/budget.rs`: unit-style and command-line tests.
- `fixtures/budget.txt`, `fixtures/limits.txt`: example budget and limits files.

## Build, run and test

A Cargo project that uses only the standard library. From the project directory:

    cargo run -- summary fixtures/budget.txt
    cargo run -- month fixtures/budget.txt 2026-03
    cargo run -- check fixtures/budget.txt fixtures/limits.txt 2026-03
    cargo test
    cargo build --release      # writes target/release/budget (budget.exe on Windows)

## Limits file format

A text file with one limit per line, `CATEGORY AMOUNT`:

    # monthly limits
    food 200.00
    transport 30.00

    $ budget check fixtures/budget.txt fixtures/limits.txt 2026-03
    food over by 54.20 (spent 254.20 of 200.00)

- Empty lines, lines of spaces and lines whose first field starts with `#` are ignored.
- CATEGORY follows the rules of budget files. AMOUNT is 1 to 7 digits, a point and exactly two
  digits, with no sign, and is not zero. A category has at most one limit.
- The first bad line is reported as `limits line N: PROBLEM`, where PROBLEM, checked in this order,
  is `expected CATEGORY AMOUNT` (not exactly two fields), `bad category`, `bad amount` or
  `duplicate category`.
