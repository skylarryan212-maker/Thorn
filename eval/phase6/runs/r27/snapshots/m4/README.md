# laps

`laps` summarizes lap times recorded in a CSV file.

## Input

The first line of the file is either `driver,lap,ms` or, for a file that records tyres,
`driver,lap,ms,tyre`. Every other line is one lap, with the same fields as the header:

- `driver`: 1 to 20 characters, each a letter, digit, `-` or `_`.
- `lap`: the lap number, a whole number from 1. A driver's laps must strictly increase down the
  file; other drivers' laps may come in between.
- `ms`: the lap time in milliseconds, a whole number from 1 to 86,400,000.
- `tyre` (only with the `driver,lap,ms,tyre` header): the tyre used on that lap, `S` (soft),
  `M` (medium) or `H` (hard).

`lap` and `ms` are written with 1 to 9 decimal digits and no sign. The file may end with a
newline; any other empty line is an error. A file with only the header is valid and has no
results. A file with the `driver,lap,ms` header has no tyre information.

The former header names `car,lap,ms` and `car,lap,ms,tyre` are still accepted, with the same
rules; error messages quote the `driver` names.

`fixtures/tyres.csv` is an example file with tyres:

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
whole millisecond. The median is the middle lap time once the times are sorted; when a driver has
an even number of laps it is the mean of the two middle times, rounded down to a whole
millisecond. `tyres` lists the tyres the driver used, as JSON strings in the order `S`, `M`, `H`;
it is `[]` for a file without tyres. Results are ordered by best lap time, then by driver name.

For `fixtures/tyres.csv` the first result is
`{"driver":"Vega","laps":4,"best_ms":71425,"mean_ms":72161,"median_ms":72010,"tyres":["S","M","H"]}`
and the second is Comet with `"tyres":["S","M"]`.

`laps table [--min-laps N] FILE` prints the same results as a table:

    POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP
      1 Vega            3 1:11.425 1:12.248 1:12.120        -
      2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765

Times are `m:ss.mmm`. GAP is the difference between the driver's best lap and the leader's best
lap, as `+s.mmm`; the leader shows `-`. POS is 3 characters wide, DRIVER 12 (a longer name
widens its row), LAPS 4 and each time column (BEST, MEAN, MEDIAN) 8. All columns are
right-aligned except DRIVER, with one space between columns.

`--min-laps N` (summary and table only) goes before FILE. Drivers with fewer than N laps are left
out, and the leader is the quickest driver that remains. N is written with 1 to 9 decimal digits
and must be at least 1; any other N is a usage error. Without the option every driver is included.
A driver left out of the results has no row in the output, so with every driver left out, `summary`
gives an empty `results` list and `table` prints only its header line.

`laps driver FILE DRIVER` lists one driver's laps with each lap's difference from that driver's best lap.
The first of its best laps is marked `best`:

    Vega: 3 laps, best 1:11.425 on lap 2
      1 1:13.200 +1.775
      2 1:11.425 best
      3 1:12.120 +0.695

`laps car FILE DRIVER` is the former name of `laps driver FILE DRIVER` and still works.

In a file with tyres, each lap line ends with a space and the lap's tyre:

    Vega: 4 laps, best 1:11.425 on lap 2
      1 1:13.200 +1.775 M
      2 1:11.425 best S
      3 1:12.120 +0.695 H
      4 1:11.900 +0.475 S

`laps tyres FILE` prints one line for each driver and each tyre it used: the driver, the tyre, the
number of laps on that tyre, and the best and mean lap times on that tyre (the mean rounded
down). Drivers come in the same order as in `summary`, and each driver's tyres in the order `S`, `M`,
`H`. Fields are separated by single spaces, with no alignment. `--min-laps` does not apply to
this command. A file without tyres prints nothing.

    Vega S 2 1:11.425 1:11.662
    Vega M 1 1:13.200 1:13.200
    Vega H 1 1:12.120 1:12.120
    Comet S 2 1:12.460 1:12.735
    Comet M 1 1:12.190 1:12.190

## Errors

On an error the program prints a message to standard error and exits with status 1, printing
nothing to standard output. The messages are:

- `usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE | laps driver FILE DRIVER | laps tyres FILE`
  for wrong arguments, including a bad N;
- `cannot read FILE` when the file cannot be read;
- `line N: PROBLEM` for invalid input, where N counts the file's lines from 1 (the header) and
  PROBLEM is `expected driver,lap,ms` (or `expected driver,lap,ms,tyre` in a file with tyres), `bad driver`,
  `bad lap`, `bad time`, `bad tyre` (a tyre other than `S`, `M` or `H`),
  `lap or time out of range` or `lap out of order`. A header that is neither form is
  `line 1: expected driver,lap,ms`;
- `no such driver: DRIVER` when `laps driver` names a driver with no laps in the file.

## Code

- `src/main.th`: the entry point; prints the output (nothing, when a command has none), or
  stops with the error (status 1).
- `src/cli.th`: command-line arguments and the commands.
- `src/parse.th`: reading and validating lap files.
- `src/stats.th`: each driver's results, and the `--min-laps` filter.
- `src/report.th`: the output of each command.
- `src/timefmt.th`: time formatting.
- `src/model.th`: data types.
- `tests/*.th`: the tests. Each test is a program that panics when a check fails. `commands.th`
  checks the commands and their errors, `parse.th` the input rules, `stats.th` the medians
  and the `--min-laps` filter, `format.th` the time and GAP formats, and `tyres.th` the tyre
  support.
- `fixtures/`: `laps.csv` (no tyres) and `tyres.csv` (with tyres).

## Build, run and test

A Thorn v1 project (`thorn.toml`); `THORN.md` is the reference for the language and the
`thorn` tool. From the project directory:

    thorn run -- table fixtures/laps.csv
    thorn test
    thorn build                # writes target/laps (target\laps.exe on Windows)
