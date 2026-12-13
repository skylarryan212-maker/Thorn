# laps

`laps` summarizes lap times recorded in a CSV file.

## Input

The first line of the file must be exactly `driver,lap,ms` or `driver,lap,ms,tyre`. The older
headers `car,lap,ms` and `car,lap,ms,tyre` (from before "car" was renamed to "driver") are
accepted too and mean the same. Every other line is one lap, `driver,lap,ms` (or
`driver,lap,ms,tyre` when the header has the tyre column):

- `driver`: 1 to 20 characters, each a letter, digit, `-` or `_`.
- `lap`: the lap number, a whole number from 1. A driver's laps must strictly increase down the
  file; other drivers' laps may come in between.
- `ms`: the lap time in milliseconds, a whole number from 1 to 86,400,000.
- `tyre`: only in files whose header has the tyre column: `S`, `M` or `H` (soft, medium, hard).
  A file with the header `driver,lap,ms` (or `car,lap,ms`) has no tyre information.

`lap` and `ms` are written with 1 to 9 decimal digits and no sign. The file may end with a
newline; any other empty line is an error. A file with only the header is valid and has no
results.

## Commands

`laps summary [--min-laps N] FILE` prints one line of JSON:

    {"file":"laps.csv","results":[{"driver":"Vega","laps":3,"best_ms":71425,"mean_ms":72248,"median_ms":72120},{"driver":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,"median_ms":72460}]}

`file` is the file's name without its directories. Each result gives a driver's number of laps,
its best, mean and median lap times. The mean is rounded down to a whole millisecond. The
median of an odd number of laps is the middle time once the times are sorted; for an even
number it is the mean of the two middle times, rounded down to a whole millisecond. Results
are ordered by best lap time, then by driver name.

`laps table [--min-laps N] FILE` prints the same results as a table:

    POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP
      1 Vega            3 1:11.425 1:12.248 1:12.120        -
      2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765

Times are `m:ss.mmm`. GAP is the difference between the driver's best lap and the leader's best
lap, as `+s.mmm`; the leader shows `-`. POS is 3 characters wide, DRIVER 12 (a longer name
widens its row), LAPS 4 and each time column 8. All columns are right-aligned except DRIVER, with
one space between columns.

`--min-laps N`, written before the file, leaves out drivers with fewer than N laps; the leader
is then the quickest driver that remains (so GAP is measured from that driver). N is a whole number
from 1, written with 1 to 9 decimal digits and no sign; anything else is a usage error.
Without the option every driver is included. If no driver remains, `summary` has an empty `results`
list and `table` prints only its header line.

`summary` ends each result with `"tyres":[...]`: the tyres the driver used, as JSON strings in
the order S, M, H (`[]` for a file without tyres), for example
`{"driver":"Vega","laps":4,"best_ms":71425,"mean_ms":72161,"median_ms":72010,"tyres":["S","M","H"]}`.
`table` is the same for files with and without tyres.

`laps tyres FILE` prints one line for each driver and each tyre it used, giving the driver, the tyre,
the number of laps, and the best and mean (rounded down) lap times on that tyre. Drivers are in the
same order as in `summary`, and each driver's tyres in the order S, M, H. `--min-laps` does not
apply. A file without tyres, or with no laps, gives no output at all (not even an empty line).

    Vega S 2 1:11.425 1:11.662
    Vega M 1 1:13.200 1:13.200
    Vega H 1 1:12.120 1:12.120
    Comet S 2 1:12.460 1:12.735
    Comet M 1 1:12.190 1:12.190

`laps driver FILE DRIVER` (`laps car FILE DRIVER` is an alias) lists one driver's laps with
each lap's difference from that driver's best lap.
The first of its best laps is marked `best`. In a file with tyres, each lap line ends with a
space and the lap's tyre:

    Vega: 3 laps, best 1:11.425 on lap 2
      1 1:13.200 +1.775
      2 1:11.425 best
      3 1:12.120 +0.695

    Vega: 4 laps, best 1:11.425 on lap 2
      1 1:13.200 +1.775 M
      2 1:11.425 best S
      3 1:12.120 +0.695 H
      4 1:11.900 +0.475 S

## Errors

On an error the program prints a message to standard error and exits with status 1, printing
nothing to standard output. The messages are:

- `usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE | laps driver FILE DRIVER | laps tyres FILE`
  for wrong arguments (including a bad `--min-laps` value);
- `cannot read FILE` when the file cannot be read;
- `line N: PROBLEM` for invalid input, where N counts the file's lines from 1 (the header) and
  PROBLEM is `expected driver,lap,ms` (`expected driver,lap,ms,tyre` for a record of a file with
  tyres; a bad header is always `line 1: expected driver,lap,ms`), `bad driver`, `bad lap`, `bad time`,
  `lap or time out of range`, `lap out of order`, or, in a file with tyres, `bad tyre`;
- `no such driver: DRIVER` when `laps driver` names a driver with no laps in the file.

## Code

- `src/main.rs`: the entry point; prints the output, or the error and exits with status 1.
- `src/cli.rs`: command-line arguments and the commands.
- `src/parse.rs`: reading and validating lap files.
- `src/stats.rs`: each driver's results (best, mean, median, tyres), the minimum-laps filter and
  the per-tyre results.
- `src/report.rs`: the output of each command.
- `src/timefmt.rs`: time formatting.
- `src/model.rs`: data types and the error type.
- `src/lib.rs`: declares the modules.
- `fixtures/`: sample inputs. `laps.csv` is the main example (it keeps the old `car` header, to
  exercise that); `mixed.csv` has drivers with 1 to 4 laps (median and `--min-laps` tests);
  `gaps.csv` (gap to the leader), `pad.csv` (seconds below ten) and `tyres.csv` (a file with
  tyres).
- `tests/laps.rs`: the tests.

## Build, run and test

Rust (2021 edition), standard library only. From the project directory:

    cargo run -- table fixtures/laps.csv
    cargo run -- table --min-laps 3 fixtures/laps.csv
    cargo run -- tyres fixtures/tyres.csv
    cargo test
    cargo build --release      # writes target/release/laps
