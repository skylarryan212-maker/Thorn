# laps

`laps` summarizes lap times recorded in a CSV file.

## Input

The first line of the file is the header, either exactly `driver,lap,ms` or exactly `driver,lap,ms,tyre`.
The older headers `car,lap,ms` and `car,lap,ms,tyre` are still accepted and mean the same thing.
Every other line is one lap:

- `driver`: 1 to 20 characters, each a letter, digit, `-` or `_`.
- `lap`: the lap number, a whole number from 1. A driver's laps must strictly increase down the
  file; other drivers' laps may come in between.
- `ms`: the lap time in milliseconds, a whole number from 1 to 86,400,000.
- `tyre` (only with the `driver,lap,ms,tyre` header): the tyre used on that lap, `S` (soft),
  `M` (medium) or `H` (hard). Other letters, including lower case, are an error.

`lap` and `ms` are written with 1 to 9 decimal digits and no sign. The file may end with a
newline; any other empty line is an error. A file with only the header is valid and has no
results.

A file with the `driver,lap,ms` header has no tyre information. The `driver,lap,ms,tyre` form adds
the tyre to every lap, and every line must then have exactly four fields.

Example with tyres (`fixtures/tyres.csv`):

    driver,lap,ms,tyre
    Vega,1,73200,M
    Comet,1,73010,S
    Vega,2,71425,S
    Comet,2,72460,S
    Vega,3,72120,H
    Comet,3,72190,M
    Vega,4,71900,S

## Commands

`laps summary [--min-laps N] FILE` prints one line of JSON:

    {"file":"laps.csv","results":[{"driver":"Vega","laps":3,"best_ms":71425,"mean_ms":72248,"median_ms":72120,"tyres":[]},{"driver":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,"median_ms":72460,"tyres":[]}]}

`file` is the file's name without its directories. Each result gives a driver's number of laps,
its best lap time, its mean lap time and its median lap time. The mean is rounded down to a
whole millisecond. The median is the middle lap time once the times are sorted; when the driver
has an even number of laps it is the mean of the two middle times, rounded down. `tyres` lists
the tyres the driver used, as strings in the order `S`, `M`, `H`; it is `[]` for a file without
tyres. Results are ordered by best lap time, then by driver name.

For `fixtures/tyres.csv` the first result is
`{"driver":"Vega","laps":4,"best_ms":71425,"mean_ms":72161,"median_ms":72010,"tyres":["S","M","H"]}`.

`laps table [--min-laps N] FILE` prints the same results as a table:

    POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP
      1 Vega            3 1:11.425 1:12.248 1:12.120        -
      2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765

Times are `m:ss.mmm`. GAP is the difference between the driver's best lap and the leader's best
lap, as `+s.mmm`; the leader shows `-`. POS is 3 characters wide, DRIVER 12 (a longer name
widens its row), LAPS 4 and each time column (BEST, MEAN, MEDIAN, GAP) 8. All columns are
right-aligned except DRIVER, with one space between columns.

### `--min-laps N`

`summary` and `table` accept `--min-laps N` before the file. Drivers with fewer than N laps are
left out, and the leader is the quickest driver that remains. N is a whole number from 1, written
with 1 to 9 decimal digits (leading zeros are allowed, so `03` is 3). Anything else is a usage
error. Without the option every driver is included. The option does not apply to `driver`.

For example, with `laps table --min-laps 3 FILE` a driver with only two laps is left out even if
it has the quickest lap.

`laps driver FILE DRIVER` lists one driver's laps with each lap's difference from that driver's best lap.
`laps car FILE CAR` is the same command under its older name. The first of the driver's best
laps is marked `best`. In a file with tyres, each lap line ends with the lap's tyre:

    Vega: 3 laps, best 1:11.425 on lap 2
      1 1:13.200 +1.775
      2 1:11.425 best
      3 1:12.120 +0.695

    Vega: 4 laps, best 1:11.425 on lap 2       (tyres.csv)
      1 1:13.200 +1.775 M
      2 1:11.425 best S
      3 1:12.120 +0.695 H
      4 1:11.900 +0.475 S

`laps tyres FILE` prints one line for each driver and each tyre the driver used: the driver, the tyre,
the number of laps on that tyre, and the best and mean lap times on that tyre (the mean
rounded down). Drivers come in the same order as in `summary`, and each driver's tyres in the order
`S`, `M`, `H`. The fields are separated by single spaces. `--min-laps` does not apply to
`tyres`. A file without tyres gives no output at all, not even a blank line:

    Vega S 2 1:11.425 1:11.662
    Vega M 1 1:13.200 1:13.200
    Vega H 1 1:12.120 1:12.120
    Comet S 2 1:12.460 1:12.735
    Comet M 1 1:12.190 1:12.190

## Errors

On an error the program prints a message to standard error and exits with status 1, printing
nothing to standard output. The messages are:

- `usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE | laps driver FILE DRIVER | laps tyres FILE`
  for wrong arguments, including an `N` that is not a whole number from 1 (`car` is accepted
  in place of `driver`, but is not shown in the usage);
- `cannot read FILE` when the file cannot be read;
- `line N: PROBLEM` for invalid input, where N counts the file's lines from 1 (the header) and
  PROBLEM is `expected driver,lap,ms` (line 1 when the header is neither form, or a record in a
  file without tyres does not have three fields), `expected driver,lap,ms,tyre` (a record in a
  file with tyres does not have four fields), `bad driver`, `bad lap`, `bad time`, `bad tyre`,
  `lap or time out of range` or `lap out of order`;
- `no such driver: DRIVER` when `laps driver` names a driver with no laps in the file.

## Code

- `src/main.rs`: the entry point; prints the output, or the error and exits with status 1.
- `src/cli.rs`: command-line arguments and the commands.
- `src/parse.rs`: reading and validating lap files.
- `src/stats.rs`: each driver's results, including the `--min-laps` filter and the median, and
  each driver's results per tyre.
- `src/report.rs`: the output of each command.
- `src/timefmt.rs`: time formatting.
- `src/model.rs`: data types, tyres and the error type.
- `src/lib.rs`: declares the modules.
- `fixtures/laps.csv`: a file without tyres, with the older `car` header;
  `fixtures/tyres.csv`: a file with tyres.
- `tests/laps.rs`: the tests.

## Build, run and test

Rust (2021 edition), standard library only. From the project directory:

    cargo run -- table fixtures/laps.csv
    cargo run -- tyres fixtures/tyres.csv
    cargo test
    cargo build --release      # writes target/release/laps
