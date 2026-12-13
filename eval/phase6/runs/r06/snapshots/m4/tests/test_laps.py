import tempfile
import unittest
from pathlib import Path

from laps.cli import USAGE, run
from laps.model import DriverStats, LapsError
from laps.report import table
from laps.timefmt import clock, gap
from laps.parse import parse_laps
from laps.stats import median

FIXTURES = Path(__file__).resolve().parent.parent / "fixtures"
FIXTURE = str(FIXTURES / "laps.csv")
TYRE_FIXTURE = str(FIXTURES / "tyres.csv")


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
            "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP\n"
            "  1 Vega            3 1:11.425 1:12.248 1:12.120        -\n"
            "  2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765",
        )

    def test_table_min_laps(self):
        self.assertEqual(
            run(["table", "--min-laps", "3", FIXTURE]), run(["table", FIXTURE])
        )
        self.assertEqual(
            run(["table", "--min-laps", "4", FIXTURE]),
            "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP",
        )

    def test_min_laps_drops_drivers_and_changes_leader(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "mixed.csv"
            path.write_text(
                "driver,lap,ms\nFast,1,60000\nSlow,1,70000\nSlow,2,71000\n"
                "Slow,3,72000\nMid,1,65000\nMid,2,66001\n",
                encoding="utf-8",
            )
            out = run(["summary", "--min-laps", "2", str(path)])
            self.assertEqual(
                out,
                '{"file":"mixed.csv","results":['
                '{"driver":"Mid","laps":2,"best_ms":65000,"mean_ms":65500,"median_ms":65500,"tyres":[]},'
                '{"driver":"Slow","laps":3,"best_ms":70000,"mean_ms":71000,"median_ms":71000,"tyres":[]}]}',
            )
            lines = run(["table", "--min-laps", "3", str(path)]).split("\n")
            self.assertEqual(len(lines), 2)
            self.assertTrue(lines[1].endswith("-"))
            self.assertIn("Slow", lines[1])
            self.assertIn("Fast", run(["table", str(path)]))

    def test_min_laps_invalid(self):
        for n in ("0", "000", "-1", "1.5", "x", "", "1234567890", "٣", "+3", " 3"):
            for command in ("summary", "table"):
                with self.subTest(n=n, command=command), self.assertRaises(
                    LapsError
                ) as caught:
                    run([command, "--min-laps", n, FIXTURE])
                self.assertEqual(str(caught.exception), USAGE)
        for argv in (
            ["table", "--min-laps", FIXTURE],
            ["table", FIXTURE, "--min-laps", "2"],
            ["table", "--min-laps", "2", "--min-laps", "2", FIXTURE],
            ["driver", "--min-laps", "2", FIXTURE, "Vega"],
        ):
            with self.subTest(argv=argv), self.assertRaises(LapsError) as caught:
                run(argv)
            self.assertEqual(str(caught.exception), USAGE)

    def test_min_laps_accepts_leading_zeros_and_nine_digits(self):
        self.assertIn("Vega", run(["table", "--min-laps", "003", FIXTURE]))
        self.assertNotIn("Vega", run(["table", "--min-laps", "999999999", FIXTURE]))

    def test_driver(self):
        self.assertEqual(
            run(["driver", FIXTURE, "Vega"]),
            "Vega: 3 laps, best 1:11.425 on lap 2\n"
            "  1 1:13.200 +1.775\n"
            "  2 1:11.425 best\n"
            "  3 1:12.120 +0.695",
        )

    def test_unknown_driver(self):
        with self.assertRaisesRegex(LapsError, "^no such driver: Zed$"):
            run(["driver", FIXTURE, "Zed"])

    def test_usage(self):
        for argv in (
            [],
            ["summary"],
            ["table", "a", "b"],
            ["lap", FIXTURE],
            ["tyres"],
            ["tyres", FIXTURE, "x"],
            ["tyres", "--min-laps", "2", FIXTURE],
        ):
            with self.subTest(argv=argv), self.assertRaises(LapsError) as caught:
                run(argv)
            self.assertEqual(str(caught.exception), USAGE)

    def test_unreadable_file(self):
        with self.assertRaisesRegex(LapsError, "^cannot read missing.csv$"):
            run(["summary", "missing.csv"])


class TyreTest(unittest.TestCase):
    def test_usage_text(self):
        self.assertEqual(
            USAGE,
            "usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE"
            " | laps driver FILE DRIVER | laps tyres FILE",
        )

    def test_tyres(self):
        self.assertEqual(
            run(["tyres", TYRE_FIXTURE]),
            "Vega S 2 1:11.425 1:11.662\n"
            "Vega M 1 1:13.200 1:13.200\n"
            "Vega H 1 1:12.120 1:12.120\n"
            "Comet S 2 1:12.460 1:12.735\n"
            "Comet M 1 1:12.190 1:12.190",
        )

    def test_tyres_without_tyre_information(self):
        self.assertEqual(run(["tyres", FIXTURE]), "")

    def test_tyres_order_drivers_by_summary_and_tyres_s_m_h(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "t.csv"
            path.write_text(
                "driver,lap,ms,tyre\nB,1,60000,H\nB,2,61000,S\nA,1,60000,M\nA,2,59000,H\n",
                encoding="utf-8",
            )
            self.assertEqual(
                run(["tyres", str(path)]),
                "A M 1 1:00.000 1:00.000\n"
                "A H 1 0:59.000 0:59.000\n"
                "B S 1 1:01.000 1:01.000\n"
                "B H 1 1:00.000 1:00.000",
            )

    def test_summary_tyres(self):
        self.assertEqual(
            run(["summary", TYRE_FIXTURE]),
            '{"file":"tyres.csv","results":['
            '{"driver":"Vega","laps":4,"best_ms":71425,"mean_ms":72161,"median_ms":72010,'
            '"tyres":["S","M","H"]},'
            '{"driver":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,"median_ms":72460,'
            '"tyres":["S","M"]}]}',
        )

    def test_driver_tyres(self):
        self.assertEqual(
            run(["driver", TYRE_FIXTURE, "Vega"]),
            "Vega: 4 laps, best 1:11.425 on lap 2\n"
            "  1 1:13.200 +1.775 M\n"
            "  2 1:11.425 best S\n"
            "  3 1:12.120 +0.695 H\n"
            "  4 1:11.900 +0.475 S",
        )

    def test_min_laps_still_applies_to_summary_and_table(self):
        out = run(["table", "--min-laps", "4", TYRE_FIXTURE])
        self.assertIn("Vega", out)
        self.assertNotIn("Comet", out)

    def test_parse_tyres(self):
        laps = parse_laps("driver,lap,ms,tyre\nVega,1,70000,S\n")
        self.assertEqual(laps[0].tyre, "S")
        self.assertIsNone(parse_laps("driver,lap,ms\nVega,1,70000\n")[0].tyre)
        self.assertEqual(parse_laps("driver,lap,ms,tyre\n"), [])

    def test_tyre_errors(self):
        cases = {
            "driver,lap,ms,tyre\nVega,1,70000\n": "line 2: expected driver,lap,ms,tyre",
            "driver,lap,ms,tyre\nVega,1,70000,S,S\n": "line 2: expected driver,lap,ms,tyre",
            "driver,lap,ms,tyre\nVega,1,70000,S\n\n": "line 3: expected driver,lap,ms,tyre",
            "driver,lap,ms,tyre\nVega,1,70000,X\n": "line 2: bad tyre",
            "driver,lap,ms,tyre\nVega,1,70000,s\n": "line 2: bad tyre",
            "driver,lap,ms,tyre\nVega,1,70000,\n": "line 2: bad tyre",
            "driver,lap,ms,tyre\nVega,1,70000,SM\n": "line 2: bad tyre",
            "driver,lap,ms,tyre\nVe ga,1,70000,S\n": "line 2: bad driver",
            "driver,lap,ms,tyre\nVega,2,70000,S\nVega,1,70000,S\n": "line 3: lap out of order",
            "driver,lap,ms\nVega,1,70000,S\n": "line 2: expected driver,lap,ms",
            "driver,lap,ms,tyres\nVega,1,70000,S\n": "line 1: expected driver,lap,ms",
            "driver,lap,ms,tyre,x\n": "line 1: expected driver,lap,ms",
            "driver,lap,ms,tyre\r\n": "line 1: expected driver,lap,ms",
        }
        for text, message in cases.items():
            with self.subTest(text=text), self.assertRaises(LapsError) as caught:
                parse_laps(text)
            self.assertEqual(str(caught.exception), message)


class RenameTest(unittest.TestCase):
    def test_car_alias(self):
        self.assertEqual(
            run(["car", FIXTURE, "Vega"]), run(["driver", FIXTURE, "Vega"])
        )
        self.assertEqual(
            run(["car", TYRE_FIXTURE, "Vega"]), run(["driver", TYRE_FIXTURE, "Vega"])
        )
        with self.assertRaisesRegex(LapsError, "^no such driver: Zed$"):
            run(["car", FIXTURE, "Zed"])

    def test_old_and_new_headers_give_same_results(self):
        body = "Vega,1,73200,M\nComet,1,73010,S\nVega,2,71425,S\n"
        with tempfile.TemporaryDirectory() as directory:
            outputs = []
            for header in ("car,lap,ms,tyre", "driver,lap,ms,tyre"):
                path = Path(directory) / "x.csv"
                path.write_text(header + "\n" + body, encoding="utf-8")
                outputs.append(
                    [run([c, str(path)]) for c in ("summary", "table", "tyres")]
                )
            self.assertEqual(outputs[0], outputs[1])
            for header in ("car,lap,ms", "driver,lap,ms"):
                self.assertEqual(
                    parse_laps(header + "\nVega,1,70000\n")[0].driver, "Vega"
                )

    def test_old_header_errors_quote_new_header(self):
        cases = {
            "car,lap,ms\nVega,1\n": "line 2: expected driver,lap,ms",
            "car,lap,ms,tyre\nVega,1,70000\n": "line 2: expected driver,lap,ms,tyre",
            "driver,lap,ms\nVega,1,70000,S\n": "line 2: expected driver,lap,ms",
            "driver,lap,ms,tyre\nVega,1,70000\n": "line 2: expected driver,lap,ms,tyre",
            "Driver,lap,ms\n": "line 1: expected driver,lap,ms",
            "car,lap,ms,driver\n": "line 1: expected driver,lap,ms",
            "": "line 1: expected driver,lap,ms",
            "driver,lap,ms\nVe ga,1,70000\n": "line 2: bad driver",
        }
        for text, message in cases.items():
            with self.subTest(text=text), self.assertRaises(LapsError) as caught:
                parse_laps(text)
            self.assertEqual(str(caught.exception), message)

    def test_json_key_and_table_header(self):
        self.assertIn('"driver":"Vega"', run(["summary", FIXTURE]))
        self.assertNotIn('"car"', run(["summary", FIXTURE]))
        header = run(["table", FIXTURE]).split("\n")[0]
        self.assertEqual(header[:18], "POS DRIVER       L"[:18])


class FormatTest(unittest.TestCase):
    def test_clock_pads_seconds(self):
        self.assertEqual(clock(65_123), "1:05.123")
        self.assertEqual(clock(60_000), "1:00.000")
        self.assertEqual(clock(9_007), "0:09.007")
        self.assertEqual(clock(71_425), "1:11.425")
        self.assertEqual(clock(86_400_000), "1440:00.000")

    def test_gap(self):
        self.assertEqual(gap(765), "+0.765")
        self.assertEqual(gap(12_005), "+12.005")

    def test_table_gap_is_from_leader_and_pads_seconds(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "three.csv"
            path.write_text(
                "driver,lap,ms\nA,1,71425\nB,1,71900\nC,1,72100\nD,1,65123\n",
                encoding="utf-8",
            )
            self.assertEqual(
                run(["table", str(path)]),
                "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP\n"
                "  1 D               1 1:05.123 1:05.123 1:05.123        -\n"
                "  2 A               1 1:11.425 1:11.425 1:11.425   +6.302\n"
                "  3 B               1 1:11.900 1:11.900 1:11.900   +6.777\n"
                "  4 C               1 1:12.100 1:12.100 1:12.100   +6.977",
            )
            self.assertEqual(
                run(["driver", str(path), "D"]),
                "D: 1 laps, best 1:05.123 on lap 1\n  1 1:05.123 best",
            )

    def test_gaps_for_three_drivers(self):
        results = [
            DriverStats("A", 1, 71425, 71425, 71425),
            DriverStats("B", 1, 71900, 71900, 71900),
            DriverStats("C", 1, 72100, 72100, 72100),
        ]
        lines = table(results).split("\n")
        self.assertTrue(lines[2].endswith("+0.475"))
        self.assertTrue(lines[3].endswith("+0.675"))


class MedianTest(unittest.TestCase):
    def test_median(self):
        self.assertEqual(median([5]), 5)
        self.assertEqual(median([9, 1, 5]), 5)
        self.assertEqual(median([4, 1, 3, 2]), 2)  # (2 + 3) // 2, rounded down
        self.assertEqual(median([10, 20]), 15)
        self.assertEqual(median([10, 21]), 15)


class ParseTest(unittest.TestCase):
    def test_header_only(self):
        self.assertEqual(parse_laps("driver,lap,ms\n"), [])

    def test_invalid_input(self):
        cases = {
            "": "line 1: expected driver,lap,ms",
            "driver,lap\nVega,1,2\n": "line 1: expected driver,lap,ms",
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


if __name__ == "__main__":
    unittest.main()
