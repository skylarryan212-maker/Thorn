# laps

`laps` summarizes lap times recorded in a CSV file.

## Input

The first line of the file must be exactly `driver,lap,ms` or `driver,lap,ms,tyre`. The older
headers `car,lap,ms` and `car,lap,ms,tyre` are accepted too, and mean the same. Every other line
is one lap, `driver,lap,ms` or, in a file with a `tyre` header, `driver,lap,ms,tyre`:

- `driver`: 1 to 20 characters, each a letter, digit, `-` or `_`.
- `lap`: the lap number, a whole number from 1. A driver's laps must strictly increase down the
  file; other drivers' laps may come in between.
- `ms`: the lap time in milliseconds, a whole number from 1 to 86,400,000.

- `tyre` (only in a file with the `tyre` header): the tyre used, `S`, `M` or `H` (soft, medium,
  hard). A file with the plain header has no tyre information.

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
millisecond. `tyres` lists the tyres the
driver used, as JSON strings in the order S, M, H; it is `[]` for a file without tyres. Results are
ordered by best lap time, then by driver name.

`laps table [--min-laps N] FILE` prints the same results as a table:

    POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP
      1 Vega            3 1:11.425 1:12.248 1:12.120        -
      2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765

Times are `m:ss.mmm`. GAP is the difference between the driver's best lap and the leader's best
lap, as `+s.mmm`; the leader, the first row, shows `-`. POS is 3 characters wide, DRIVER 12 (a longer name
widens its row), LAPS 4 and each time column (BEST, MEAN, MEDIAN, GAP) 8. All columns are right-aligned except DRIVER, with
one space between columns.

Both commands accept `--min-laps N`, written before the file, as in
`laps table --min-laps 3 FILE`. Drivers with fewer than N laps are left out of the results, and the
leader is the quickest driver that remains. N is a whole number from 1, written with 1 to 9 digits
and no sign; anything else is a usage error. Without the option every driver is included. If no driver
remains, `summary` prints an empty `results` list and `table` prints only its header line.

`laps driver FILE DRIVER` (`laps car FILE DRIVER` works too) lists one driver's laps with each lap's difference from that driver's best lap.
The first of its best laps is marked `best`. In a file with tyres, each lap line ends with a
space and the lap's tyre:

    Vega: 3 laps, best 1:11.425 on lap 2
      1 1:13.200 +1.775
      2 1:11.425 best
      3 1:12.120 +0.695

`laps tyres FILE` prints one line for each driver and each tyre it used: the driver, the tyre, the
number of laps on it, and the best and mean (rounded down) lap times on it. Drivers come in the
order of `summary`, and each driver's tyres in the order S, M, H. `--min-laps` does not apply. A
file without tyres, or with only the header, gives no output at all (not even an empty line):

    Vega S 2 1:11.425 1:11.662
    Vega M 1 1:13.200 1:13.200
    Vega H 1 1:12.120 1:12.120
    Comet S 2 1:12.460 1:12.735
    Comet M 1 1:12.190 1:12.190

(for `fixtures/tyres.csv`). For the same file, `laps driver fixtures/tyres.csv Vega` prints:

    Vega: 4 laps, best 1:11.425 on lap 2
      1 1:13.200 +1.775 M
      2 1:11.425 best S
      3 1:12.120 +0.695 H
      4 1:11.900 +0.475 S

## Errors

On an error the program prints a message to standard error and exits with status 1, printing
nothing to standard output. The messages are:

- `usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE | laps driver FILE DRIVER | laps tyres FILE`
  for wrong arguments, including a bad `--min-laps` value;
- `cannot read FILE` when the file cannot be read;
- `line N: PROBLEM` for invalid input, where N counts the file's lines from 1 (the header) and
  PROBLEM is `expected driver,lap,ms`, `bad driver`, `bad lap`, `bad time`,
  `lap or time out of range`, `lap out of order` or `bad tyre`. A header that is neither form
  is `line 1: expected driver,lap,ms`. In a file with the `tyre` header a record without exactly
  four fields is `expected driver,lap,ms,tyre`; a fourth field other than `S`, `M` or `H` is
  `bad tyre`. A record's problems are reported in the order of its fields, so `bad tyre` comes
  after the other problems of the same line;
- `no such driver: DRIVER` when `laps driver` names a driver with no laps in the file.

## Code

- `src/main.rs`: the entry point; prints the output, or the error and exits with status 1.
- `src/cli.rs`: command-line arguments and the commands.
- `src/parse.rs`: reading and validating lap files (both headers).
- `src/stats.rs`: each driver's results (best, mean, median, tyres), each driver's results per tyre, and the minimum-laps filter.
- `src/report.rs`: the output of each command.
- `src/timefmt.rs`: time formatting.
- `src/model.rs`: data types and the error type.
- `src/lib.rs`: declares the modules.
- `tests/laps.rs`: the tests.
- `fixtures/`: sample files used by the tests: `laps.csv` (two drivers), `field.csv` (four drivers with
  1 to 4 laps, in no particular order), `gaps.csv` (three drivers, to check the gap to the leader)
  and `slow.csv` (one driver, to check times with seconds below ten), and files with tyres:
  `tyres.csv`, `tyres_header_only.csv` and `bad_tyre.csv`.
  `laps.csv` keeps the old `car,lap,ms` header; `laps_driver.csv` is the same file with the new
  header, and `long_name.csv` has a 20-character driver name. The other fixtures use the new
  headers.

## Build, run and test

Rust (2021 edition), standard library only. From the project directory:

    cargo run -- table fixtures/laps.csv
    cargo test
    cargo build --release      # writes target/release/laps
