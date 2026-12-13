# laps

`laps` summarizes lap times recorded in a CSV file.

## Input

The first line of the file is one of two headers:

- `driver,lap,ms`: every other line is one lap, `driver,lap,ms`. The file has no tyre information.
- `driver,lap,ms,tyre`: every other line is one lap, `driver,lap,ms,tyre`, with the tyre used on that
  lap.

The older headers `car,lap,ms` and `car,lap,ms,tyre` are still accepted and read the same way.

Each lap is:

- `driver`: 1 to 20 characters, each a letter, digit, `-` or `_`.
- `lap`: the lap number, a whole number from 1. A driver's laps must strictly increase down the
  file; other drivers' laps may come in between.
- `ms`: the lap time in milliseconds, a whole number from 1 to 86,400,000.
- `tyre` (only with the second header): `S` (soft), `M` (medium) or `H` (hard).

`lap` and `ms` are written with 1 to 9 decimal digits and no sign. The file may end with a
newline; any other empty line is an error. A file with only a header is valid and has no
results.

## Commands

`laps summary [--min-laps N] FILE` prints one line of JSON:

    {"file":"laps.csv","results":[{"driver":"Vega","laps":3,"best_ms":71425,"mean_ms":72248,"median_ms":72120,"tyres":[]},{"driver":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,"median_ms":72460,"tyres":[]}]}

`file` is the file's name without its directories. Each result gives a driver's number of laps,
its best lap time, its mean lap time and its median lap time. The mean and the median are each
rounded down to a whole millisecond. The median of an odd number of laps is the middle time once
the times are sorted; for an even number it is the mean of the two middle times. Results are
ordered by best lap time, then by driver name.

The `tyres` field is the list of tyres the driver used, as JSON strings in the order `S`, `M`, `H`.
It is `[]` in a file without tyres; with tyres it looks like `"tyres":["S","M","H"]`.

`laps table [--min-laps N] FILE` prints the same results as a table:

    POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP
      1 Vega            3 1:11.425 1:12.248 1:12.120        -
      2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765

Times are `m:ss.mmm`, with the seconds always two digits. GAP is the difference between the
driver's best lap and the leader's best lap, as `+s.mmm`; the leader shows `-`. POS is 3
characters wide, DRIVER 12 (a longer name widens its row), LAPS 4 and each of the time columns
(BEST, MEAN, MEDIAN) 8. All columns are right-aligned except DRIVER, with one space between columns.

### `--min-laps N`

`summary` and `table` accept `--min-laps N` before the file. Drivers with fewer than N laps are
left out, and the leader is the quickest driver that remains. Without the option every driver is
included. N is written with 1 to 9 digits (leading zeros are allowed) and must be at least 1;
anything else is a usage error. `driver` and `tyres` do not take this option.

    $ laps table --min-laps 2 fixtures/uneven.csv
    POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP
      1 Vega            3 1:11.425 1:12.248 1:12.120        -
      2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765

`laps driver FILE DRIVER` lists one driver's laps with each lap's difference from that driver's best lap.
`laps car FILE CAR` is an older name for the same command, and still works.
The first of its best laps is marked `best`. In a file with tyres, each lap line ends with the
lap's tyre:

    Vega: 4 laps, best 1:11.425 on lap 2
      1 1:13.200 +1.775 M
      2 1:11.425 best S
      3 1:12.120 +0.695 H
      4 1:11.900 +0.475 S

In a file without tyres the lap lines end after the difference.

`laps tyres FILE` prints one line for each driver and each tyre it used: the driver, the tyre, the
number of laps on that tyre, and the best and mean lap times on that tyre (the mean rounded
down). Drivers come in the same order as in `summary`, and each driver's tyres in the order `S`, `M`,
`H`. The fields are separated by single spaces. `--min-laps` does not apply. A file without
tyres gives no output at all.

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
  - `expected driver,lap,ms` for a record without exactly three fields in a file without tyres;
  - `expected driver,lap,ms,tyre` for a record without exactly four fields in a file with tyres;
  - `bad driver`, `bad lap`, `bad time`, `lap or time out of range` or `lap out of order`;
  - `bad tyre` for a fourth field other than `S`, `M` or `H`.
  A header other than the four listed above is `line 1: expected driver,lap,ms`;
- `no such driver: DRIVER` when `laps driver` names a driver with no laps in the file.

## Fixtures

- `fixtures/laps.csv`: two drivers, three laps each, no tyres.
- `fixtures/uneven.csv`: the same two drivers plus `Ghost`, who has one lap. Use it to try
  `--min-laps`.
- `fixtures/tyres.csv`: two drivers with tyres. Use it to try `tyres`.

## Code

- `src/main.rs`: the entry point; prints the output (nothing, if the output is empty), or the
  error and exits with status 1.
- `src/cli.rs`: command-line arguments, including `--min-laps`, and the commands.
- `src/parse.rs`: reading and validating lap files, with or without tyres.
- `src/stats.rs`: each driver's results, the median, each driver's tyres, the per-tyre results and the
  `--min-laps` filter.
- `src/report.rs`: the output of each command.
- `src/timefmt.rs`: time formatting.
- `src/model.rs`: data types (including the tyre type) and the error type.
- `src/lib.rs`: declares the modules.
- `tests/laps.rs`: the tests.

## Build, run and test

Rust (2021 edition), standard library only. From the project directory:

    cargo run -- table fixtures/laps.csv
    cargo run -- table --min-laps 2 fixtures/uneven.csv
    cargo run -- tyres fixtures/tyres.csv
    cargo test
    cargo build --release      # writes target/release/laps
