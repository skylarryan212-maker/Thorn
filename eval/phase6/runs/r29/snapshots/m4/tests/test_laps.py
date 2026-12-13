import tempfile
import unittest
from pathlib import Path

from laps.cli import USAGE, run
from laps.model import DriverStats, Lap, LapsError, TyreStats
from laps.parse import parse_laps
from laps.stats import median, standings, tyre_stats
from laps.timefmt import clock

FIXTURES = Path(__file__).resolve().parent.parent / "fixtures"
FIXTURE = str(FIXTURES / "laps.csv")
TYRES_FIXTURE = str(FIXTURES / "tyres.csv")

# Fast has 1 lap, Mid has 2 and Slow has 3. Unfiltered, Fast leads.
MIXED = (
    "driver,lap,ms\n"
    "Slow,1,70000\n"
    "Mid,1,61000\n"
    "Fast,1,60000\n"
    "Slow,2,70000\n"
    "Mid,2,65000\n"
    "Slow,3,70000\n"
)

TYRES_TEXT = Path(TYRES_FIXTURE).read_text(encoding="utf-8")
TABLE_HEADER = "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP\n"


class CommandTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.mixed = self.write("mixed.csv", MIXED)

    def write(self, name, text):
        path = Path(self.tmp.name) / name
        path.write_text(text, encoding="utf-8")
        return str(path)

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
            TABLE_HEADER
            + "  1 Vega            3 1:11.425 1:12.248 1:12.120        -\n"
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
        self.assertEqual(
            run(["car", TYRES_FIXTURE, "Vega"]), run(["driver", TYRES_FIXTURE, "Vega"])
        )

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
            ["driver", "--min-laps", "3", FIXTURE, "Vega"],
            ["summary", "--min-laps", FIXTURE],
            ["table", "--min-laps", "3"],
            ["--min-laps", "3", "table", FIXTURE],
            ["table", FIXTURE, "--min-laps", "3"],
            ["car", "--min-laps", "3", FIXTURE, "Vega"],
            ["car", FIXTURE, "Vega", "--min-laps", "3"],
        ):
            with self.subTest(argv=argv), self.assertRaises(LapsError) as caught:
                run(argv)
            self.assertEqual(str(caught.exception), USAGE)

    def test_invalid_min_laps_is_usage_error(self):
        for count in ("0", "00", "-1", "+3", "", " 3", "3.0", "x", "1234567890", "٣"):
            with self.subTest(count=count), self.assertRaises(LapsError) as caught:
                run(["table", "--min-laps", count, FIXTURE])
            self.assertEqual(str(caught.exception), USAGE)

    def test_min_laps_limits_of_count(self):
        self.assertEqual(run(["table", "--min-laps", "1", FIXTURE]), run(["table", FIXTURE]))
        self.assertEqual(
            run(["summary", "--min-laps", "999999999", FIXTURE]),
            '{"file":"laps.csv","results":[]}',
        )

    def test_min_laps_keeps_drivers_with_enough_laps(self):
        self.assertEqual(
            run(["summary", "--min-laps", "3", FIXTURE]),
            run(["summary", FIXTURE]),
        )
        self.assertEqual(
            run(["table", "--min-laps", "3", FIXTURE]),
            TABLE_HEADER
            + "  1 Vega            3 1:11.425 1:12.248 1:12.120        -\n"
            "  2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765",
        )

    def test_min_laps_can_leave_no_results(self):
        self.assertEqual(
            run(["summary", "--min-laps", "4", FIXTURE]),
            '{"file":"laps.csv","results":[]}',
        )
        self.assertEqual(
            run(["table", "--min-laps", "4", FIXTURE]),
            TABLE_HEADER.rstrip("\n"),
        )

    def test_unfiltered_table_with_median(self):
        self.assertEqual(
            run(["table", self.mixed]),
            TABLE_HEADER
            + "  1 Fast            1 1:00.000 1:00.000 1:00.000        -\n"
            "  2 Mid             2 1:01.000 1:03.000 1:03.000   +1.000\n"
            "  3 Slow            3 1:10.000 1:10.000 1:10.000  +10.000",
        )

    def test_gap_is_measured_from_the_leader(self):
        path = self.write(
            "gaps.csv",
            "driver,lap,ms\nA,1,71425\nB,1,71900\nC,1,72100\n",
        )
        self.assertEqual(
            run(["table", path]),
            TABLE_HEADER
            + "  1 A               1 1:11.425 1:11.425 1:11.425        -\n"
            "  2 B               1 1:11.900 1:11.900 1:11.900   +0.475\n"
            "  3 C               1 1:12.100 1:12.100 1:12.100   +0.675",
        )

    def test_times_under_ten_seconds_keep_two_digits(self):
        path = self.write("short.csv", "driver,lap,ms\nA,1,65123\nA,2,9007\n")
        self.assertEqual(
            run(["table", path]),
            TABLE_HEADER + "  1 A               2 0:09.007 0:37.065 0:37.065        -",
        )
        self.assertEqual(
            run(["driver", path, "A"]),
            "A: 2 laps, best 0:09.007 on lap 2\n"
            "  1 1:05.123 +56.116\n"
            "  2 0:09.007 best",
        )
        self.assertEqual(
            run(["summary", path]),
            '{"file":"short.csv","results":['
            '{"driver":"A","laps":2,"best_ms":9007,"mean_ms":37065,"median_ms":37065,"tyres":[]}]}',
        )

    def test_min_laps_removes_leader_and_recomputes_gap(self):
        self.assertEqual(
            run(["table", "--min-laps", "2", self.mixed]),
            TABLE_HEADER
            + "  1 Mid             2 1:01.000 1:03.000 1:03.000        -\n"
            "  2 Slow            3 1:10.000 1:10.000 1:10.000   +9.000",
        )

    def test_min_laps_summary_file(self):
        self.assertEqual(
            run(["summary", "--min-laps", "2", self.mixed]),
            '{"file":"mixed.csv","results":['
            '{"driver":"Mid","laps":2,"best_ms":61000,"mean_ms":63000,"median_ms":63000,"tyres":[]},'
            '{"driver":"Slow","laps":3,"best_ms":70000,"mean_ms":70000,"median_ms":70000,"tyres":[]}]}',
        )

    def test_summary_with_tyres(self):
        self.assertEqual(
            run(["summary", TYRES_FIXTURE]),
            '{"file":"tyres.csv","results":['
            '{"driver":"Vega","laps":4,"best_ms":71425,"mean_ms":72161,"median_ms":72010,'
            '"tyres":["S","M","H"]},'
            '{"driver":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,"median_ms":72460,'
            '"tyres":["S","M"]}]}',
        )

    def test_table_with_tyres(self):
        self.assertEqual(
            run(["table", TYRES_FIXTURE]),
            TABLE_HEADER
            + "  1 Vega            4 1:11.425 1:12.161 1:12.010        -\n"
            "  2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765",
        )

    def test_driver_with_tyres(self):
        self.assertEqual(
            run(["driver", TYRES_FIXTURE, "Vega"]),
            "Vega: 4 laps, best 1:11.425 on lap 2\n"
            "  1 1:13.200 +1.775 M\n"
            "  2 1:11.425 best S\n"
            "  3 1:12.120 +0.695 H\n"
            "  4 1:11.900 +0.475 S",
        )

    def test_tyres_command(self):
        self.assertEqual(
            run(["tyres", TYRES_FIXTURE]),
            "Vega S 2 1:11.425 1:11.662\n"
            "Vega M 1 1:13.200 1:13.200\n"
            "Vega H 1 1:12.120 1:12.120\n"
            "Comet S 2 1:12.460 1:12.735\n"
            "Comet M 1 1:12.190 1:12.190",
        )

    def test_tyres_command_without_tyres_has_no_output(self):
        self.assertEqual(run(["tyres", FIXTURE]), "")

    def test_tyres_usage(self):
        for argv in (
            ["tyres"],
            ["tyres", TYRES_FIXTURE, "Vega"],
            ["tyres", "--min-laps", "2", TYRES_FIXTURE],
            ["summary", "--min-laps", "5", "--min-laps", "2", TYRES_FIXTURE],
        ):
            with self.subTest(argv=argv), self.assertRaises(LapsError) as caught:
                run(argv)
            self.assertEqual(str(caught.exception), USAGE)

    def test_min_laps_with_tyres(self):
        self.assertEqual(
            run(["summary", "--min-laps", "4", TYRES_FIXTURE]),
            '{"file":"tyres.csv","results":['
            '{"driver":"Vega","laps":4,"best_ms":71425,"mean_ms":72161,"median_ms":72010,'
            '"tyres":["S","M","H"]}]}',
        )

    def test_driver_header_gives_same_output_as_car_header(self):
        for path, old_header, new_header in (
            (FIXTURE, "car,lap,ms\n", "driver,lap,ms\n"),
            (TYRES_FIXTURE, "car,lap,ms,tyre\n", "driver,lap,ms,tyre\n"),
        ):
            with self.subTest(path=path):
                text = Path(path).read_text(encoding="utf-8")
                self.assertTrue(text.startswith(old_header))
                new_path = self.write(
                    Path(path).name, text.replace(old_header, new_header, 1)
                )
                self.assertEqual(run(["summary", new_path]), run(["summary", path]))
                self.assertEqual(run(["table", new_path]), run(["table", path]))
                self.assertEqual(
                    run(["driver", new_path, "Vega"]), run(["driver", path, "Vega"])
                )
                self.assertEqual(run(["tyres", new_path]), run(["tyres", path]))

    def test_summary_uses_driver_key(self):
        path = self.write("keys.csv", "driver,lap,ms\nVega,1,70000\n")
        self.assertEqual(
            run(["summary", path]),
            '{"file":"keys.csv","results":['
            '{"driver":"Vega","laps":1,"best_ms":70000,"mean_ms":70000,"median_ms":70000,"tyres":[]}]}',
        )

    def test_min_laps_missing_file(self):
        with self.assertRaisesRegex(LapsError, "^cannot read missing.csv$"):
            run(["summary", "--min-laps", "2", "missing.csv"])


class StatsTest(unittest.TestCase):
    def test_median_odd_count(self):
        self.assertEqual(median([5000, 1000, 3000]), 3000)
        self.assertEqual(median([4200]), 4200)

    def test_median_even_count_rounds_down(self):
        # Middle two are 2000 and 2001: (2000 + 2001) / 2 = 2000.5, rounded down.
        self.assertEqual(median([9000, 2001, 1000, 2000]), 2000)
        self.assertEqual(median([1000, 3000]), 2000)

    def test_standings_median_and_mean(self):
        laps = [
            Lap("Even", 1, 9000),
            Lap("Even", 2, 2001),
            Lap("Even", 3, 1000),
            Lap("Even", 4, 2000),
        ]
        self.assertEqual(standings(laps), [DriverStats("Even", 4, 1000, 3500, 2000)])

    def test_tyre_stats(self):
        self.assertEqual(
            tyre_stats(parse_laps(TYRES_TEXT)),
            [
                TyreStats("Vega", "S", 2, 71425, 71662),
                TyreStats("Vega", "M", 1, 73200, 73200),
                TyreStats("Vega", "H", 1, 72120, 72120),
                TyreStats("Comet", "S", 2, 72460, 72735),
                TyreStats("Comet", "M", 1, 72190, 72190),
            ],
        )

    def test_standings_records_tyres_in_order(self):
        laps = parse_laps("driver,lap,ms,tyre\nA,1,5000,H\nA,2,5000,S\nA,3,5000,H\n")
        self.assertEqual(standings(laps)[0].tyres, ("S", "H"))
        self.assertEqual(standings(parse_laps(MIXED))[0].tyres, ())

    def test_standings_min_laps(self):
        laps = parse_laps(MIXED)
        self.assertEqual(
            [(r.driver, r.laps) for r in standings(laps, 2)],
            [("Mid", 2), ("Slow", 3)],
        )
        self.assertEqual(
            [(r.driver, r.laps) for r in standings(laps, 3)],
            [("Slow", 3)],
        )
        self.assertEqual(standings(laps, 4), [])


class TimeFormatTest(unittest.TestCase):
    def test_clock_has_two_digit_seconds(self):
        self.assertEqual(clock(60_000), "1:00.000")
        self.assertEqual(clock(5_007), "0:05.007")
        self.assertEqual(clock(71_425), "1:11.425")
        self.assertEqual(clock(3_600_000), "60:00.000")


class ParseTest(unittest.TestCase):
    def test_header_only(self):
        for header in ("driver,lap,ms\n", "car,lap,ms\n"):
            with self.subTest(header=header):
                self.assertEqual(parse_laps(header), [])
        for header in ("driver,lap,ms,tyre\n", "car,lap,ms,tyre\n"):
            with self.subTest(header=header):
                self.assertEqual(parse_laps(header), [])

    def test_both_headers_are_accepted(self):
        self.assertEqual(
            parse_laps("car,lap,ms\nVega,1,70000\n"),
            [Lap("Vega", 1, 70000)],
        )
        self.assertEqual(
            parse_laps("driver,lap,ms\nVega,1,70000\n"),
            [Lap("Vega", 1, 70000)],
        )

    def test_tyres(self):
        self.assertEqual(
            parse_laps("driver,lap,ms,tyre\nVega,1,70000,M\nVega,2,69000,H\n"),
            [Lap("Vega", 1, 70000, "M"), Lap("Vega", 2, 69000, "H")],
        )
        self.assertEqual(
            parse_laps("car,lap,ms,tyre\nVega,1,70000,M\n"),
            [Lap("Vega", 1, 70000, "M")],
        )

    def test_invalid_input_with_tyres(self):
        cases = {
            "driver,lap,ms,tyre\nVega,1,70000\n": "line 2: expected driver,lap,ms,tyre",
            "driver,lap,ms,tyre\nVega,1,70000,S,M\n": "line 2: expected driver,lap,ms,tyre",
            "driver,lap,ms,tyre\nVega,1,70000,S\n\n": "line 3: expected driver,lap,ms,tyre",
            "driver,lap,ms,tyre\nVega,1,70000,X\n": "line 2: bad tyre",
            "driver,lap,ms,tyre\nVega,1,70000,s\n": "line 2: bad tyre",
            "driver,lap,ms,tyre\nVega,1,70000,\n": "line 2: bad tyre",
            "driver,lap,ms,tyre\nVe ga,1,70000,S\n": "line 2: bad driver",
            "driver,lap,ms,tyre\nVega,x,70000,S\n": "line 2: bad lap",
            "driver,lap,ms,tyre\nVega,1,-1,S\n": "line 2: bad time",
            "driver,lap,ms,tyre\nVega,0,70000,S\n": "line 2: lap or time out of range",
            "driver,lap,ms,tyre\nVega,1,70000,S\nVega,1,71000,M\n": "line 3: lap out of order",
            "driver,lap,ms\nVega,1,70000,S\n": "line 2: expected driver,lap,ms",
            "car,lap,ms\nVega,1,70000,S\n": "line 2: expected driver,lap,ms",
            "car,lap,ms,tyre\nVega,1,70000\n": "line 2: expected driver,lap,ms,tyre",
            "driver,lap,ms,tyres\n": "line 1: expected driver,lap,ms",
            "car,lap,ms,tyres\n": "line 1: expected driver,lap,ms",
            "driver,lap,ms,tyre,x\n": "line 1: expected driver,lap,ms",
        }
        for text, message in cases.items():
            with self.subTest(text=text), self.assertRaises(LapsError) as caught:
                parse_laps(text)
            self.assertEqual(str(caught.exception), message)

    def test_invalid_input(self):
        cases = {
            "": "line 1: expected driver,lap,ms",
            "car,lap\nVega,1,2\n": "line 1: expected driver,lap,ms",
            "driver,lap\nVega,1,2\n": "line 1: expected driver,lap,ms",
            "driver,lap,ms\nVega,1\n": "line 2: expected driver,lap,ms",
            "car,lap,ms\nVega,1\n": "line 2: expected driver,lap,ms",
            "driver,lap,ms\nVega,1,70000\n\n": "line 3: expected driver,lap,ms",
            "driver,lap,ms\nVe ga,1,70000\n": "line 2: bad driver",
            "car,lap,ms\nVe ga,1,70000\n": "line 2: bad driver",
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


if __name__ == "__main__":
    unittest.main()
