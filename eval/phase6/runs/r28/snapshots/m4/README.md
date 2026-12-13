# laps

`laps` summarizes lap times recorded in a CSV file.

## Input

The first line of the file is the header. It is either exactly `driver,lap,ms` or, for a file that
records tyres, exactly `driver,lap,ms,tyre`. Every other line is one lap:

- `driver`: 1 to 20 characters, each a letter, digit, `-` or `_`.
- `lap`: the lap number, a whole number from 1. A driver's laps must strictly increase down the
  file; other drivers' laps may come in between.
- `ms`: the lap time in milliseconds, a whole number from 1 to 86,400,000.
- `tyre` (only in a file with the `driver,lap,ms,tyre` header): the tyre used on the lap, `S`
  (soft), `M` (medium) or `H` (hard). Capital letters only.

`lap` and `ms` are written with 1 to 9 decimal digits and no sign. The file may end with a
newline; any other empty line is an error. A file with only the header is valid and has no
results.

Files written before the rename use the headers `car,lap,ms` and `car,lap,ms,tyre`. They are
still read exactly as before, and their errors quote the new headers.

## Commands

`laps summary [--min-laps N] FILE` prints one line of JSON:

    {"file":"laps.csv","results":[{"driver":"Vega","laps":3,"best_ms":71425,"mean_ms":72248,"median_ms":72120,"tyres":[]},{"driver":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,"median_ms":72460,"tyres":[]}]}

`file` is the file's name without its directories. Each result gives a driver's number of laps,
its best lap time, its mean lap time and its median lap time. The mean is rounded down to a
whole millisecond. The median is the middle lap time once a driver's times are sorted; when the
driver has an even number of laps it is the mean of the two middle times, rounded down. `tyres`
lists the tyres the driver used, as JSON strings in the order `S`, `M`, `H`; it is `[]` for a
file without tyres. Results are ordered by best lap time, then by driver name.

`laps table [--min-laps N] FILE` prints the same results as a table:

    POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP
      1 Vega            3 1:11.425 1:12.248 1:12.120        -
      2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765

Times are `m:ss.mmm`, with the seconds always two digits. GAP is the difference between the
driver's best lap and the leader's best lap, as `+s.mmm`; the leader shows `-`. POS is 3
characters wide, DRIVER 12 (a longer name widens its row), LAPS 4 and each time column 8. All
columns are right-aligned except DRIVER, with one space between columns.

`--min-laps N`, when given, must come directly before the file. Drivers with fewer than N laps
are left out, and the leader is the quickest driver that remains, so GAP is measured from it.
N is a whole number from 1, written with 1 to 9 decimal digits (leading zeros are allowed, so
`02` means 2). Without the option every driver is included. The option is not accepted by
`laps driver` or `laps tyres`.

`laps driver FILE DRIVER` lists one driver's laps with each lap's difference from that driver's
best lap. The first of its best laps is marked `best`. In a file with tyres, each lap line ends
with the lap's tyre:

    Vega: 3 laps, best 1:11.425 on lap 2
      1 1:13.200 +1.775
      2 1:11.425 best
      3 1:12.120 +0.695

With tyres:

    Vega: 4 laps, best 1:11.425 on lap 2
      1 1:13.200 +1.775 M
      2 1:11.425 best S
      3 1:12.120 +0.695 H
      4 1:11.900 +0.475 S

`car FILE CAR` is the old name of `laps driver FILE DRIVER` and works the same way.

`laps tyres FILE` prints one line for each driver and each tyre they used: the driver, the tyre,
the number of laps on that tyre, and its best and mean lap times (the mean rounded down).
Drivers come in the same order as in `summary`, and each driver's tyres in the order `S`, `M`,
`H`. Fields are separated by single spaces. `--min-laps` does not apply to it. A file without
tyres prints nothing.

    Vega S 2 1:11.425 1:11.662
    Vega M 1 1:13.200 1:13.200
    Vega H 1 1:12.120 1:12.120
    Comet S 2 1:12.460 1:12.735
    Comet M 1 1:12.190 1:12.190

## Errors

On an error the program prints a message to standard error and exits with status 1, printing
nothing to standard output. The messages are:

- `usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE | laps driver FILE DRIVER | laps tyres FILE`
  for wrong arguments, including an `N` that is not a whole number from 1 written with 1 to 9
  digits, and any option that is not `--min-laps N` before the file; an argument starting with
  `--` is never taken as a file name;
- `cannot read FILE` when the file cannot be read;
- `line N: PROBLEM` for invalid input, where N counts the file's lines from 1 (the header) and
  PROBLEM is one of:
  - `expected driver,lap,ms`: the header is neither form, or a record of a file without tyres
    does not have exactly three fields;
  - `expected driver,lap,ms,tyre`: a record of a file with tyres does not have exactly four
    fields;
  - `bad driver`, `bad lap`, `bad time`, `lap or time out of range` or `lap out of order`;
  - `bad tyre`: the fourth field of a record is not `S`, `M` or `H`;
- `no such driver: DRIVER` when `laps driver` names a driver with no laps in the file.

## Code

- `src/main.rs`: the entry point; prints the output, or the error and exits with status 1.
- `src/cli.rs`: command-line arguments and the commands.
- `src/parse.rs`: reading and validating lap files, including the old `car` headers.
- `src/stats.rs`: each driver's results, including the minimum-laps filter, the median, and the
  results per tyre.
- `src/report.rs`: the output of each command.
- `src/timefmt.rs`: time formatting.
- `src/model.rs`: data types (laps, tyres, results) and the error type.
- `src/lib.rs`: declares the modules.
- `tests/laps.rs`: the tests, run against `fixtures/laps.csv`, `fixtures/uneven.csv` (drivers
  with 1, 2 and 4 laps, for the minimum-laps filter and the median), `fixtures/gaps.csv` (three
  drivers for the GAP column) and `fixtures/tyres.csv` (a file with tyres).

## Build, run and test

Rust (2021 edition), standard library only. From the project directory:

    cargo run -- table fixtures/laps.csv
    cargo run -- tyres fixtures/tyres.csv
    cargo test
    cargo build --release      # writes target/release/laps
