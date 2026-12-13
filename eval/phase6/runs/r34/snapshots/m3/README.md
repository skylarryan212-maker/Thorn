# budget

`budget` reports on personal budgets kept in text files, one file per account or all in one. Every
command works on the entries of all the budget files it is given, together.

    $ budget summary fixtures/budget.txt
    entries 9
    income 5000.00
    spending 2189.70
    balance 2810.30

    $ budget month 2026-03 fixtures/budget.txt fixtures/extra.txt
    rent                    -950.00
    food                    -279.30
    fun                      -40.00
    transport                -23.00
    salary                  2500.00
    TOTAL                   1207.70

    $ budget check fixtures/limits.txt 2026-03 fixtures/budget.txt
    food over by 54.20 (spent 254.20 of 200.00)

`fixtures/budget.txt` and `fixtures/extra.txt` are example budget files and `fixtures/limits.txt` an
example limits file.

## Usage

    budget summary FILE...
    budget month YYYY-MM FILE...
    budget check LIMITS YYYY-MM FILE...

The budget files come last, and at least one is required.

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

- the usage message
  `usage: budget summary FILE... | budget month YYYY-MM FILE... | budget check LIMITS YYYY-MM FILE...`
  for an unknown command, a missing or surplus argument (no budget file, for example), or a bad month;
- `cannot read FILE`, when a file cannot be read;
- `PATH line N: PROBLEM`, for an error in a budget or limits file (see below).

PATH is the file as given on the command line. The arguments are checked first; then the files are
read and checked in the order they are named (for `check`, the limits file first) and the first
error is reported.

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
- Entries are in date order within the file (the same date may repeat). The entries of different
  files may interleave: the order is checked in each file by itself.

The first bad line is reported as `PATH line N: PROBLEM` (N counts from 1), where PROBLEM, checked in
this order, is `expected DATE AMOUNT CATEGORY` (fewer than three fields), `bad date`, `bad amount`,
`bad category` or `out of date order`.

## Limits file format

A text file with one limit per line, `CATEGORY AMOUNT`:

    # monthly limits
    food 200.00
    transport 30.00

- Empty lines, lines of spaces and lines whose first field starts with `#` are ignored.
- CATEGORY follows the rules of budget files. AMOUNT is 1 to 7 digits, a point and exactly two
  digits, with no sign, and is not zero. A category has at most one limit.
- The first bad line is reported as `PATH line N: PROBLEM`, where PROBLEM, checked in this order,
  is `expected CATEGORY AMOUNT` (not exactly two fields), `bad category`, `bad amount` or
  `duplicate category`.

## Code

- `src/lib.rs`: parsing and validation (`parse_budget` for one budget file, `parse_limits`,
  `parse_date`, `parse_amount`, `valid_category`, `parse_month`), `load_budgets` (reads several
  budget files into one list of entries, naming the file in errors), reports (`summary`,
  `month_report`, `check_report`), `format_cents`, and `run`, which executes a command from its
  arguments. Amounts are held as integer cents.
- `src/main.rs`: calls `run`, prints the output, or the error on stderr with exit status 1.
- `tests/budget.rs`: unit-style and command-line tests.
- `fixtures/`: example budget files (`budget.txt`, `extra.txt`) and limits file (`limits.txt`).

## Build, run and test

A Cargo project that uses only the standard library. From the project directory:

    cargo run -- summary fixtures/budget.txt fixtures/extra.txt
    cargo run -- month 2026-03 fixtures/budget.txt fixtures/extra.txt
    cargo run -- check fixtures/limits.txt 2026-03 fixtures/budget.txt fixtures/extra.txt
    cargo test
    cargo build --release      # writes target/release/budget (budget.exe on Windows)
