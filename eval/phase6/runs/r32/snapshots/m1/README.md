# budget

`budget` reports on a personal budget kept in a text file. `fixtures/budget.txt` is an example.

## Usage

    budget summary FILE
    budget month FILE YYYY-MM

Run it from the project directory as `python -m budget ...`.

    $ python -m budget summary fixtures/budget.txt
    entries 9
    income 5000.00
    spending 2189.70
    balance 2810.30

    $ python -m budget month fixtures/budget.txt 2026-03
    rent                    -950.00
    food                    -254.20
    transport                -23.00
    salary                  2500.00
    TOTAL                   1272.80

- `summary` prints the number of entries, the total income, the total spending (a positive
  amount) and the balance (income minus spending).
- `month` prints the total of each category with entries in that month, lowest total first and
  equal totals by name, then the month's `TOTAL`. Each line is the name left-aligned in 20
  characters, a space, and the amount right-aligned in 10. A month without entries prints only
  `TOTAL` with `0.00`. `YYYY-MM` needs a year from 2000 to 2099 and a month from 01 to 12.

Amounts are printed with at least one digit before the point, exactly two after, and a `-` when
negative.

## Budget file format

Each line is an entry `DATE AMOUNT CATEGORY`, optionally followed by a note (ignored):

    2026-03-01 +2500.00 salary March pay
    2026-03-02 -54.20 food weekly shop

- Fields are separated by one or more spaces (not tabs). Empty lines, lines of spaces and lines
  whose first field starts with `#` are ignored.
- DATE is `YYYY-MM-DD`, an existing date with a year from 2000 to 2099.
- AMOUNT is an optional `+` or `-`, 1 to 7 digits, a point and exactly two digits; not zero.
  Negative is spending, positive is income.
- CATEGORY is 1 to 20 characters: lowercase letters, digits or `-`.
- Entries must be in date order (the same date may repeat).
- The file is read as UTF-8; `\n` and `\r\n` line endings are accepted.

## Errors

Errors go to stderr as `error: MESSAGE`, nothing is printed on stdout, and the exit status is 1.
The messages are:

- `line N: PROBLEM` for the first bad line (N counts from 1), where PROBLEM, checked in this
  order, is `expected DATE AMOUNT CATEGORY` (fewer than three fields), `bad date`, `bad amount`,
  `bad category` or `out of date order`;
- `cannot read FILE` when the file cannot be read (missing, a directory, not UTF-8, ...);
- `usage: budget summary FILE | budget month FILE YYYY-MM` for an unknown command, a wrong
  number of arguments or an invalid month.

## Code

Python 3, standard library only.

- `budget/parser.py`: parsing and validation of budget files (`Entry`, `BudgetError`, `read_file`).
- `budget/report.py`: the summary and month reports and amount formatting. Amounts are integer cents.
- `budget/cli.py`: argument handling and error output; `budget/__main__.py` is the entry point.
- `tests/`: unit tests (`test_parser.py`, `test_cli.py`).

## Test

    python -m unittest        # runs the tests in tests/
