# laps

`laps` summarizes lap times recorded in a CSV file.

## Input

The first line of the file must be exactly `driver,lap,ms` or `driver,lap,ms,tyre`. The second
form records the tyre used on each lap, and then every other line has four fields. With the first
form every other line is one lap, `driver,lap,ms`:

- `driver`: 1 to 20 characters, each a letter, digit, `-` or `_`.
- `lap`: the lap number, a whole number from 1. A driver's laps must strictly increase down the
  file; other drivers' laps may come in between.
- `ms`: the lap time in milliseconds, a whole number from 1 to 86,400,000.
- `tyre` (files with the second header only): the tyre used on the lap, `S` (soft), `M`
  (medium) or `H` (hard).

`lap` and `ms` are written with 1 to 9 decimal digits and no sign. The file may end with a
newline; any other empty line is an error. A file with only the header is valid and has no
results.

The headers `car,lap,ms` and `car,lap,ms,tyre` from before the rename are still accepted, with
the same meaning.

## Commands

`laps summary [--min-laps N] FILE` prints one line of JSON:

    {"file":"laps.csv","results":[{"driver":"Vega","laps":3,"best_ms":71425,"mean_ms":72248,"median_ms":72120,"tyres":[]},{"driver":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,"median_ms":72460,"tyres":[]}]}

`file` is the file's name without its directories. Each result gives a driver's number of laps,
its best lap time, its mean lap time rounded down to a whole millisecond, and its median lap
time. The median of an odd number of laps is the middle time once the times are sorted; for an
even number it is the mean of the two middle times, rounded down to a whole millisecond. Results
are ordered by best lap time, then by driver name. `tyres` lists the tyres the driver used, as
JSON strings in the order `S`, `M`, `H`; it is `[]` for a file without tyres.

`laps table [--min-laps N] FILE` prints the same results as a table:

    POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP
      1 Vega            3 1:11.425 1:12.248 1:12.120        -
      2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765

Times are `m:ss.mmm`, with seconds always two digits. GAP is the difference between each
driver's best lap and the leader's best lap, as `+s.mmm`; the leader shows `-`. POS is 3
characters wide, DRIVER 12 (a longer name widens its row), LAPS 4 and each time column 8. All
columns are right-aligned except DRIVER, with one space between columns.

`--min-laps N`, written after the command and before FILE, leaves out every driver with fewer
than N laps. The leader is then the quickest driver that remains. N is a whole number from 1,
written with 1 to 9 decimal digits like the numbers in the file (leading zeros are allowed, so
`003` is 3). Any other value is a usage error. Without the option every driver is included,
which is the same as `--min-laps 1`. If no driver has N laps, `summary` gives an empty `results`
list and `table` prints only its header line.

    $ laps table --min-laps 3 fixtures/laps.csv
    POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP
      1 Vega            3 1:11.425 1:12.248 1:12.120        -
      2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765

`laps driver FILE DRIVER` lists one driver's laps with each lap's difference from that driver's
best lap. The first of its best laps is marked `best`. In a file with tyres, each lap line ends
with the lap's tyre:

    Vega: 4 laps, best 1:11.425 on lap 2
      1 1:13.200 +1.775 M
      2 1:11.425 best S
      3 1:12.120 +0.695 H
      4 1:11.900 +0.475 S

`car FILE DRIVER` is an alias of `driver FILE DRIVER`.

`laps tyres FILE` prints one line for each driver and each tyre the driver used: the driver, the
tyre, the number of laps on that tyre, and the best and mean lap times on it (the mean rounded
down to a whole millisecond). Drivers come in the same order as in `summary`, and each driver's
tyres in the order `S`, `M`, `H`. `--min-laps` does not apply to it. A file without tyres gives
no output. For the file `tyres.csv` in `fixtures/`:

    $ laps tyres fixtures/tyres.csv
    Vega S 2 1:11.425 1:11.662
    Vega M 1 1:13.200 1:13.200
    Vega H 1 1:12.120 1:12.120
    Comet S 2 1:12.460 1:12.735
    Comet M 1 1:12.190 1:12.190

## Errors

On an error the program prints a message to standard error and exits with status 1, printing
nothing to standard output. The messages are:

- `usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE | laps driver FILE DRIVER | laps tyres FILE`
  for wrong arguments, including an invalid N;
- `cannot read FILE` when the file cannot be read;
- `line N: PROBLEM` for invalid input, where N counts the file's lines from 1 (the header) and
  PROBLEM is one of:
  - `expected driver,lap,ms`, for a record without exactly three fields in a file without tyres;
  - `expected driver,lap,ms,tyre`, for a record without exactly four fields in a file with tyres;
  - `bad driver`, `bad lap`, `bad time`, `bad tyre` (a tyre other than `S`, `M` or `H`),
    `lap or time out of range` or `lap out of order`;
- `line 1: expected driver,lap,ms` when the header is none of the accepted forms;
- `no such driver: NAME` when `laps driver` names a driver with no laps in the file.

## Code

- `laps/__main__.py`: the entry point; prints the output if there is any, or the error and exits
  with status 1.
- `laps/cli.py`: command-line arguments and the commands.
- `laps/parse.py`: reading and validating lap files, with or without tyres.
- `laps/stats.py`: each driver's results, the `--min-laps` filter, the median, and the per-tyre
  figures.
- `laps/report.py`: the output of each command.
- `laps/timefmt.py`: time formatting.
- `laps/model.py`: data types, the tyre names and the error type.
- `fixtures/laps.csv`: a file without tyres; `fixtures/tyres.csv`: a file with tyres.
- `tests/test_laps.py`: the tests.

## Build, run and test

Python 3.13, standard library only. From the project directory:

    python -m laps table fixtures/laps.csv
    python -m unittest
