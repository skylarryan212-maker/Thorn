# laps

`laps` summarizes lap times recorded in a CSV file.

## Input

The first line of the file must be exactly `driver,lap,ms` or `driver,lap,ms,tyre`. Every other
line is one lap, `driver,lap,ms` or, in a file whose header has `tyre`, `driver,lap,ms,tyre`. The
older headers `car,lap,ms` and `car,lap,ms,tyre` are still accepted and mean the same:

- `driver`: 1 to 20 characters, each a letter, digit, `-` or `_`.
- `lap`: the lap number, a whole number from 1. A driver's laps must strictly increase down the
  file; other drivers' laps may come in between.
- `ms`: the lap time in milliseconds, a whole number from 1 to 86,400,000.
- `tyre` (only in a file with the `tyre` header; every record then has it): `S`, `M` or `H`
  (soft, medium, hard).

`lap` and `ms` are written with 1 to 9 decimal digits and no sign. The file may end with a
newline; any other empty line is an error. A file with only the header is valid and has no
results. A file with the `driver,lap,ms` (or `car,lap,ms`) header has no tyre information.

## Commands

`laps summary [--min-laps N] FILE` prints one line of JSON:

    {"file":"laps.csv","results":[{"driver":"Vega","laps":3,"best_ms":71425,"mean_ms":72248,"median_ms":72120,"tyres":[]},{"driver":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,"median_ms":72460,"tyres":[]}]}

`file` is the file's name without its directories. Each result gives a driver's number of laps,
its best lap time, its mean lap time, its median lap time and the tyres it used. The mean is rounded down to a
whole millisecond. The median of an odd number of laps is the middle time once the times are
sorted; for an even number it is the mean of the two middle times, rounded down to a whole
millisecond. Results are ordered by best lap time, then by driver name. `tyres` is the list of the tyres the driver used, as
JSON strings in the order S, M, H, for example `"tyres":["S","M"]`; it is `[]` for a file without
tyres.

`--min-laps N`, written before the file, leaves out the drivers with fewer than N laps; the leader
is then the quickest driver that remains. N is a whole number from 1, written with 1 to 9 digits;
anything else is a usage error, reported before the file is read. Without the option every driver
is included. If no driver remains, `summary` has an empty `results` list and `table` prints only
its header line.

`laps table [--min-laps N] FILE` prints the same results as a table:

    POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP
      1 Vega            3 1:11.425 1:12.248 1:12.120        -
      2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765

Times are `m:ss.mmm`. GAP is the difference between the driver's best lap and the leader's best
lap, as `+s.mmm`; the leader shows `-`. POS is 3 characters wide, DRIVER 12 (a longer name
widens its row), LAPS 4 and each time column (BEST, MEAN, MEDIAN, GAP) 8. All columns are right-aligned except DRIVER, with
one space between columns.

`laps driver FILE DRIVER` lists one driver's laps with each lap's difference from that driver's
best lap. `laps car FILE DRIVER` does the same (`car` is an alias of `driver`).
The first of its best laps is marked `best`:

    Vega: 3 laps, best 1:11.425 on lap 2
      1 1:13.200 +1.775
      2 1:11.425 best
      3 1:12.120 +0.695

In a file with tyres, each lap line ends with a space and the lap's tyre (`  2 1:11.425 best S`);
without tyres nothing is added.

`laps tyres FILE` prints one line for each driver and each tyre it used: the driver, the tyre, the
number of laps on it, and the best and mean (rounded down) lap times on it, as `m:ss.mmm`,
separated by single spaces. Drivers come in the order of `summary` (all drivers; `--min-laps` does not
apply), and each driver's tyres in the order S, M, H. A file without tyres gives no output at all.
For this file:

    driver,lap,ms,tyre
    Vega,1,73200,M
    Comet,1,73010,S
    Vega,2,71425,S
    Comet,2,72460,S
    Vega,3,72120,H
    Comet,3,72190,M
    Vega,4,71900,S

the output is:

    Vega S 2 1:11.425 1:11.662
    Vega M 1 1:13.200 1:13.200
    Vega H 1 1:12.120 1:12.120
    Comet S 2 1:12.460 1:12.735
    Comet M 1 1:12.190 1:12.190

## Errors

On an error the program prints a message to standard error and exits with status 1, printing
nothing to standard output. The messages are:

- `usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE | laps driver FILE DRIVER | laps tyres FILE`
  for wrong arguments, including a bad `--min-laps` count;
- `cannot read FILE` when the file cannot be read;
- `line N: PROBLEM` for invalid input, where N counts the file's lines from 1 (the header) and
  PROBLEM is `expected driver,lap,ms`, `bad driver`, `bad lap`, `bad time`,
  `lap or time out of range`, `bad tyre` or `lap out of order`. In a file with the tyre header, a
  record that does not have exactly four fields is `expected driver,lap,ms,tyre`, and a fourth field
  other than `S`, `M` or `H` is `bad tyre`. A header that is neither form is
  `line 1: expected driver,lap,ms`;
- `no such driver: NAME` when `laps driver` (or `laps car`) names a driver with no laps in the file.

## Code

- `src/main.th`: the entry point; prints the output (nothing if it is empty), or stops with the error (status 1).
- `src/cli.th`: command-line arguments (including `--min-laps`) and the commands.
- `src/parse.th`: reading and validating lap files.
- `src/stats.th`: each driver's results (best, mean, median, tyres), the `--min-laps` filter and the per-tyre results.
- `src/report.th`: the output of each command.
- `src/timefmt.th`: time formatting.
- `src/model.th`: data types.
- `fixtures/*.csv`: sample inputs: `laps.csv` is the example above; `mixed.csv` has drivers with 1, 2
  and 4 laps; `gaps.csv` has three drivers with one lap each; `times.csv` has laps with seconds
  below ten; `tyres.csv` and `tyres2.csv` have tyres.
- `tests/*.th`: the tests. Each test is a program that panics when a check fails.

## Build, run and test

A Thorn v1 project (`thorn.toml`); `THORN.md` is the reference for the language and the
`thorn` tool. From the project directory:

    thorn run -- table fixtures/laps.csv
    thorn run -- table --min-laps 3 fixtures/laps.csv
    thorn run -- tyres fixtures/tyres.csv
    thorn test
    thorn build                # writes target/laps (target\laps.exe on Windows)
