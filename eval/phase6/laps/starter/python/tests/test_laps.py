import unittest
from pathlib import Path

from laps.cli import USAGE, run
from laps.model import LapsError
from laps.parse import parse_laps

FIXTURE = str(Path(__file__).resolve().parent.parent / "fixtures" / "laps.csv")


class CommandTest(unittest.TestCase):
    def test_summary(self):
        self.assertEqual(
            run(["summary", FIXTURE]),
            '{"file":"laps.csv","results":['
            '{"car":"Vega","laps":3,"best_ms":71425,"mean_ms":72248},'
            '{"car":"Comet","laps":3,"best_ms":72190,"mean_ms":72553}]}',
        )

    def test_table(self):
        self.assertEqual(
            run(["table", FIXTURE]),
            "POS CAR          LAPS     BEST     MEAN      GAP\n"
            "  1 Vega            3 1:11.425 1:12.248        -\n"
            "  2 Comet           3 1:12.190 1:12.553   +0.765",
        )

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
