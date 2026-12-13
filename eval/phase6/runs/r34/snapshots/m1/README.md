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

`fixtures/budget.txt` is an example budget file.

## Usage

    budget summary FILE
    budget month FILE YYYY-MM

- `summary` prints the number of entries, the total income, the total spending (as a positive
  amount) and the balance (income minus spending).
- `month` prints the total of each category with entries in that month, lowest total first and equal
  totals by name, then the month's total as `TOTAL`. Each line is the name left-aligned in 20
  characters, a space, and the amount right-aligned in 10. A month without entries prints only
  `TOTAL  0.00`. The month must be `YYYY-MM`, year 2000 to 2099, month 01 to 12.

Amounts are printed with at least one digit before the point, two after, and a `-` when negative.

Errors go to stderr as `error: MESSAGE` (nothing on stdout) and the exit status is 1. Messages:
`cannot read FILE`, the usage message `usage: budget summary FILE | budget month FILE YYYY-MM`
(unknown command, wrong number of arguments, bad month), or a file error `line N: PROBLEM`.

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

- `src/lib.rs`: parsing and validation (`parse_budget`, `parse_date`, `parse_amount`,
  `valid_category`, `parse_month`), reports (`summary`, `month_report`), `format_cents`, and `run`,
  which executes a command from its arguments. Amounts are held as integer cents.
- `src/main.rs`: calls `run`, prints the output, or the error on stderr with exit status 1.
- `tests/budget.rs`: unit-style and command-line tests.
- `fixtures/budget.txt`: example budget file.

## Build, run and test

A Cargo project that uses only the standard library. From the project directory:

    cargo run -- summary fixtures/budget.txt
    cargo run -- month fixtures/budget.txt 2026-03
    cargo test
    cargo build --release      # writes target/release/budget (budget.exe on Windows)
