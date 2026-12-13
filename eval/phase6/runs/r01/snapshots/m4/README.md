# laps

`laps` summarizes lap times recorded in a CSV file.

## Input

The first line of the file must be exactly `driver,lap,ms` or `driver,lap,ms,tyre`. The older
headers `car,lap,ms` and `car,lap,ms,tyre` are also accepted, with the same meaning. Every other
line is one lap, `driver,lap,ms` or, under the tyre header, `driver,lap,ms,tyre`:

- `driver`: 1 to 20 characters, each a letter, digit, `-` or `_`.
- `lap`: the lap number, a whole number from 1. A driver's laps must strictly increase down the
  file; other drivers' laps may come in between.
- `ms`: the lap time in milliseconds, a whole number from 1 to 86,400,000.
- `tyre`: only under a header with `tyre`, where every record has it: `S`, `M` or `H`
  (soft, medium, hard). A file with a header without `tyre` has no tyre information.

`lap` and `ms` are written with 1 to 9 decimal digits and no sign. The file may end with a
newline; any other empty line is an error. A file with only the header is valid and has no
results.

## Commands

`laps summary [--min-laps N] FILE` prints one line of JSON:

    {"file":"laps.csv","results":[{"driver":"Vega","laps":3,"best_ms":71425,"mean_ms":72248,"median_ms":72120,"tyres":[]},{"driver":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,"median_ms":72460,"tyres":[]}]}

`file` is the file's name without its directories. Each result gives a driver's number of laps,
its best lap time, its mean lap time and its median lap time. The mean is rounded down to a
whole millisecond. The median of an odd number of laps is the middle time once the times are
sorted; for an even number it is the mean of the two middle times, rounded down to a whole
millisecond. `tyres` is the list of tyres the driver used, as JSON strings in the order S, M, H; it
is `[]` for a file without tyres. Results are ordered by best lap time, then by driver name.

`laps table [--min-laps N] FILE` prints the same results as a table:

    POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP
      1 Vega            3 1:11.425 1:12.248 1:12.120        -
      2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765

Times are `m:ss.mmm`. GAP is the difference between the driver's best lap and the leader's best
lap, as `+s.mmm`; the leader shows `-`. POS is 3 characters wide, DRIVER 12 (a longer name
widens its row), LAPS 4 and each time column (BEST, MEAN, MEDIAN, GAP) 8. All columns are right-aligned except DRIVER, with
one space between columns.

`--min-laps N`, written before the file in `summary` and `table`, leaves out the drivers with fewer
than N laps; the leader (and the GAP reference) is then the quickest driver that remains. N is a
whole number from 1, written with 1 to 9 digits; anything else is a usage error, reported before
the file is read. Without the option every driver is included. For example,
`laps table --min-laps 3 fixtures/laps.csv`.

`laps driver FILE DRIVER` lists one driver's laps with each lap's difference from that driver's
best lap. The first of its best laps is marked `best`. `laps car FILE DRIVER` is an alias:

    Vega: 3 laps, best 1:11.425 on lap 2
      1 1:13.200 +1.775
      2 1:11.425 best
      3 1:12.120 +0.695

In a file with tyres, each lap line ends with a space and the lap's tyre (`  1 1:13.200 +1.775 M`).

`laps tyres FILE` prints one line for each driver and each tyre it used: the driver, the tyre, the
number of laps, and the best and mean lap times on that tyre (the mean rounded down). Drivers come
in the same order as in `summary`, and each driver's tyres in the order S, M, H:

    Vega S 2 1:11.425 1:11.662
    Vega M 1 1:13.200 1:13.200
    Comet S 2 1:12.460 1:12.735

`--min-laps` does not apply to `tyres`. A file without tyres gives no output at all.

## Errors

On an error the program prints a message to standard error and exits with status 1, printing
nothing to standard output. The messages are:

- `usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE | laps driver FILE DRIVER | laps tyres FILE` for wrong arguments, including a bad `--min-laps` value;
- `cannot read FILE` when the file cannot be read;
- `line N: PROBLEM` for invalid input, where N counts the file's lines from 1 (the header) and
  PROBLEM is `expected driver,lap,ms` (a bad header, or a record of a file without tyres that
  does not have exactly three fields), `expected driver,lap,ms,tyre` (a record of a file with tyres
  that does not have exactly four fields), `bad driver`, `bad lap`, `bad time`, `bad tyre`,
  `lap or time out of range` or `lap out of order`;
- `no such driver: NAME` when `laps driver` (or `laps car`) names a driver with no laps in the file.

## Code

- `src/main.th`: the entry point; prints the output (nothing if it is empty), or stops with the error (status 1).
- `src/cli.th`: command-line arguments and the commands.
- `src/parse.th`: reading and validating lap files.
- `src/stats.th`: each driver's results (best, mean, median, tyres), each driver's results per tyre and the minimum-laps filter.
- `src/report.th`: the output of each command.
- `src/timefmt.th`: time formatting.
- `src/model.th`: data types.
- `fixtures/`: sample lap files (`laps.csv`; `mixed.csv` has drivers with 1 to 4 laps; `tyres.csv` has tyres; `drivers.csv` and `drivers_tyres.csv` use the `driver` headers; `gaps.csv` and `short.csv` cover GAP and seconds below ten).
- `tests/*.th`: the tests. Each test is a program that panics when a check fails.

## Build, run and test

A Thorn v1 project (`thorn.toml`); `THORN.md` is the reference for the language and the
`thorn` tool. From the project directory:

    thorn run -- table fixtures/laps.csv
    thorn test
    thorn build                # writes target/laps (target\laps.exe on Windows)
