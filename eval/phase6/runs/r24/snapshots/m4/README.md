# laps

`laps` summarizes lap times recorded in a CSV file.

## Input

The first line of the file must be exactly `driver,lap,ms` or `driver,lap,ms,tyre`. Every other
line is one lap, with the fields of that header:

- `driver`: 1 to 20 characters, each a letter, digit, `-` or `_`.
- `lap`: the lap number, a whole number from 1. A driver's laps must strictly increase down the
  file; other drivers' laps may come in between.
- `ms`: the lap time in milliseconds, a whole number from 1 to 86,400,000.
- `tyre` (only with the `driver,lap,ms,tyre` header): the tyre used on that lap, `S` (soft), `M`
  (medium) or `H` (hard).

`lap` and `ms` are written with 1 to 9 decimal digits and no sign. The file may end with a
newline; any other empty line is an error. A file with only the header is valid and has no
results. A file with the `driver,lap,ms` header has no tyre information.

Files written before the rename use the headers `car,lap,ms` and `car,lap,ms,tyre`; these are
still accepted, with the same meaning.

## Commands

`laps summary [--min-laps N] FILE` prints one line of JSON:

    {"file":"laps.csv","results":[{"driver":"Vega","laps":3,"best_ms":71425,"mean_ms":72248,"median_ms":72120,"tyres":[]},{"driver":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,"median_ms":72460,"tyres":[]}]}

`file` is the file's name without its directories. Each result gives a driver's number of laps,
its best lap time, its mean lap time and its median lap time, the mean and median rounded down
to a whole millisecond. The median of an odd number of laps is the middle time once the times
are sorted; for an even number it is the mean of the two middle times. `tyres` lists the tyres
the driver used, as JSON strings in the order S, M, H; it is `[]` for a file without tyres.
Results are ordered by best lap time, then by driver name.

`laps table [--min-laps N] FILE` prints the same results as a table:

    POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP
      1 Vega            3 1:11.425 1:12.248 1:12.120        -
      2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765

Times are `m:ss.mmm`. GAP is the difference between the driver's best lap and the leader's best
lap, as `+s.mmm`; the leader shows `-`. POS is 3 characters wide, DRIVER 12 (a longer name
widens its row), LAPS 4 and each time column 8. All columns are right-aligned except DRIVER, with
one space between columns.

`--min-laps N`, written after the command and before the file, leaves out the drivers with fewer
than N laps. The leader and the GAP column use the drivers that remain. N is written with 1 to 9
digits and must be at least 1 (leading zeros are allowed); anything else is a usage error.
Without the option every driver is included, as with N = 1. For example, `laps table --min-laps 3
fixtures/uneven.csv` leaves out Bolt, which has two laps, so Ace leads:

    POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP
      1 Ace             3 1:28.500 1:30.333 1:29.500        -
      2 Rex             4 1:29.000 1:31.000 1:30.000   +0.500

`laps driver FILE DRIVER` lists one driver's laps with each lap's difference from that driver's
best lap. The first of its best laps is marked `best`. In a file with tyres, each line ends with
the lap's tyre:

    Vega: 3 laps, best 1:11.425 on lap 2
      1 1:13.200 +1.775
      2 1:11.425 best
      3 1:12.120 +0.695

`car` is accepted as an alias of `driver`: `laps car FILE CAR` is the same command.

`laps tyres FILE` prints one line for each driver and each tyre it used: the driver, the tyre, the
number of laps on that tyre, and the best and mean (rounded down) lap times on it. Drivers are in
the order of `summary`, and each driver's tyres in the order S, M, H. `--min-laps` does not apply.
A file without tyres prints nothing:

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
  PROBLEM is `expected driver,lap,ms` (or `expected driver,lap,ms,tyre` in a file with tyres),
  `bad driver`, `bad lap`, `bad time`, `lap or time out of range`, `bad tyre` or
  `lap out of order`;
- `no such driver: NAME` when `laps driver` names a driver with no laps in the file.

## Code

- `src/main.th`: the entry point; prints the output (nothing when it is empty), or stops with the
  error (status 1).
- `src/cli.th`: command-line arguments and the commands.
- `src/parse.th`: reading and validating lap files.
- `src/stats.th`: each driver's results, including the median, the tyres and the `--min-laps`
  filter, and each driver's results per tyre.
- `src/report.th`: the output of each command.
- `src/timefmt.th`: time formatting.
- `src/model.th`: data types.
- `fixtures/`: sample lap files. `laps.csv` is the example above; `uneven.csv` has drivers with
  2, 3 and 4 laps; `gaps.csv` has three drivers whose times have seconds below ten (with the old
  `car` header); `tyres.csv` is the tyre example with the old `car` header; `drivers.csv` is the
  same laps with the `driver,lap,ms,tyre` header.
- `tests/*.th`: the tests. Each test is a program that panics when a check fails.

## Build, run and test

A Thorn v1 project (`thorn.toml`); `THORN.md` is the reference for the language and the
`thorn` tool. From the project directory:

    thorn run -- table fixtures/laps.csv
    thorn test
    thorn build                # writes target/laps (target\laps.exe on Windows)
