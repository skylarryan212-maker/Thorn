import tempfile
import unittest
from pathlib import Path

from laps.cli import USAGE, run
from laps.model import LapsError
from laps.parse import parse_laps
from laps.stats import median

FIXTURE = str(Path(__file__).resolve().parent.parent / "fixtures" / "laps.csv")


class CommandTest(unittest.TestCase):
    def test_summary(self):
        self.assertEqual(
            run(["summary", FIXTURE]),
            '{"file":"laps.csv","results":['
            '{"car":"Vega","laps":3,"best_ms":71425,"mean_ms":72248,"median_ms":72120},'
            '{"car":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,"median_ms":72460}]}',
        )

    def test_table(self):
        self.assertEqual(
            run(["table", FIXTURE]),
            "POS CAR          LAPS     BEST     MEAN   MEDIAN      GAP\n"
            "  1 Vega            3 1:11.425 1:12.248 1:12.120        -\n"
            "  2 Comet           3 1:12.190 1:12.553 1:12.460   +0.765",
        )

    def test_table_min_laps(self):
        self.assertEqual(
            run(["table", "--min-laps", "3", FIXTURE]), run(["table", FIXTURE])
        )
        self.assertEqual(
            run(["table", "--min-laps", "4", FIXTURE]),
            "POS CAR          LAPS     BEST     MEAN   MEDIAN      GAP",
        )

    def test_min_laps_drops_cars_and_changes_leader(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "mixed.csv"
            path.write_text(
                "car,lap,ms\nFast,1,60000\nSlow,1,70000\nSlow,2,71000\n"
                "Slow,3,72000\nMid,1,65000\nMid,2,66001\n",
                encoding="utf-8",
            )
            out = run(["summary", "--min-laps", "2", str(path)])
            self.assertEqual(
                out,
                '{"file":"mixed.csv","results":['
                '{"car":"Mid","laps":2,"best_ms":65000,"mean_ms":65500,"median_ms":65500},'
                '{"car":"Slow","laps":3,"best_ms":70000,"mean_ms":71000,"median_ms":71000}]}',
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
            ["car", "--min-laps", "2", FIXTURE, "Vega"],
        ):
            with self.subTest(argv=argv), self.assertRaises(LapsError) as caught:
                run(argv)
            self.assertEqual(str(caught.exception), USAGE)

    def test_min_laps_accepts_leading_zeros_and_nine_digits(self):
        self.assertIn("Vega", run(["table", "--min-laps", "003", FIXTURE]))
        self.assertNotIn("Vega", run(["table", "--min-laps", "999999999", FIXTURE]))

    def test_car(self):
        self.assertEqual(
            run(["car", FIXTURE, "Vega"]),
            "Vega: 3 laps, best 1:11.425 on lap 2\n"
            "  1 1:13.200 +1.775\n"
            "  2 1:11.425 best\n"
            "  3 1:12.120 +0.695",
        )

    def test_unknown_car(self):
        with self.assertRaisesRegex(LapsError, "^no such car: Zed$"):
            run(["car", FIXTURE, "Zed"])

    def test_usage(self):
        for argv in ([], ["summary"], ["table", "a", "b"], ["lap", FIXTURE]):
            with self.subTest(argv=argv), self.assertRaises(LapsError) as caught:
                run(argv)
            self.assertEqual(str(caught.exception), USAGE)

    def test_unreadable_file(self):
        with self.assertRaisesRegex(LapsError, "^cannot read missing.csv$"):
            run(["summary", "missing.csv"])


class MedianTest(unittest.TestCase):
    def test_median(self):
        self.assertEqual(median([5]), 5)
        self.assertEqual(median([9, 1, 5]), 5)
        self.assertEqual(median([4, 1, 3, 2]), 2)  # (2 + 3) // 2, rounded down
        self.assertEqual(median([10, 20]), 15)
        self.assertEqual(median([10, 21]), 15)


class ParseTest(unittest.TestCase):
    def test_header_only(self):
        self.assertEqual(parse_laps("car,lap,ms\n"), [])

    def test_invalid_input(self):
        cases = {
            "": "line 1: expected car,lap,ms",
            "car,lap\nVega,1,2\n": "line 1: expected car,lap,ms",
            "car,lap,ms\nVega,1\n": "line 2: expected car,lap,ms",
            "car,lap,ms\nVega,1,70000\n\n": "line 3: expected car,lap,ms",
            "car,lap,ms\nVe ga,1,70000\n": "line 2: bad car",
            "car,lap,ms\nVega,one,70000\n": "line 2: bad lap",
            "car,lap,ms\nVega,1,-5\n": "line 2: bad time",
            "car,lap,ms\nVega,0,70000\n": "line 2: lap or time out of range",
            "car,lap,ms\nVega,1,86400001\n": "line 2: lap or time out of range",
            "car,lap,ms\nVega,2,70000\nVega,2,71000\n": "line 3: lap out of order",
        }
        for text, message in cases.items():
            with self.subTest(text=text), self.assertRaises(LapsError) as caught:
                parse_laps(text)
            self.assertEqual(str(caught.exception), message)


if __name__ == "__main__":
    unittest.main()
