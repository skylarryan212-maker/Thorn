import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from laps.cli import USAGE, run
from laps.model import DriverStats, Lap, LapsError
from laps.parse import parse_laps
from laps.report import table
from laps.stats import standings, tyre_standings
from laps.timefmt import clock, gap

PROJECT = Path(__file__).resolve().parent.parent
# fixtures/laps.csv and fixtures/tyres.csv use the older "car" headers, which are still accepted.
FIXTURE = str(PROJECT / "fixtures" / "laps.csv")
TYRES = str(PROJECT / "fixtures" / "tyres.csv")
HEADER = "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP"

# Ace has one lap; Bee and Cee have more. Bee's best is the quickest of the
# drivers with at least two laps, so it leads once Ace is filtered out.
MIXED = (
    "driver,lap,ms\n"
    "Ace,1,60000\n"
    "Bee,1,70000\n"
    "Cee,1,72000\n"
    "Bee,2,71001\n"
    "Cee,2,73000\n"
    "Cee,3,74002\n"
)


class TimeFormatTest(unittest.TestCase):
    def test_clock_pads_seconds_to_two_digits(self):
        self.assertEqual(clock(65123), "1:05.123")
        self.assertEqual(clock(5000), "0:05.000")
        self.assertEqual(clock(9999), "0:09.999")
        self.assertEqual(clock(600000), "10:00.000")

    def test_clock_keeps_two_digit_and_longer_seconds(self):
        self.assertEqual(clock(59999), "0:59.999")
        self.assertEqual(clock(71425), "1:11.425")
        self.assertEqual(clock(0), "0:00.000")

    def test_gap_format(self):
        self.assertEqual(gap(0), "+0.000")
        self.assertEqual(gap(765), "+0.765")
        self.assertEqual(gap(5123), "+5.123")


class TableGapTest(unittest.TestCase):
    def driver(self, name, best_ms):
        return DriverStats(name, 1, best_ms, best_ms, best_ms)

    def test_gap_is_measured_from_leader_not_previous_row(self):
        # The reported case: the third row's gap must be from the leader.
        results = [
            self.driver("Ann", 71425),
            self.driver("Ben", 71900),
            self.driver("Cal", 72100),
        ]
        lines = table(results).splitlines()
        self.assertTrue(lines[1].endswith("        -"))
        self.assertTrue(lines[2].endswith("   +0.475"))
        self.assertTrue(lines[3].endswith("   +0.675"))

    def test_gap_from_leader_with_later_rows_tied(self):
        results = [
            self.driver("Ann", 70000),
            self.driver("Ben", 71000),
            self.driver("Cal", 71000),
        ]
        lines = table(results).splitlines()
        self.assertTrue(lines[2].endswith("   +1.000"))
        self.assertTrue(lines[3].endswith("   +1.000"))

    def test_table_with_short_seconds(self):
        results = [self.driver("Ann", 65123), self.driver("Ben", 66000)]
        self.assertEqual(
            table(results).splitlines()[1:],
            [
                "  1 Ann             1 1:05.123 1:05.123 1:05.123        -",
                "  2 Ben             1 1:06.000 1:06.000 1:06.000   +0.877",
            ],
        )

    def test_table_header_has_driver_column(self):
        self.assertEqual(table([self.driver("Ann", 65123)]).splitlines()[0], HEADER)


class ShortSecondsCommandTest(unittest.TestCase):
    def test_driver_report_pads_seconds(self):
        with tempfile.TemporaryDirectory() as directory:
            path = str(Path(directory) / "short.csv")
            Path(path).write_text("driver,lap,ms\nAnn,1,65123\nAnn,2,66000\n", encoding="utf-8")
            self.assertEqual(
                run(["driver", path, "Ann"]),
                "Ann: 2 laps, best 1:05.123 on lap 1\n"
                "  1 1:05.123 best\n"
                "  2 1:06.000 +0.877",
            )


class CommandTest(unittest.TestCase):
    def test_summary(self):
        self.assertEqual(
            run(["summary", FIXTURE]),
            '{"file":"laps.csv","results":['
            '{"driver":"Vega","laps":3,"best_ms":71425,"mean_ms":72248,"median_ms":72120,"tyres":[]},'
            '{"driver":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,"median_ms":72460,"tyres":[]}]}',
        )

    def test_table(self):
        self.assertEqual(
            run(["table", FIXTURE]),
            f"{HEADER}\n"
            "  1 Vega            3 1:11.425 1:12.248 1:12.120        -\n"
            "  2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765",
        )

    def test_driver(self):
        self.assertEqual(
            run(["driver", FIXTURE, "Vega"]),
            "Vega: 3 laps, best 1:11.425 on lap 2\n"
            "  1 1:13.200 +1.775\n"
            "  2 1:11.425 best\n"
            "  3 1:12.120 +0.695",
        )

    def test_car_is_an_alias_of_driver(self):
        self.assertEqual(run(["car", FIXTURE, "Vega"]), run(["driver", FIXTURE, "Vega"]))
        self.assertEqual(run(["car", TYRES, "Vega"]), run(["driver", TYRES, "Vega"]))

    def test_unknown_driver(self):
        with self.assertRaisesRegex(LapsError, "^no such driver: Zed$"):
            run(["driver", FIXTURE, "Zed"])
        with self.assertRaisesRegex(LapsError, "^no such driver: Zed$"):
            run(["car", FIXTURE, "Zed"])

    def test_usage(self):
        for argv in (
            [],
            ["summary"],
            ["table", "a", "b"],
            ["lap", FIXTURE],
            ["driver", FIXTURE],
            ["tyres"],
            ["tyres", FIXTURE, FIXTURE],
            ["tyres", "--min-laps", "1", TYRES],
        ):
            with self.subTest(argv=argv), self.assertRaises(LapsError) as caught:
                run(argv)
            self.assertEqual(str(caught.exception), USAGE)

    def test_usage_message(self):
        self.assertEqual(
            USAGE,
            "usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE "
            "| laps driver FILE DRIVER | laps tyres FILE",
        )

    def test_unreadable_file(self):
        with self.assertRaisesRegex(LapsError, "^cannot read missing.csv$"):
            run(["summary", "missing.csv"])


class MinLapsTest(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.mixed = str(Path(directory.name) / "mixed.csv")
        Path(self.mixed).write_text(MIXED, encoding="utf-8")

    def test_one_lap_keeps_every_driver(self):
        self.assertEqual(run(["table", "--min-laps", "1", self.mixed]), run(["table", self.mixed]))
        self.assertEqual(run(["summary", "--min-laps", "1", self.mixed]), run(["summary", self.mixed]))

    def test_filter_summary(self):
        self.assertEqual(
            run(["summary", "--min-laps", "2", self.mixed]),
            '{"file":"mixed.csv","results":['
            '{"driver":"Bee","laps":2,"best_ms":70000,"mean_ms":70500,"median_ms":70500,"tyres":[]},'
            '{"driver":"Cee","laps":3,"best_ms":72000,"mean_ms":73000,"median_ms":73000,"tyres":[]}]}',
        )

    def test_filter_table_recomputes_leader(self):
        self.assertEqual(
            run(["table", "--min-laps", "2", self.mixed]),
            f"{HEADER}\n"
            "  1 Bee             2 1:10.000 1:10.500 1:10.500        -\n"
            "  2 Cee             3 1:12.000 1:13.000 1:13.000   +2.000",
        )

    def test_filter_table_with_one_driver_left(self):
        self.assertEqual(
            run(["table", "--min-laps", "3", self.mixed]),
            f"{HEADER}\n"
            "  1 Cee             3 1:12.000 1:13.000 1:13.000        -",
        )

    def test_no_driver_has_enough_laps(self):
        self.assertEqual(
            run(["summary", "--min-laps", "4", self.mixed]),
            '{"file":"mixed.csv","results":[]}',
        )
        self.assertEqual(run(["table", "--min-laps", "4", self.mixed]), HEADER)

    def test_fixture_is_unchanged_when_all_drivers_qualify(self):
        self.assertEqual(run(["table", "--min-laps", "3", FIXTURE]), run(["table", FIXTURE]))
        self.assertEqual(run(["summary", "--min-laps", "3", FIXTURE]), run(["summary", FIXTURE]))

    def test_valid_counts_are_accepted(self):
        for count in ("1", "01", "3", "999999999"):
            with self.subTest(count=count):
                run(["summary", "--min-laps", count, FIXTURE])
                run(["table", "--min-laps", count, FIXTURE])
        self.assertEqual(run(["table", "--min-laps", "999999999", FIXTURE]), HEADER)

    def test_invalid_counts_are_usage_errors(self):
        for count in ("0", "00", "000000000", "-1", "+1", "1.5", "1e2", "abc", "", " 1", "1 ",
                      "1000000000", "9999999999"):
            for command in ("summary", "table"):
                argv = [command, "--min-laps", count, FIXTURE]
                with self.subTest(argv=argv), self.assertRaises(LapsError) as caught:
                    run(argv)
                self.assertEqual(str(caught.exception), USAGE)

    def test_option_must_come_before_file_and_be_used_once(self):
        argv_list = [
            ["summary", FIXTURE, "--min-laps", "3"],
            ["table", FIXTURE, "--min-laps", "3"],
            ["summary", "--min-laps", "3", "--min-laps", "3", FIXTURE],
            ["summary", "--min-laps", FIXTURE],
            ["table", "--min-laps", "3"],
            ["summary", "--min-laps"],
            ["summary", "--min-laps", "3", "--min-laps"],
            ["summary", "--min-laps", "3", "--min-laps", "3", "--min-laps", "3", FIXTURE],
        ]
        for argv in argv_list:
            with self.subTest(argv=argv), self.assertRaises(LapsError) as caught:
                run(argv)
            self.assertEqual(str(caught.exception), USAGE)

    def test_driver_takes_no_option(self):
        for command in ("driver", "car"):
            with self.subTest(command=command), self.assertRaises(LapsError) as caught:
                run([command, "--min-laps", "1", FIXTURE, "Vega"])
            self.assertEqual(str(caught.exception), USAGE)

    def test_usage_error_comes_before_file_is_read(self):
        with self.assertRaises(LapsError) as caught:
            run(["summary", "--min-laps", "0", "missing.csv"])
        self.assertEqual(str(caught.exception), USAGE)


class StatsTest(unittest.TestCase):
    def laps_of(self, driver, times):
        return [Lap(driver, number, ms) for number, ms in enumerate(times, start=1)]

    def test_median_of_odd_count_is_middle_time(self):
        (result,) = standings(self.laps_of("A", [73000, 71000, 72000]))
        self.assertEqual(result.median_ms, 72000)

    def test_median_of_even_count_rounds_down(self):
        (result,) = standings(self.laps_of("A", [70002, 70001]))
        self.assertEqual(result.median_ms, 70001)
        (result,) = standings(self.laps_of("A", [1, 2, 3, 4]))
        self.assertEqual(result.median_ms, 2)

    def test_median_of_single_lap(self):
        (result,) = standings(self.laps_of("A", [70123]))
        self.assertEqual(result.median_ms, 70123)

    def test_median_ignores_lap_order(self):
        (result,) = standings(self.laps_of("A", [90000, 60000, 80000, 70000]))
        self.assertEqual(result.median_ms, 75000)

    def test_min_laps_leaves_out_short_drivers(self):
        laps = self.laps_of("A", [60000]) + self.laps_of("B", [70000, 71000])
        self.assertEqual([r.driver for r in standings(laps)], ["A", "B"])
        self.assertEqual([r.driver for r in standings(laps, 2)], ["B"])


class ParseTest(unittest.TestCase):
    def test_header_only(self):
        self.assertEqual(parse_laps("driver,lap,ms\n"), [])
        self.assertEqual(parse_laps("car,lap,ms\n"), [])

    def test_both_headers_parse_the_same(self):
        self.assertEqual(
            parse_laps("driver,lap,ms\nVega,1,70000\n"),
            parse_laps("car,lap,ms\nVega,1,70000\n"),
        )

    def test_invalid_input(self):
        cases = {
            "": "line 1: expected driver,lap,ms",
            "car,lap\nVega,1,2\n": "line 1: expected driver,lap,ms",
            "driver,lap,ms,tyres\nVega,1,70000\n": "line 1: expected driver,lap,ms",
            "driver,lap,ms\nVega,1\n": "line 2: expected driver,lap,ms",
            "driver,lap,ms\nVega,1,70000\n\n": "line 3: expected driver,lap,ms",
            "driver,lap,ms\nVe ga,1,70000\n": "line 2: bad driver",
            "driver,lap,ms\nVega,one,70000\n": "line 2: bad lap",
            "driver,lap,ms\nVega,1,-5\n": "line 2: bad time",
            "driver,lap,ms\nVega,0,70000\n": "line 2: lap or time out of range",
            "driver,lap,ms\nVega,1,86400001\n": "line 2: lap or time out of range",
            "driver,lap,ms\nVega,2,70000\nVega,2,71000\n": "line 3: lap out of order",
        }
        for text, message in cases.items():
            with self.subTest(text=text), self.assertRaises(LapsError) as caught:
                parse_laps(text)
            self.assertEqual(str(caught.exception), message)

    def test_older_header_gives_the_same_messages(self):
        cases = {
            "car,lap\nVega,1,2\n": "line 1: expected driver,lap,ms",
            "car,lap,ms\nVega,1\n": "line 2: expected driver,lap,ms",
            "car,lap,ms\nVe ga,1,70000\n": "line 2: bad driver",
            "car,lap,ms\nVega,1,70000,S\n": "line 2: expected driver,lap,ms",
        }
        for text, message in cases.items():
            with self.subTest(text=text), self.assertRaises(LapsError) as caught:
                parse_laps(text)
            self.assertEqual(str(caught.exception), message)


class TyreParseTest(unittest.TestCase):
    def test_tyres_are_parsed(self):
        self.assertEqual(
            parse_laps("driver,lap,ms,tyre\nVega,1,70000,S\nVega,2,71000,H\n"),
            [Lap("Vega", 1, 70000, "S"), Lap("Vega", 2, 71000, "H")],
        )

    def test_older_tyre_header_is_parsed_the_same(self):
        self.assertEqual(
            parse_laps("car,lap,ms,tyre\nVega,1,70000,S\nVega,2,71000,H\n"),
            parse_laps("driver,lap,ms,tyre\nVega,1,70000,S\nVega,2,71000,H\n"),
        )

    def test_plain_file_has_no_tyre(self):
        self.assertEqual(parse_laps("driver,lap,ms\nVega,1,70000\n"), [Lap("Vega", 1, 70000)])
        self.assertIsNone(parse_laps("driver,lap,ms\nVega,1,70000\n")[0].tyre)

    def test_header_only_with_tyres(self):
        self.assertEqual(parse_laps("driver,lap,ms,tyre\n"), [])
        self.assertEqual(parse_laps("car,lap,ms,tyre\n"), [])

    def test_invalid_tyre_input(self):
        cases = {
            "driver,lap,ms,tyre\nVega,1,70000\n": "line 2: expected driver,lap,ms,tyre",
            "driver,lap,ms,tyre\nVega,1,70000,S,M\n": "line 2: expected driver,lap,ms,tyre",
            "driver,lap,ms,tyre\nVega,1,70000,S\n\n": "line 3: expected driver,lap,ms,tyre",
            "driver,lap,ms,tyre\nVega,1,70000,s\n": "line 2: bad tyre",
            "driver,lap,ms,tyre\nVega,1,70000,\n": "line 2: bad tyre",
            "driver,lap,ms,tyre\nVega,1,70000,SM\n": "line 2: bad tyre",
            "driver,lap,ms,tyre\nVega,1,70000,X\n": "line 2: bad tyre",
            "driver,lap,ms,tyre\nVe ga,1,70000,S\n": "line 2: bad driver",
            "driver,lap,ms,tyre\nVega,0,70000,S\n": "line 2: lap or time out of range",
            "driver,lap,ms,tyre\nVega,1,70000,S\nVega,1,71000,M\n": "line 3: lap out of order",
            "driver,lap,ms\nVega,1,70000,S\n": "line 2: expected driver,lap,ms",
            "driver,lap,ms\nVega,1,70000,S,M\n": "line 2: expected driver,lap,ms",
            "driver,lap,ms,tyres\nVega,1,70000,S\n": "line 1: expected driver,lap,ms",
            "driver,lap,ms,tyre,extra\nVega,1,70000,S\n": "line 1: expected driver,lap,ms",
        }
        for text, message in cases.items():
            with self.subTest(text=text), self.assertRaises(LapsError) as caught:
                parse_laps(text)
            self.assertEqual(str(caught.exception), message)

    def test_older_tyre_header_gives_the_same_messages(self):
        cases = {
            "car,lap,ms,tyre\nVega,1,70000\n": "line 2: expected driver,lap,ms,tyre",
            "car,lap,ms,tyre\nVega,1,70000,s\n": "line 2: bad tyre",
            "car,lap,ms,tyre\nVe ga,1,70000,S\n": "line 2: bad driver",
            "car,lap,ms\nVega,1,70000,S,M\n": "line 2: expected driver,lap,ms",
        }
        for text, message in cases.items():
            with self.subTest(text=text), self.assertRaises(LapsError) as caught:
                parse_laps(text)
            self.assertEqual(str(caught.exception), message)


class TyreCommandTest(unittest.TestCase):
    TYRE_TABLE = [
        HEADER,
        "  1 Vega            4 1:11.425 1:12.161 1:12.010        -",
        "  2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765",
    ]

    def test_tyres(self):
        self.assertEqual(
            run(["tyres", TYRES]),
            "Vega S 2 1:11.425 1:11.662\n"
            "Vega M 1 1:13.200 1:13.200\n"
            "Vega H 1 1:12.120 1:12.120\n"
            "Comet S 2 1:12.460 1:12.735\n"
            "Comet M 1 1:12.190 1:12.190",
        )

    def test_tyres_on_file_without_tyres_is_empty(self):
        self.assertEqual(run(["tyres", FIXTURE]), "")

    def test_driver_with_tyres(self):
        self.assertEqual(
            run(["driver", TYRES, "Vega"]),
            "Vega: 4 laps, best 1:11.425 on lap 2\n"
            "  1 1:13.200 +1.775 M\n"
            "  2 1:11.425 best S\n"
            "  3 1:12.120 +0.695 H\n"
            "  4 1:11.900 +0.475 S",
        )

    def test_summary_with_tyres(self):
        self.assertEqual(
            run(["summary", TYRES]),
            '{"file":"tyres.csv","results":['
            '{"driver":"Vega","laps":4,"best_ms":71425,"mean_ms":72161,"median_ms":72010,'
            '"tyres":["S","M","H"]},'
            '{"driver":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,"median_ms":72460,'
            '"tyres":["S","M"]}]}',
        )

    def test_table_with_tyres(self):
        self.assertEqual(run(["table", TYRES]), "\n".join(self.TYRE_TABLE))

    def test_tyres_grouped_by_driver_in_standings_order(self):
        text = (
            "driver,lap,ms,tyre\n"
            "Ann,1,71000,H\n"
            "Ben,1,69000,M\n"
            "Ann,2,70000,S\n"
            "Ann,3,72000,M\n"
            "Ben,2,70800,M\n"
            "Ben,3,70900,H\n"
        )
        with tempfile.TemporaryDirectory() as directory:
            path = str(Path(directory) / "order.csv")
            Path(path).write_text(text, encoding="utf-8")
            self.assertEqual(
                run(["tyres", path]),
                "Ben M 2 1:09.000 1:09.900\n"
                "Ben H 1 1:10.900 1:10.900\n"
                "Ann S 1 1:10.000 1:10.000\n"
                "Ann M 1 1:12.000 1:12.000\n"
                "Ann H 1 1:11.000 1:11.000",
            )
            self.assertEqual(
                run(["summary", path]),
                '{"file":"order.csv","results":['
                '{"driver":"Ben","laps":3,"best_ms":69000,"mean_ms":70233,"median_ms":70800,'
                '"tyres":["M","H"]},'
                '{"driver":"Ann","laps":3,"best_ms":70000,"mean_ms":71000,"median_ms":71000,'
                '"tyres":["S","M","H"]}]}',
            )

    def test_tyre_standings_stats(self):
        laps = parse_laps("driver,lap,ms,tyre\nAnn,1,70000,S\nAnn,2,71001,S\nAnn,3,72000,M\n")
        self.assertEqual(
            [(r.driver, r.tyre, r.laps, r.best_ms, r.mean_ms) for r in tyre_standings(laps)],
            [("Ann", "S", 2, 70000, 70500), ("Ann", "M", 1, 72000, 72000)],
        )


class EntryPointTest(unittest.TestCase):
    def run_module(self, *args):
        return subprocess.run(
            [sys.executable, "-m", "laps", *args],
            cwd=PROJECT,
            capture_output=True,
            text=True,
        )

    def test_tyres_prints_nothing_without_tyres(self):
        result = self.run_module("tyres", "fixtures/laps.csv")
        self.assertEqual((result.returncode, result.stdout, result.stderr), (0, "", ""))

    def test_tyres_prints_lines(self):
        result = self.run_module("tyres", "fixtures/tyres.csv")
        self.assertEqual(result.returncode, 0)
        self.assertEqual(
            result.stdout,
            "Vega S 2 1:11.425 1:11.662\n"
            "Vega M 1 1:13.200 1:13.200\n"
            "Vega H 1 1:12.120 1:12.120\n"
            "Comet S 2 1:12.460 1:12.735\n"
            "Comet M 1 1:12.190 1:12.190\n",
        )

    def test_driver_command_and_alias(self):
        for command in ("driver", "car"):
            with self.subTest(command=command):
                result = self.run_module(command, "fixtures/tyres.csv", "Vega")
                self.assertEqual((result.returncode, result.stderr), (0, ""))
                self.assertTrue(result.stdout.startswith("Vega: 4 laps, best 1:11.425 on lap 2\n"))

    def test_usage_error_goes_to_stderr(self):
        result = self.run_module("tyres", "--min-laps", "1", "fixtures/tyres.csv")
        self.assertEqual(result.returncode, 1)
        self.assertEqual(result.stdout, "")
        self.assertEqual(result.stderr, f"error: {USAGE}\n")


if __name__ == "__main__":
    unittest.main()
