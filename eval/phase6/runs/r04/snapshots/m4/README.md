# laps

`laps` summarizes lap times recorded in a CSV file.

## Input

The first line of the file must be exactly `driver,lap,ms` or `driver,lap,ms,tyre`; the older
headers `car,lap,ms` and `car,lap,ms,tyre` are also accepted. Every other line is one lap,
`driver,lap,ms` (or `driver,lap,ms,tyre` when the header has `tyre`):

- `driver`: 1 to 20 characters, each a letter, digit, `-` or `_`.
- `lap`: the lap number, a whole number from 1. A driver's laps must strictly increase down the
  file; other drivers' laps may come in between.
- `ms`: the lap time in milliseconds, a whole number from 1 to 86,400,000.
- `tyre` (only in a file whose header has it, and then required on every lap): `S`, `M` or `H`
  (soft, medium, hard).

`lap` and `ms` are written with 1 to 9 decimal digits and no sign. The file may end with a
newline; any other empty line is an error. A file with only the header is valid and has no
results. A file without the `tyre` column has no tyre information.

## Commands

`laps summary [--min-laps N] FILE` prints one line of JSON:

    {"file":"laps.csv","results":[{"driver":"Vega","laps":3,"best_ms":71425,"mean_ms":72248,"median_ms":72120,"tyres":[]},{"driver":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,"median_ms":72460,"tyres":[]}]}

`file` is the file's name without its directories. Each result gives a driver's number of laps,
its best lap time, its mean lap time and its median lap time. The mean is rounded down to a
whole millisecond. The median of an odd number of laps is the middle time once the times are
sorted; for an even number it is the mean of the two middle times, rounded down to a whole
millisecond. Results are ordered by best lap time, then by driver name. Each result ends with
`"tyres"`: the tyres the driver used, as JSON strings in the order S, M, H (`[]` for a file without
tyres), for example `"tyres":["S","M"]`.

`--min-laps N`, written before the file, leaves out drivers with fewer than N laps; the leader is
the quickest driver that remains. N is a whole number from 1, written with 1 to 9 digits; anything
else is a usage error. Without the option every driver is included. If no driver remains, `results`
is empty (`summary`) or only the header is printed (`table`).

`laps table [--min-laps N] FILE` prints the same results as a table (with the same option):

    POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP
      1 Vega            3 1:11.425 1:12.248 1:12.120        -
      2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765

Times are `m:ss.mmm`. GAP is the difference between the driver's best lap and the leader's best
lap, as `+s.mmm`; the leader shows `-`. POS is 3 characters wide, DRIVER 12 (a longer name
widens its row), LAPS 4 and each time column (BEST, MEAN, MEDIAN, GAP) 8. All columns are
right-aligned except DRIVER, with one space between columns.

`laps driver FILE DRIVER` (`laps car FILE DRIVER` is an alias) lists one driver's laps with each
lap's difference from that driver's best lap. The first of its best laps is marked `best`. In a file with tyres each lap line ends with a space
and the lap's tyre:

    Vega: 3 laps, best 1:11.425 on lap 2
      1 1:13.200 +1.775
      2 1:11.425 best
      3 1:12.120 +0.695

With the tyre column (`fixtures/tyres.csv`) the lines read `  1 1:13.200 +1.775 M`,
`  2 1:11.425 best S` and so on.

`laps tyres FILE` prints one line for each driver and each tyre it used: the driver, the tyre, the
number of laps on that tyre, and the best and mean lap times on it (the mean rounded down), in
`m:ss.mmm`, separated by single spaces. Drivers come in the same order as in `summary`, and each
driver's tyres in the order S, M, H. `--min-laps` does not apply. A file without tyres gives no
output at all:

    Vega S 2 1:11.425 1:11.662
    Vega M 1 1:13.200 1:13.200
    Vega H 1 1:12.120 1:12.120
    Comet S 2 1:12.460 1:12.735
    Comet M 1 1:12.190 1:12.190

## Errors

On an error the program prints a message to standard error and exits with status 1, printing
nothing to standard output. The messages are:

- `usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE | laps driver FILE DRIVER | laps tyres FILE`
  for wrong arguments, including a bad `--min-laps` value;
- `cannot read FILE` when the file cannot be read;
- `line N: PROBLEM` for invalid input, where N counts the file's lines from 1 (the header) and
  PROBLEM is `expected driver,lap,ms`, `expected driver,lap,ms,tyre` (a record of a file with tyres
  without exactly four fields), `bad driver`, `bad lap`, `bad time`, `bad tyre`,
  `lap or time out of range` or `lap out of order`. A header that is none of the four accepted ones gives
  `line 1: expected driver,lap,ms`;
- `no such driver: DRIVER` when `laps driver` names a driver with no laps in the file.

## Code

- `src/main.th`: the entry point; prints the output (nothing if it is empty), or stops with the error (status 1).
- `src/cli.th`: command-line arguments and the commands.
- `src/parse.th`: reading and validating lap files.
- `src/stats.th`: each driver's results (best, mean, median, tyres), the minimum-laps filter and the
  per-tyre results.
- `src/report.th`: the output of each command.
- `src/timefmt.th`: time formatting.
- `src/model.th`: data types.
- `tests/*.th`: the tests (`commands.th` for the commands, `parse.th` for input, `stats.th` for
  the median and the filter, `timefmt.th` for time formatting). `fixtures/` holds the sample
  files they read (`drivers.csv` is `tyres.csv` with the `driver` header). Each test is a program that panics when a check fails.

## Build, run and test

A Thorn v1 project (`thorn.toml`); `THORN.md` is the reference for the language and the
`thorn` tool. From the project directory:

    thorn run -- table fixtures/laps.csv
    thorn test
    thorn build                # writes target/laps (target\laps.exe on Windows)
