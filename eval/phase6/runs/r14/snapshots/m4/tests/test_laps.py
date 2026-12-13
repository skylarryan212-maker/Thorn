import tempfile
import unittest
from pathlib import Path

from laps.cli import USAGE, run
from laps.model import Lap, LapsError
from laps.parse import parse_laps
from laps.stats import median
from laps.timefmt import clock, gap

FIXTURES = Path(__file__).resolve().parent.parent / "fixtures"
FIXTURE = str(FIXTURES / "laps.csv")
TYRE_FIXTURE = str(FIXTURES / "tyres.csv")


TABLE = (
    "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP\n"
    "  1 Vega            3 1:11.425 1:12.248 1:12.120        -\n"
    "  2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765"
)


class TimeFormatTest(unittest.TestCase):
    def test_clock(self):
        self.assertEqual(clock(65_123), "1:05.123")
        self.assertEqual(clock(60_000), "1:00.000")
        self.assertEqual(clock(9_007), "0:09.007")
        self.assertEqual(clock(71_425), "1:11.425")
        self.assertEqual(clock(86_400_000), "1440:00.000")

    def test_gap(self):
        self.assertEqual(gap(675), "+0.675")
        self.assertEqual(gap(65_123), "+65.123")


class TyreCommandTest(unittest.TestCase):
    def test_tyres(self):
        self.assertEqual(
            run(["tyres", TYRE_FIXTURE]),
            "Vega S 2 1:11.425 1:11.662\n"
            "Vega M 1 1:13.200 1:13.200\n"
            "Vega H 1 1:12.120 1:12.120\n"
            "Comet S 2 1:12.460 1:12.735\n"
            "Comet M 1 1:12.190 1:12.190",
        )

    def test_tyres_without_tyre_info_is_empty(self):
        self.assertEqual(run(["tyres", FIXTURE]), "")

    def test_summary_tyres(self):
        self.assertEqual(
            run(["summary", TYRE_FIXTURE]),
            '{"file":"tyres.csv","results":['
            '{"driver":"Vega","laps":4,"best_ms":71425,"mean_ms":72161,'
            '"median_ms":72010,"tyres":["S","M","H"]},'
            '{"driver":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,'
            '"median_ms":72460,"tyres":["S","M"]}]}',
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

    def test_table_with_tyres_is_unchanged(self):
        self.assertEqual(
            run(["table", TYRE_FIXTURE]).splitlines()[0],
            "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP",
        )

    def test_tyres_header_only(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "empty.csv"
            path.write_text("driver,lap,ms,tyre\n", encoding="utf-8")
            self.assertEqual(run(["tyres", str(path)]), "")
            self.assertEqual(
                run(["summary", str(path)]), '{"file":"empty.csv","results":[]}'
            )


class RenameTest(unittest.TestCase):
    def test_car_is_an_alias_of_driver(self):
        for fixture, name in ((FIXTURE, "Vega"), (TYRE_FIXTURE, "Comet")):
            with self.subTest(fixture=fixture):
                self.assertEqual(
                    run(["car", fixture, name]), run(["driver", fixture, name])
                )
        with self.assertRaisesRegex(LapsError, "^no such driver: Zed$"):
            run(["car", FIXTURE, "Zed"])

    def test_old_and_new_headers_give_the_same_output(self):
        with tempfile.TemporaryDirectory() as tmp:
            for header in ("car,lap,ms", "driver,lap,ms"):
                path = Path(tmp) / "a.csv"
                path.write_text(header + "\nVega,1,70000\n", encoding="utf-8")
                self.assertEqual(
                    run(["summary", str(path)]),
                    '{"file":"a.csv","results":[{"driver":"Vega","laps":1,'
                    '"best_ms":70000,"mean_ms":70000,"median_ms":70000,"tyres":[]}]}',
                )
            for header in ("car,lap,ms,tyre", "driver,lap,ms,tyre"):
                path.write_text(header + "\nVega,1,70000,S\n", encoding="utf-8")
                self.assertEqual(run(["tyres", str(path)]), "Vega S 1 1:10.000 1:10.000")

    def test_old_header_errors_quote_the_new_header(self):
        cases = {
            "car,lap,ms\nVega,1\n": "line 2: expected driver,lap,ms",
            "car,lap,ms,tyre\nVega,1,70000\n": "line 2: expected driver,lap,ms,tyre",
            "car,lap,ms\nVe ga,1,70000\n": "line 2: bad driver",
            "car,lap,ms,tyre\nVega,1,70000,Q\n": "line 2: bad tyre",
            "Car,lap,ms\n": "line 1: expected driver,lap,ms",
            "car,lap,ms,tyre,x\n": "line 1: expected driver,lap,ms",
            "driver,lap,ms,type\n": "line 1: expected driver,lap,ms",
        }
        for text, message in cases.items():
            with self.subTest(text=text), self.assertRaises(LapsError) as caught:
                parse_laps(text)
            self.assertEqual(str(caught.exception), message)

    def test_old_header_files_parse(self):
        self.assertEqual(parse_laps("car,lap,ms\nVega,1,70000\n"), [Lap("Vega", 1, 70000)])
        self.assertEqual(
            parse_laps("car,lap,ms,tyre\nVega,1,70000,M\n"), [Lap("Vega", 1, 70000, "M")]
        )


class MedianTest(unittest.TestCase):
    def test_median(self):
        self.assertEqual(median([5]), 5)
        self.assertEqual(median([9, 1, 5]), 5)
        self.assertEqual(median([4, 1]), 2)
        self.assertEqual(median([10, 1, 4, 2]), 3)
        self.assertEqual(median([1, 2, 2, 100]), 2)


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
            TABLE,
        )

    def test_table_min_laps(self):
        self.assertEqual(run(["table", "--min-laps", "3", FIXTURE]), TABLE)

    def test_table_gap_is_from_leader_and_small_seconds_padded(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "four.csv"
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

    def test_min_laps_filters_drivers(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = str(Path(tmp) / "mixed.csv")
            Path(path).write_text(
                "driver,lap,ms\nAce,1,60000\nVega,1,71000\nVega,2,72000\n"
                "Comet,1,73000\nComet,2,70000\nComet,3,74000\nComet,4,75000\n",
                encoding="utf-8",
            )
            self.assertEqual(
                run(["table", "--min-laps", "2", path]),
                "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP\n"
                "  1 Comet           4 1:10.000 1:13.000 1:13.500        -\n"
                "  2 Vega            2 1:11.000 1:11.500 1:11.500   +1.000",
            )
            self.assertEqual(
                run(["summary", "--min-laps", "4", path]),
                '{"file":"mixed.csv","results":['
                '{"driver":"Comet","laps":4,"best_ms":70000,"mean_ms":73000,'
                '"median_ms":73500,"tyres":[]}]}',
            )
            self.assertEqual(
                run(["table", "--min-laps", "5", path]),
                "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP",
            )
            self.assertEqual(run(["table", path]).count("\n"), 3)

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
        bad_n = ["0", "-1", "x", "", "1.5", "+2", "1234567890", " 3", "٣"]
        argvs = [[], ["summary"], ["table", "a", "b"], ["lap", FIXTURE]]
        argvs += [["table", "--min-laps", n, FIXTURE] for n in bad_n]
        argvs += [
            ["table", "--min-laps"],
            ["summary", "--min-laps", "3"],
            ["table", FIXTURE, "--min-laps", "3"],
            ["table", "--min-laps", "1", "--min-laps", "1", FIXTURE],
            ["tyres"],
            ["tyres", FIXTURE, FIXTURE],
            ["tyres", "--min-laps", "1", FIXTURE],
            ["driver", "--min-laps", "1", FIXTURE, "Vega"],
        ]
        for argv in argvs:
            with self.subTest(argv=argv), self.assertRaises(LapsError) as caught:
                run(argv)
            self.assertEqual(str(caught.exception), USAGE)

    def test_unreadable_file(self):
        with self.assertRaisesRegex(LapsError, "^cannot read missing.csv$"):
            run(["summary", "missing.csv"])


class ParseTest(unittest.TestCase):
    def test_header_only(self):
        self.assertEqual(parse_laps("driver,lap,ms\n"), [])

    def test_tyre_file(self):
        self.assertEqual(parse_laps("driver,lap,ms,tyre\n"), [])
        self.assertEqual(
            parse_laps("driver,lap,ms,tyre\nVega,1,70000,H\n"),
            [Lap("Vega", 1, 70000, "H")],
        )
        self.assertEqual(parse_laps("driver,lap,ms\nVega,1,70000\n")[0].tyre, None)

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
        cases = {t: m for t, m in cases.items() if m is not None}
        for text, message in cases.items():
            with self.subTest(text=text), self.assertRaises(LapsError) as caught:
                parse_laps(text)
            self.assertEqual(str(caught.exception), message)


if __name__ == "__main__":
    unittest.main()
