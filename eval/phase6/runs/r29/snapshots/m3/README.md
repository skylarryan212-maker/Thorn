# laps

`laps` summarizes lap times recorded in a CSV file.

## Input

The first line of the file is the header. It is either `car,lap,ms` or, for a file that records
the tyre used on each lap, `car,lap,ms,tyre`. Every other line is one lap:

- `car`: 1 to 20 characters, each a letter, digit, `-` or `_`.
- `lap`: the lap number, a whole number from 1. A car's laps must strictly increase down the
  file; other cars' laps may come in between.
- `ms`: the lap time in milliseconds, a whole number from 1 to 86,400,000.
- `tyre`: only in a file whose header is `car,lap,ms,tyre`. One of `S` (soft), `M` (medium) or
  `H` (hard).

`lap` and `ms` are written with 1 to 9 decimal digits and no sign. The file may end with a
newline; any other empty line is an error. A file with only the header is valid and has no
results. A file without tyres has no tyre information, so `summary` gives an empty `tyres` list
for every car and `tyres` prints nothing.

## Commands

`laps summary [--min-laps N] FILE` prints one line of JSON:

    {"file":"laps.csv","results":[{"car":"Vega","laps":3,"best_ms":71425,"mean_ms":72248,"median_ms":72120,"tyres":[]},{"car":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,"median_ms":72460,"tyres":[]}]}

`file` is the file's name without its directories. Each result gives a car's number of laps,
its best lap time, its mean lap time and its median lap time. The mean and the median are each
rounded down to a whole millisecond. The median is the middle lap time once the times are
sorted; with an even number of laps it is the mean of the two middle times. `tyres` lists the
tyres the car used, as JSON strings in the order `S`, `M`, `H`; it is `[]` in a file without
tyres. Results are ordered by best lap time, then by car name.

`laps table [--min-laps N] FILE` prints the same results as a table:

    POS CAR          LAPS     BEST     MEAN   MEDIAN      GAP
      1 Vega            3 1:11.425 1:12.248 1:12.120        -
      2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765

Times are `m:ss.mmm`. GAP is the difference between the car's best lap and the leader's best
lap, as `+s.mmm`; the leader shows `-`. POS is 3 characters wide, CAR 12 (a longer name
widens its row), LAPS 4 and each of BEST, MEAN, MEDIAN and GAP 8. All columns are right-aligned
except CAR, with one space between columns.

`laps car FILE CAR` lists one car's laps with each lap's difference from that car's best lap.
The first of its best laps is marked `best`. In a file with tyres, each lap line ends with the
lap's tyre:

    Vega: 3 laps, best 1:11.425 on lap 2
      1 1:13.200 +1.775
      2 1:11.425 best
      3 1:12.120 +0.695

With the tyre file `fixtures/tyres.csv`:

    Vega: 4 laps, best 1:11.425 on lap 2
      1 1:13.200 +1.775 M
      2 1:11.425 best S
      3 1:12.120 +0.695 H
      4 1:11.900 +0.475 S

`laps tyres FILE` prints one line for each car and each tyre the car used: the car, the tyre,
the number of laps on that tyre, and its best and mean lap times (the mean rounded down to a
whole millisecond). Cars come in the same order as in `summary`, and each car's tyres in the
order `S`, `M`, `H`. It takes no `--min-laps` option. A file without tyres prints nothing.

    Vega S 2 1:11.425 1:11.662
    Vega M 1 1:13.200 1:13.200
    Vega H 1 1:12.120 1:12.120
    Comet S 2 1:12.460 1:12.735
    Comet M 1 1:12.190 1:12.190

### Minimum laps

`--min-laps N` goes after the command and before the file, as in `laps table --min-laps 3 FILE`.
It is available to `summary` and `table` only. Cars with fewer than N laps are left out of the
results. The leader is then the quickest car that remains, so POS and GAP are worked out from the
cars that are left. Without the option every car is included.

N is a whole number from 1, written with 1 to 9 decimal digits; leading zeros are allowed, so
`03` means 3. Anything else, such as `0`, `-1`, `+3`, `3.0` or a 10-digit number, is a usage
error.

## Errors

On an error the program prints a message to standard error and exits with status 1, printing
nothing to standard output. The messages are:

- `usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE | laps car FILE CAR | laps tyres FILE`
  for wrong arguments, including an invalid N;
- `cannot read FILE` when the file cannot be read;
- `line N: PROBLEM` for invalid input, where N counts the file's lines from 1 (the header) and
  PROBLEM is one of:
  - `expected car,lap,ms`, or `expected car,lap,ms,tyre` in a file with tyres, for a record
    with the wrong number of fields;
  - `bad car`, `bad lap`, `bad time`, `bad tyre` (a tyre other than `S`, `M` or `H`),
    `lap or time out of range` or `lap out of order`;
- `line 1: expected car,lap,ms` when the header is neither `car,lap,ms` nor `car,lap,ms,tyre`;
- `no such car: CAR` when `laps car` names a car with no laps in the file.

## Code

- `laps/__main__.py`: the entry point; prints the output, or the error and exits with status 1.
- `laps/cli.py`: command-line arguments and the commands.
- `laps/parse.py`: reading and validating lap files, with or without tyres.
- `laps/stats.py`: each car's results, including the minimum-laps filter, the median and the
  per-tyre figures.
- `laps/report.py`: the output of each command.
- `laps/timefmt.py`: time formatting.
- `laps/model.py`: data types and the error type.
- `fixtures/`: `laps.csv` (no tyres) and `tyres.csv` (with tyres).
- `tests/test_laps.py`: the tests.

## Build, run and test

Python 3.13, standard library only. From the project directory:

    python -m laps table fixtures/laps.csv
    python -m laps table --min-laps 3 fixtures/laps.csv
    python -m laps tyres fixtures/tyres.csv
    python -m unittest
