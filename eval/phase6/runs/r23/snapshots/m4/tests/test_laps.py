import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from laps.cli import USAGE, run
from laps.model import DriverStats, Lap, LapsError
from laps.parse import parse_laps
from laps.report import table
from laps.stats import median, standings
from laps.timefmt import clock, gap

PROJECT = Path(__file__).resolve().parent.parent
FIXTURE = str(PROJECT / "fixtures" / "laps.csv")
TYRE_FIXTURE = str(PROJECT / "fixtures" / "tyres.csv")

# Ghost has one lap and is the quickest driver overall; without --min-laps 2 it leads.
FILTER_CSV = (
    "driver,lap,ms\n"
    "Ghost,1,60000\n"
    "Vega,1,71000\n"
    "Vega,2,72001\n"
    "Comet,1,73000\n"
    "Comet,2,72000\n"
    "Comet,3,70999\n"
)
HEADER_ROW = "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP"


class CommandTest(unittest.TestCase):
    def test_summary(self):
        self.assertEqual(
            run(["summary", FIXTURE]),
            '{"file":"laps.csv","results":['
            '{"driver":"Vega","laps":3,"best_ms":71425,"mean_ms":72248,"median_ms":72120,"tyres":[]},'
            '{"driver":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,"median_ms":72460,"tyres":[]}]}',
        )

    def test_summary_lists_tyres_in_s_m_h_order(self):
        self.assertEqual(
            run(["summary", TYRE_FIXTURE]),
            '{"file":"tyres.csv","results":['
            '{"driver":"Vega","laps":4,"best_ms":71425,"mean_ms":72161,"median_ms":72010,'
            '"tyres":["S","M","H"]},'
            '{"driver":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,"median_ms":72460,'
            '"tyres":["S","M"]}]}',
        )

    def test_table(self):
        self.assertEqual(
            run(["table", FIXTURE]),
            HEADER_ROW + "\n"
            "  1 Vega            3 1:11.425 1:12.248 1:12.120        -\n"
            "  2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765",
        )

    def test_table_with_min_laps(self):
        self.assertEqual(
            run(["table", "--min-laps", "3", FIXTURE]),
            HEADER_ROW + "\n"
            "  1 Vega            3 1:11.425 1:12.248 1:12.120        -\n"
            "  2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765",
        )

    def test_summary_with_min_laps(self):
        self.assertEqual(
            run(["summary", "--min-laps", "3", FIXTURE]), run(["summary", FIXTURE])
        )

    def test_min_laps_one_is_the_default(self):
        self.assertEqual(run(["table", "--min-laps", "1", FIXTURE]), run(["table", FIXTURE]))
        self.assertEqual(
            run(["summary", "--min-laps", "1", FIXTURE]), run(["summary", FIXTURE])
        )

    def test_min_laps_leaves_out_drivers_and_changes_the_leader(self):
        with tempfile.TemporaryDirectory() as directory:
            path = str(Path(directory) / "race.csv")
            Path(path).write_text(FILTER_CSV, encoding="utf-8")
            unfiltered = run(["table", path]).splitlines()
            self.assertEqual(unfiltered[1].split()[:2], ["1", "Ghost"])
            self.assertEqual(
                run(["table", "--min-laps", "2", path]),
                HEADER_ROW + "\n"
                "  1 Comet           3 1:10.999 1:11.999 1:12.000        -\n"
                "  2 Vega            2 1:11.000 1:11.500 1:11.500   +0.001",
            )
            self.assertEqual(
                run(["summary", "--min-laps", "2", path]),
                '{"file":"race.csv","results":['
                '{"driver":"Comet","laps":3,"best_ms":70999,"mean_ms":71999,"median_ms":72000,'
                '"tyres":[]},'
                '{"driver":"Vega","laps":2,"best_ms":71000,"mean_ms":71500,"median_ms":71500,'
                '"tyres":[]}]}',
            )

    def test_min_laps_above_every_driver_leaves_no_results(self):
        self.assertEqual(
            run(["summary", "--min-laps", "4", FIXTURE]),
            '{"file":"laps.csv","results":[]}',
        )
        self.assertEqual(run(["table", "--min-laps", "4", FIXTURE]), HEADER_ROW)

    def test_min_laps_accepts_leading_zeros_and_large_counts(self):
        self.assertEqual(
            run(["table", "--min-laps", "003", FIXTURE]),
            run(["table", "--min-laps", "3", FIXTURE]),
        )
        self.assertEqual(
            run(["table", "--min-laps", "999999999", FIXTURE]),
            run(["table", "--min-laps", "4", FIXTURE]),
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
            run(["car", TYRE_FIXTURE, "Vega"]), run(["driver", TYRE_FIXTURE, "Vega"])
        )

    def test_driver_with_tyres(self):
        self.assertEqual(
            run(["driver", TYRE_FIXTURE, "Vega"]),
            "Vega: 4 laps, best 1:11.425 on lap 2\n"
            "  1 1:13.200 +1.775 M\n"
            "  2 1:11.425 best S\n"
            "  3 1:12.120 +0.695 H\n"
            "  4 1:11.900 +0.475 S",
        )

    def test_tyres_command(self):
        self.assertEqual(
            run(["tyres", TYRE_FIXTURE]),
            "Vega S 2 1:11.425 1:11.662\n"
            "Vega M 1 1:13.200 1:13.200\n"
            "Vega H 1 1:12.120 1:12.120\n"
            "Comet S 2 1:12.460 1:12.735\n"
            "Comet M 1 1:12.190 1:12.190",
        )

    def test_tyres_command_gives_no_output_without_tyres(self):
        self.assertEqual(run(["tyres", FIXTURE]), "")
        with tempfile.TemporaryDirectory() as directory:
            path = str(Path(directory) / "plain.csv")
            Path(path).write_text("driver,lap,ms,tyre\n", encoding="utf-8")
            self.assertEqual(run(["tyres", path]), "")

    def test_tyres_command_ignores_min_laps(self):
        for argv in (
            ["tyres", "--min-laps", "3", TYRE_FIXTURE],
            ["tyres", "--min-laps"],
        ):
            with self.subTest(argv=argv), self.assertRaises(LapsError) as caught:
                run(argv)
            self.assertEqual(str(caught.exception), USAGE)

    def test_no_output_is_printed_as_nothing(self):
        result = subprocess.run(
            [sys.executable, "-m", "laps", "tyres", FIXTURE],
            cwd=PROJECT,
            capture_output=True,
            text=True,
            check=True,
        )
        self.assertEqual(result.stdout, "")
        self.assertEqual(result.stderr, "")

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
            ["summary", "--min-laps"],
            ["table", "--min-laps", FIXTURE],
            ["driver", "--min-laps", "3", FIXTURE, "Vega"],
            ["driver", FIXTURE, "Vega", "--min-laps", "3"],
            ["driver", FIXTURE],
        ):
            with self.subTest(argv=argv), self.assertRaises(LapsError) as caught:
                run(argv)
            self.assertEqual(str(caught.exception), USAGE)

    def test_bad_min_laps(self):
        values = ["0", "00", "-1", "+3", "3.0", "x", "", " 3", "1234567890"]
        for value in values:
            for argv in (
                ["summary", "--min-laps", value, FIXTURE],
                ["table", "--min-laps", value, FIXTURE],
            ):
                with self.subTest(argv=argv), self.assertRaises(LapsError) as caught:
                    run(argv)
                self.assertEqual(str(caught.exception), USAGE)

    def test_bad_option_placement(self):
        for argv in (
            ["table", "--min-laps", "3", "--min-laps", "3", FIXTURE],
            ["table", FIXTURE, "--min-laps", "3"],
            ["--min-laps", "3", "table", FIXTURE],
        ):
            with self.subTest(argv=argv), self.assertRaises(LapsError) as caught:
                run(argv)
            self.assertEqual(str(caught.exception), USAGE)

    def test_usage_is_reported_before_reading_the_file(self):
        with self.assertRaises(LapsError) as caught:
            run(["table", "--min-laps", "0", "missing.csv"])
        self.assertEqual(str(caught.exception), USAGE)

    def test_unreadable_file(self):
        with self.assertRaisesRegex(LapsError, "^cannot read missing.csv$"):
            run(["summary", "missing.csv"])
        with self.assertRaisesRegex(LapsError, "^cannot read missing.csv$"):
            run(["table", "--min-laps", "2", "missing.csv"])

    def test_legacy_car_headers_still_work(self):
        text = "car,lap,ms\nVega,1,71425\nComet,1,72190\n"
        with tempfile.TemporaryDirectory() as directory:
            legacy = str(Path(directory) / "legacy.csv")
            Path(legacy).write_text(text, encoding="utf-8")
            self.assertEqual(
                run(["table", legacy]),
                HEADER_ROW + "\n"
                "  1 Vega            1 1:11.425 1:11.425 1:11.425        -\n"
                "  2 Comet           1 1:12.190 1:12.190 1:12.190   +0.765",
            )
            self.assertEqual(
                run(["driver", legacy, "Vega"]),
                "Vega: 1 laps, best 1:11.425 on lap 1\n  1 1:11.425 best",
            )


class ReportedBugsTest(unittest.TestCase):
    def write(self, directory, text):
        path = str(Path(directory) / "race.csv")
        Path(path).write_text(text, encoding="utf-8")
        return path

    def test_gap_is_measured_from_the_leader_on_every_row(self):
        # Bug: each gap was measured from the row above, not from the leader.
        text = "driver,lap,ms\nA,1,71425\nB,1,71900\nC,1,72100\n"
        with tempfile.TemporaryDirectory() as directory:
            self.assertEqual(
                run(["table", self.write(directory, text)]),
                HEADER_ROW + "\n"
                "  1 A               1 1:11.425 1:11.425 1:11.425        -\n"
                "  2 B               1 1:11.900 1:11.900 1:11.900   +0.475\n"
                "  3 C               1 1:12.100 1:12.100 1:12.100   +0.675",
            )

    def test_gap_is_measured_from_the_leader_with_many_drivers(self):
        rows = [
            DriverStats(f"D{i}", 1, 70000 + 1000 * i, 70000 + 1000 * i, 70000 + 1000 * i)
            for i in range(5)
        ]
        gaps = [line.split()[-1] for line in table(rows).splitlines()[1:]]
        self.assertEqual(gaps, ["-", "+1.000", "+2.000", "+3.000", "+4.000"])

    def test_seconds_below_ten_keep_their_leading_zero(self):
        # Bug: 65,123 ms was printed as 1:5.123.
        text = "driver,lap,ms\nQuick,1,65123\n"
        with tempfile.TemporaryDirectory() as directory:
            path = self.write(directory, text)
            self.assertEqual(
                run(["table", path]),
                HEADER_ROW + "\n"
                "  1 Quick           1 1:05.123 1:05.123 1:05.123        -",
            )
            self.assertEqual(
                run(["driver", path, "Quick"]),
                "Quick: 1 laps, best 1:05.123 on lap 1\n  1 1:05.123 best",
            )

    def test_seconds_below_ten_in_clock_and_gap(self):
        self.assertEqual(clock(65123), "1:05.123")
        self.assertEqual(clock(9999), "0:09.999")
        self.assertEqual(clock(60000), "1:00.000")
        self.assertEqual(clock(1), "0:00.001")
        self.assertEqual(clock(86_400_000), "1440:00.000")
        self.assertEqual(gap(475), "+0.475")
        self.assertEqual(gap(5000), "+5.000")


class StatsTest(unittest.TestCase):
    def test_median_of_odd_count_is_the_middle_time(self):
        self.assertEqual(median([72000, 70000, 71000]), 71000)
        self.assertEqual(median([5]), 5)

    def test_median_of_even_count_is_mean_of_middle_times_rounded_down(self):
        self.assertEqual(median([70001, 70002]), 70001)
        self.assertEqual(median([70004, 70001, 70002, 70003]), 70002)
        self.assertEqual(median([1, 2]), 1)

    def test_standings_carry_the_median(self):
        laps = [Lap("Vega", n, ms) for n, ms in enumerate([70001, 70001, 70010, 70002], 1)]
        self.assertEqual(
            standings(laps),
            [DriverStats("Vega", 4, 70001, 70003, 70001)],
        )

    def test_standings_keep_only_drivers_with_enough_laps(self):
        laps = parse_laps(FILTER_CSV)
        self.assertEqual([r.driver for r in standings(laps)], ["Ghost", "Comet", "Vega"])
        self.assertEqual([r.driver for r in standings(laps, 2)], ["Comet", "Vega"])
        self.assertEqual([r.driver for r in standings(laps, 4)], [])


class ParseTest(unittest.TestCase):
    def test_usage_text(self):
        self.assertEqual(
            USAGE,
            "usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE"
            " | laps driver FILE DRIVER | laps tyres FILE",
        )

    def test_header_only(self):
        self.assertEqual(parse_laps("driver,lap,ms\n"), [])
        self.assertEqual(parse_laps("car,lap,ms\n"), [])

    def test_tyre_header_only(self):
        self.assertEqual(parse_laps("driver,lap,ms,tyre\n"), [])
        self.assertEqual(parse_laps("car,lap,ms,tyre\n"), [])

    def test_legacy_and_new_headers_parse_the_same(self):
        self.assertEqual(
            parse_laps("car,lap,ms\nVega,1,70000\n"), parse_laps("driver,lap,ms\nVega,1,70000\n")
        )
        self.assertEqual(
            parse_laps("car,lap,ms,tyre\nVega,1,70000,S\n"),
            parse_laps("driver,lap,ms,tyre\nVega,1,70000,S\n"),
        )

    def test_tyre_is_parsed(self):
        self.assertEqual(
            parse_laps("driver,lap,ms,tyre\nVega,1,70000,S\nVega,2,71000,H\n"),
            [Lap("Vega", 1, 70000, "S"), Lap("Vega", 2, 71000, "H")],
        )

    def test_files_without_tyres_have_no_tyre(self):
        self.assertEqual(parse_laps("driver,lap,ms\nVega,1,70000\n"), [Lap("Vega", 1, 70000)])

    def test_invalid_input(self):
        cases = {
            "": "line 1: expected driver,lap,ms",
            "driver,lap\nVega,1,2\n": "line 1: expected driver,lap,ms",
            "car,lap\nVega,1,2\n": "line 1: expected driver,lap,ms",
            "driver,lap,ms\nVega,1\n": "line 2: expected driver,lap,ms",
            "driver,lap,ms\nVega,1,70000\n\n": "line 3: expected driver,lap,ms",
            "driver,lap,ms\nVe ga,1,70000\n": "line 2: bad driver",
            "driver,lap,ms\nVega,one,70000\n": "line 2: bad lap",
            "driver,lap,ms\nVega,1,-5\n": "line 2: bad time",
            "driver,lap,ms\nVega,0,70000\n": "line 2: lap or time out of range",
            "driver,lap,ms\nVega,1,86400001\n": "line 2: lap or time out of range",
            "driver,lap,ms\nVega,2,70000\nVega,2,71000\n": "line 3: lap out of order",
            "car,lap,ms\nVe ga,1,70000\n": "line 2: bad driver",
        }
        for text, message in cases.items():
            with self.subTest(text=text), self.assertRaises(LapsError) as caught:
                parse_laps(text)
            self.assertEqual(str(caught.exception), message)

    def test_invalid_input_with_tyres(self):
        cases = {
            "driver,lap,ms,tyres\n": "line 1: expected driver,lap,ms",
            "driver,lap,ms,tyre\nVega,1,70000\n": "line 2: expected driver,lap,ms,tyre",
            "driver,lap,ms,tyre\nVega,1,70000,S,M\n": "line 2: expected driver,lap,ms,tyre",
            "driver,lap,ms,tyre\nVega,1,70000,\n": "line 2: bad tyre",
            "driver,lap,ms,tyre\nVega,1,70000,X\n": "line 2: bad tyre",
            "driver,lap,ms,tyre\nVega,1,70000,s\n": "line 2: bad tyre",
            "driver,lap,ms,tyre\nVega,1,70000,S\n\n": "line 3: expected driver,lap,ms,tyre",
            "driver,lap,ms,tyre\nVega,1,70000,S\nVega,1,71000,M\n": "line 3: lap out of order",
            "driver,lap,ms,tyre\nVega,0,70000,S\n": "line 2: lap or time out of range",
            "driver,lap,ms\nVega,1,70000,S\n": "line 2: expected driver,lap,ms",
            "car,lap,ms,tyre\nVega,1,70000\n": "line 2: expected driver,lap,ms,tyre",
        }
        for text, message in cases.items():
            with self.subTest(text=text), self.assertRaises(LapsError) as caught:
                parse_laps(text)
            self.assertEqual(str(caught.exception), message)


if __name__ == "__main__":
    unittest.main()
