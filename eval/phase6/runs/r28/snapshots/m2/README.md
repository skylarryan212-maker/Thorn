# laps

`laps` summarizes lap times recorded in a CSV file.

## Input

The first line of the file must be exactly `car,lap,ms`. Every other line is one lap, `car,lap,ms`:

- `car`: 1 to 20 characters, each a letter, digit, `-` or `_`.
- `lap`: the lap number, a whole number from 1. A car's laps must strictly increase down the
  file; other cars' laps may come in between.
- `ms`: the lap time in milliseconds, a whole number from 1 to 86,400,000.

`lap` and `ms` are written with 1 to 9 decimal digits and no sign. The file may end with a
newline; any other empty line is an error. A file with only the header is valid and has no
results.

## Commands

`laps summary [--min-laps N] FILE` prints one line of JSON:

    {"file":"laps.csv","results":[{"car":"Vega","laps":3,"best_ms":71425,"mean_ms":72248,"median_ms":72120},{"car":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,"median_ms":72460}]}

`file` is the file's name without its directories. Each result gives a car's number of laps,
its best lap time, its mean lap time and its median lap time. The mean is rounded down to a
whole millisecond. The median is the middle lap time once a car's times are sorted; when the
car has an even number of laps it is the mean of the two middle times, rounded down. Results
are ordered by best lap time, then by car name.

`laps table [--min-laps N] FILE` prints the same results as a table:

    POS CAR          LAPS     BEST     MEAN   MEDIAN      GAP
      1 Vega            3 1:11.425 1:12.248 1:12.120        -
      2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765

Times are `m:ss.mmm`, with the seconds always two digits. GAP is the difference between the
car's best lap and the leader's best lap, as `+s.mmm`; the leader shows `-`. POS is 3
characters wide, CAR 12 (a longer name widens its row), LAPS 4 and each time column 8. All
columns are right-aligned except CAR, with one space between columns.

`--min-laps N`, when given, must come directly before the file. Cars with fewer than N laps
are left out, and the leader is the quickest car that remains, so GAP is measured from it.
N is a whole number from 1, written with 1 to 9 decimal digits (leading zeros are allowed, so
`02` means 2). Without the option every car is included. The option is not accepted by
`laps car`.

`laps car FILE CAR` lists one car's laps with each lap's difference from that car's best lap.
The first of its best laps is marked `best`:

    Vega: 3 laps, best 1:11.425 on lap 2
      1 1:13.200 +1.775
      2 1:11.425 best
      3 1:12.120 +0.695

## Errors

On an error the program prints a message to standard error and exits with status 1, printing
nothing to standard output. The messages are:

- `usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE | laps car FILE CAR`
  for wrong arguments, including an `N` that is not a whole number from 1 written with 1 to 9
  digits, and any option that is not `--min-laps N` before the file; an argument starting with
  `--` is never taken as a file name;
- `cannot read FILE` when the file cannot be read;
- `line N: PROBLEM` for invalid input, where N counts the file's lines from 1 (the header) and
  PROBLEM is `expected car,lap,ms`, `bad car`, `bad lap`, `bad time`,
  `lap or time out of range` or `lap out of order`;
- `no such car: CAR` when `laps car` names a car with no laps in the file.

## Code

- `src/main.rs`: the entry point; prints the output, or the error and exits with status 1.
- `src/cli.rs`: command-line arguments and the commands.
- `src/parse.rs`: reading and validating lap files.
- `src/stats.rs`: each car's results, including the minimum-laps filter and the median.
- `src/report.rs`: the output of each command.
- `src/timefmt.rs`: time formatting.
- `src/model.rs`: data types and the error type.
- `src/lib.rs`: declares the modules.
- `tests/laps.rs`: the tests, run against `fixtures/laps.csv`, `fixtures/uneven.csv` (cars with
  1, 2 and 4 laps, for the minimum-laps filter and the median) and `fixtures/gaps.csv` (three
  cars for the GAP column).

## Build, run and test

Rust (2021 edition), standard library only. From the project directory:

    cargo run -- table fixtures/laps.csv
    cargo test
    cargo build --release      # writes target/release/laps
