# laps

`laps` summarizes lap times recorded in a CSV file.

## Input

The first line of the file must be exactly `driver,lap,ms` or `driver,lap,ms,tyre`. Every other
line is one lap, written in the same form (`driver,lap,ms` or `driver,lap,ms,tyre`):

- `driver`: 1 to 20 characters, each a letter, digit, `-` or `_`.
- `lap`: the lap number, a whole number from 1. A driver's laps must strictly increase down the
  file; other drivers' laps may come in between.
- `ms`: the lap time in milliseconds, a whole number from 1 to 86,400,000.
- `tyre` (only in a file whose header has it, and then on every line): `S`, `M` or `H`, for soft,
  medium or hard. A file with the header `driver,lap,ms` has no tyre information.

`lap` and `ms` are written with 1 to 9 decimal digits and no sign. The file may end with a
newline; any other empty line is an error. A file with only the header is valid and has no
results.

The headers from before the rename, `car,lap,ms` and `car,lap,ms,tyre`, are still accepted, with
the first field holding the driver's name. Messages always quote the new header.

## Commands

`laps summary [--min-laps N] FILE` prints one line of JSON:

    {"file":"laps.csv","results":[{"driver":"Vega","laps":3,"best_ms":71425,"mean_ms":72248,"median_ms":72120,"tyres":[]},{"driver":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,"median_ms":72460,"tyres":[]}]}

`file` is the file's name without its directories. Each result gives a driver's number of laps,
its best lap time, its mean lap time and its median lap time. The mean is rounded down to a
whole millisecond. The median of an odd number of laps is the middle time once the times are
sorted; for an even number it is the mean of the two middle times, rounded down to a whole
millisecond. `tyres` lists the tyres the driver used, as JSON strings in the order S, M, H; it is
`[]` for a file without tyres. Results are ordered by best lap time, then by driver name.

`--min-laps N`, written before the file, leaves out drivers with fewer than N laps; the leader is
then the quickest driver that remains. N is a whole number from 1, written with 1 to 9 digits;
anything else is a usage error. Without the option every driver is included.

`laps table [--min-laps N] FILE` prints the same results as a table:

    POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP
      1 Vega            3 1:11.425 1:12.248 1:12.120        -
      2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765

Times are `m:ss.mmm`. GAP is the difference between the driver's best lap and the leader's best
lap, as `+s.mmm`; the leader shows `-`. `--min-laps` works as for `summary`. POS is 3 characters wide, DRIVER 12
(a longer name widens its row), LAPS 4 and each time column (BEST, MEAN, MEDIAN, GAP) 8. All
columns are right-aligned except DRIVER, with one space between columns.

`laps driver FILE DRIVER` lists one driver's laps with each lap's difference from that
driver's best lap. `car` is accepted as an alias of `driver`. The first of its best laps is
marked `best`:

    Vega: 3 laps, best 1:11.425 on lap 2
      1 1:13.200 +1.775
      2 1:11.425 best
      3 1:12.120 +0.695

In a file with tyres, each lap line ends with a space and the lap's tyre (`  1 1:13.200 +1.775 M`).

`laps tyres FILE` prints one line for each driver and each tyre it used: the driver, the tyre, the
number of laps on that tyre, and the best and mean lap times on that tyre (the mean rounded
down), separated by single spaces. Drivers come in the same order as in `summary`, and each driver's
tyres in the order S, M, H. `--min-laps` does not apply. A file without tyres gives no output.
With `fixtures/tyres.csv`:

    Vega S 2 1:11.425 1:11.662
    Vega M 1 1:13.200 1:13.200
    Vega H 1 1:12.120 1:12.120
    Comet S 2 1:12.460 1:12.735
    Comet M 1 1:12.190 1:12.190

## Errors

On an error the program prints a message to standard error and exits with status 1, printing
nothing to standard output. (A successful command whose output is empty, such as `laps tyres` on
a file without tyres, prints nothing at all.) The messages are:

- `usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE | laps driver FILE DRIVER | laps tyres FILE` for wrong arguments;
- `cannot read FILE` when the file cannot be read;
- `line N: PROBLEM` for invalid input, where N counts the file's lines from 1 (the header) and
  PROBLEM is `expected driver,lap,ms`, `bad driver`, `bad lap`, `bad time`,
  `lap or time out of range`, `lap out of order`, or, in a file with tyres,
  `expected driver,lap,ms,tyre` (a record without exactly four fields) or `bad tyre`; a header that
  is neither form is `line 1: expected driver,lap,ms`;
- `no such driver: DRIVER` when `laps driver` names a driver with no laps in the file.

## Code

- `src/main.rs`: the entry point; prints the output, or the error and exits with status 1.
- `src/cli.rs`: command-line arguments (including `--min-laps`) and the commands.
- `src/parse.rs`: reading and validating lap files, with or without tyres.
- `src/stats.rs`: each driver's results (best, mean and median lap, tyres used) and each driver's results per tyre.
- `src/report.rs`: the output of each command.
- `src/timefmt.rs`: time formatting.
- `src/model.rs`: data types and the error type.
- `src/lib.rs`: declares the modules.
- `tests/laps.rs`: the tests.
- `fixtures/laps.csv`, `fixtures/tyres.csv`: example inputs without and with tyres.

## Build, run and test

Rust (2021 edition), standard library only. From the project directory:

    cargo run -- table fixtures/laps.csv
    cargo test
    cargo build --release      # writes target/release/laps
