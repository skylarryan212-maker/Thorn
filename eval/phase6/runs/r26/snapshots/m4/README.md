# laps

`laps` summarizes lap times recorded in a CSV file.

## Input

The first line of the file is the header. It is either exactly `driver,lap,ms`, or exactly
`driver,lap,ms,tyre` when the file records the tyre used on each lap. The older headers
`car,lap,ms` and `car,lap,ms,tyre` are also accepted and mean the same. Every other line is one
lap:

- `driver`: 1 to 20 characters, each a letter, digit, `-` or `_`.
- `lap`: the lap number, a whole number from 1. A driver's laps must strictly increase down the
  file; other drivers' laps may come in between.
- `ms`: the lap time in milliseconds, a whole number from 1 to 86,400,000.
- `tyre`: only in a file whose header is `driver,lap,ms,tyre` (or `car,lap,ms,tyre`). It is the
  tyre used on the lap: `S` (soft), `M` (medium) or `H` (hard), written exactly so.

`lap` and `ms` are written with 1 to 9 decimal digits and no sign. The file may end with a
newline; any other empty line is an error. A file with only a header is valid and has no
results.

A file with a `driver,lap,ms` (or `car,lap,ms`) header has no tyre information. Its laps must
have exactly three fields, and the commands that show tyres show nothing for it.

The fixtures `fixtures/laps.csv` (no tyres) and `fixtures/tyres.csv` (with tyres) use the older
`car` headers, so they also show that those headers still work.

## Commands

`laps summary [--min-laps N] FILE` prints one line of JSON:

    {"file":"laps.csv","results":[{"driver":"Vega","laps":3,"best_ms":71425,"mean_ms":72248,"median_ms":72120,"tyres":[]},{"driver":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,"median_ms":72460,"tyres":[]}]}

`file` is the file's name without its directories. Each result gives a driver's number of laps,
its best lap time, its mean lap time and its median lap time. The mean is rounded down to a
whole millisecond. The median is the middle lap time once the times are sorted; when a driver
has an even number of laps, it is the mean of the two middle times, rounded down. Results are
ordered by best lap time, then by driver name.

`tyres` lists the tyres the driver used, as JSON strings in the order `S`, `M`, `H`, and is `[]`
for a file without tyres. For `fixtures/tyres.csv` the results end with
`"tyres":["S","M","H"]` for Vega and `"tyres":["S","M"]` for Comet.

`laps table [--min-laps N] FILE` prints the same results as a table:

    POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP
      1 Vega            3 1:11.425 1:12.248 1:12.120        -
      2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765

Times are `m:ss.mmm`, with the seconds always two digits. GAP is the difference between the
driver's best lap and the leader's best lap, as `+s.mmm`; the leader shows `-`. POS is 3
characters wide, DRIVER 12 (a longer name widens its row), LAPS 4 and each time column (BEST,
MEAN, MEDIAN) 8. All columns are right-aligned except DRIVER, with one space between columns.

`--min-laps N` is optional and must come directly after the command, before FILE. Drivers with
fewer than N laps are left out of the results; the leader and the GAP column are then based
on the drivers that remain. N is a whole number from 1, written with 1 to 9 digits (so leading
zeros such as `03` are allowed, and `0` is not). Any other value is a usage error. Without the
option, every driver is included:

    $ laps table --min-laps 3 fixtures/laps.csv

`laps driver FILE DRIVER` lists one driver's laps with each lap's difference from that driver's
best lap. The first of its best laps is marked `best`. In a file with tyres, each lap line ends
with the lap's tyre:

    Vega: 3 laps, best 1:11.425 on lap 2
      1 1:13.200 +1.775
      2 1:11.425 best
      3 1:12.120 +0.695

    Vega: 4 laps, best 1:11.425 on lap 2      (fixtures/tyres.csv)
      1 1:13.200 +1.775 M
      2 1:11.425 best S
      3 1:12.120 +0.695 H
      4 1:11.900 +0.475 S

`car` is an older name for the same command: `laps car FILE DRIVER` works too.
`--min-laps` is not accepted by `laps driver`.

`laps tyres FILE` prints one line for each driver and each tyre that driver used: the driver,
the tyre, the number of laps on that tyre, and the best and mean lap times on that tyre. The
mean is rounded down to a whole millisecond. Drivers come in the same order as in `summary`,
and each driver's tyres in the order `S`, `M`, `H`. `--min-laps` is not accepted by
`laps tyres`. A file without tyres gives no output, and the command exits with status 0:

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
  - `expected driver,lap,ms`, when the header is none of the four accepted forms, or when a
    record in a file without tyres does not have exactly three fields;
  - `expected driver,lap,ms,tyre`, when a record in a file with tyres does not have exactly four
    fields;
  - `bad driver`, `bad lap`, `bad time`, `bad tyre` (a tyre other than `S`, `M` or `H`),
    `lap or time out of range` or `lap out of order`;
- `no such driver: NAME` when `laps driver` (or `laps car`) names a driver with no laps in the
  file.

## Code

- `laps/__main__.py`: the entry point; prints the output, or the error and exits with status 1.
- `laps/cli.py`: command-line arguments and the commands.
- `laps/parse.py`: reading and validating lap files, with or without tyres.
- `laps/stats.py`: each driver's results, the median, the tyres each driver used, the
  minimum-laps filter, and each driver's results on each tyre.
- `laps/report.py`: the output of each command.
- `laps/timefmt.py`: time formatting.
- `laps/model.py`: data types, the tyre codes and the error type.
- `fixtures/laps.csv`: an example file without tyres.
- `fixtures/tyres.csv`: an example file with tyres.
- `tests/test_laps.py`: the tests.

## Build, run and test

Python 3.13, standard library only. From the project directory:

    python -m laps table fixtures/laps.csv
    python -m laps tyres fixtures/tyres.csv
    python -m unittest
