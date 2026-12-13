import json
import tempfile
import unittest
from pathlib import Path

from laps.cli import USAGE, run
from laps.model import LapsError
from laps.model import Lap
from laps.parse import parse_laps
from laps.stats import median, standings
from laps.timefmt import clock, gap

TYRE_FILE = (
    "driver,lap,ms,tyre\n"
    "Vega,1,73200,M\n"
    "Comet,1,73010,S\n"
    "Vega,2,71425,S\n"
    "Comet,2,72460,S\n"
    "Vega,3,72120,H\n"
    "Comet,3,72190,M\n"
    "Vega,4,71900,S\n"
)
FIXTURE = str(Path(__file__).resolve().parent.parent / "fixtures" / "laps.csv")


def write(folder: str, text: str) -> str:
    path = Path(folder) / "laps.csv"
    path.write_text(text, encoding="utf-8")
    return str(path)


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


class MedianTest(unittest.TestCase):
    def test_median(self):
        self.assertEqual(median([5]), 5)
        self.assertEqual(median([9, 1, 5]), 5)
        self.assertEqual(median([4, 1]), 2)  # (1 + 4) // 2 rounded down
        self.assertEqual(median([10, 40, 20, 31]), 25)  # (20 + 31) // 2
        self.assertEqual(median([3, 3, 1, 100]), 3)

    def test_standings_median(self):
        laps = [Lap("A", i, ms) for i, ms in enumerate([300, 100, 200, 250], start=1)]
        self.assertEqual(standings(laps)[0].median_ms, 225)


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

    def test_table_gap_is_to_leader(self):
        with tempfile.TemporaryDirectory() as folder:
            path = write(folder, "driver,lap,ms\nA,1,70000\nB,1,71000\nC,1,73500\n")
            lines = run(["table", path]).split("\n")
        self.assertTrue(lines[2].endswith("   +1.000"))
        self.assertTrue(lines[3].endswith("   +3.500"))

    def test_table_gaps_three_drivers(self):
        with tempfile.TemporaryDirectory() as folder:
            path = write(folder, "driver,lap,ms\nA,1,71425\nB,1,71900\nC,1,72100\n")
            lines = run(["table", path]).split("\n")
        self.assertEqual(
            [line[-8:] for line in lines[1:]], ["       -", "  +0.475", "  +0.675"]
        )

    def test_small_seconds_in_every_command(self):
        with tempfile.TemporaryDirectory() as folder:
            path = write(folder, "driver,lap,ms\nA,1,65123\nA,2,66000\n")
            outputs = [run(["table", path]), run(["driver", path, "A"])]
        for output in outputs:
            self.assertIn("1:05.123", output)
            self.assertNotIn("1:5.", output)

    def test_min_laps(self):
        with tempfile.TemporaryDirectory() as folder:
            path = write(
                folder,
                "driver,lap,ms\nA,1,70000\nB,1,71000\nB,2,71000\nC,1,60000\nC,2,80000\nC,3,80000\n",
            )
            self.assertEqual(
                [r["driver"] for r in json.loads(run(["summary", path]))["results"]],
                ["C", "A", "B"],
            )
            self.assertEqual(
                [r["driver"] for r in json.loads(run(["summary", "--min-laps", "2", path]))["results"]],
                ["C", "B"],
            )
            self.assertEqual(
                [r["driver"] for r in json.loads(run(["summary", "--min-laps", "3", path]))["results"]],
                ["C"],
            )
            table = run(["table", "--min-laps", "2", path]).split("\n")
            self.assertEqual(len(table), 3)
            self.assertTrue(table[1].endswith("        -"))
            self.assertEqual(run(["table", "--min-laps", "4", path]).split("\n"), table[:1])
            # the leader is the quickest driver that remains
            lead = run(["table", "--min-laps", "2", path]).split("\n")[1]
            self.assertIn(" C ", lead)
            only_b = write(folder, "driver,lap,ms\nA,1,10000\nB,1,71000\nB,2,71000\n")
            rows = run(["table", "--min-laps", "2", only_b]).split("\n")
            self.assertEqual(len(rows), 2)
            self.assertIn(" B ", rows[1])
            self.assertTrue(rows[1].endswith("        -"))

    def test_min_laps_accepted_forms(self):
        for count in ("1", "007", "999999999"):
            with self.subTest(count=count):
                run(["summary", "--min-laps", count, FIXTURE])

    def test_min_laps_usage_errors(self):
        bad = ["0", "000", "-1", "+1", "1.5", "x", "", "1000000000", " 1", "١"]
        for count in bad:
            for command in ("summary", "table"):
                with self.subTest(command=command, count=count), self.assertRaises(LapsError) as caught:
                    run([command, "--min-laps", count, FIXTURE])
                self.assertEqual(str(caught.exception), USAGE)
        for argv in (
            ["summary", "--min-laps", FIXTURE],
            ["summary", FIXTURE, "--min-laps", "2"],
            ["table", "--min-laps", "2", "--min-laps", "2", FIXTURE],
            ["driver", "--min-laps", "2", FIXTURE, "Vega"],
        ):
            with self.subTest(argv=argv), self.assertRaises(LapsError) as caught:
                run(argv)
            self.assertEqual(str(caught.exception), USAGE)

    def test_usage_before_reading(self):
        with self.assertRaises(LapsError) as caught:
            run(["table", "--min-laps", "0", "missing.csv"])
        self.assertEqual(str(caught.exception), USAGE)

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
        with self.assertRaisesRegex(LapsError, "^no such driver: Zed$"):
            run(["car", FIXTURE, "Zed"])

    def test_unknown_driver(self):
        with self.assertRaisesRegex(LapsError, "^no such driver: Zed$"):
            run(["driver", FIXTURE, "Zed"])

    def test_old_and_new_headers_give_the_same_output(self):
        old = TYRE_FILE.replace("driver,", "car,", 1)
        self.assertTrue(old.startswith("car,lap,ms,tyre\n"))
        with tempfile.TemporaryDirectory() as folder:
            new_path = write(folder, TYRE_FILE)
            old_path = str(Path(folder) / "old.csv")
            Path(old_path).write_text(old, encoding="utf-8")
            for command in (["table"], ["tyres"], ["driver", "Vega"]):
                argv = [command[0], "{}", *command[1:]]
                with self.subTest(command=command):
                    self.assertEqual(
                        run([a.replace("{}", old_path) for a in argv]),
                        run([a.replace("{}", new_path) for a in argv]),
                    )
        self.assertNotIn("car", run(["table", FIXTURE]).lower())

    def test_tyres(self):
        with tempfile.TemporaryDirectory() as folder:
            path = write(folder, TYRE_FILE)
            self.assertEqual(
                run(["tyres", path]),
                "Vega S 2 1:11.425 1:11.662\n"
                "Vega M 1 1:13.200 1:13.200\n"
                "Vega H 1 1:12.120 1:12.120\n"
                "Comet S 2 1:12.460 1:12.735\n"
                "Comet M 1 1:12.190 1:12.190",
            )

    def test_tyres_without_tyre_data(self):
        self.assertEqual(run(["tyres", FIXTURE]), "")
        with tempfile.TemporaryDirectory() as folder:
            self.assertEqual(run(["tyres", write(folder, "driver,lap,ms,tyre\n")]), "")

    def test_tyres_ignores_min_laps(self):
        with self.assertRaises(LapsError) as caught:
            run(["tyres", "--min-laps", "2", FIXTURE])
        self.assertEqual(str(caught.exception), USAGE)

    def test_summary_tyres(self):
        with tempfile.TemporaryDirectory() as folder:
            results = json.loads(run(["summary", write(folder, TYRE_FILE)]))["results"]
        self.assertEqual(
            [(r["driver"], r["tyres"]) for r in results],
            [("Vega", ["S", "M", "H"]), ("Comet", ["S", "M"])],
        )
        self.assertTrue(
            run(["summary", FIXTURE]).count('"tyres":[]') == 2
        )

    def test_driver_with_tyres(self):
        with tempfile.TemporaryDirectory() as folder:
            self.assertEqual(
                run(["driver", write(folder, TYRE_FILE), "Vega"]),
                "Vega: 4 laps, best 1:11.425 on lap 2\n"
                "  1 1:13.200 +1.775 M\n"
                "  2 1:11.425 best S\n"
                "  3 1:12.120 +0.695 H\n"
                "  4 1:11.900 +0.475 S",
            )

    def test_table_with_tyres_unchanged(self):
        with tempfile.TemporaryDirectory() as folder:
            lines = run(["table", write(folder, TYRE_FILE)]).split("\n")
        self.assertEqual(lines[0], "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP")
        self.assertEqual(len(lines), 3)

    def test_usage(self):
        for argv in (
            [],
            ["summary"],
            ["table", "a", "b"],
            ["lap", FIXTURE],
            ["tyres"],
            ["tyres", "a", "b"],
        ):
            with self.subTest(argv=argv), self.assertRaises(LapsError) as caught:
                run(argv)
            self.assertEqual(str(caught.exception), USAGE)

    def test_unreadable_file(self):
        with self.assertRaisesRegex(LapsError, "^cannot read missing.csv$"):
            run(["summary", "missing.csv"])


class ParseTest(unittest.TestCase):
    def test_header_only(self):
        self.assertEqual(parse_laps("driver,lap,ms\n"), [])

    def test_old_headers(self):
        self.assertEqual(parse_laps("car,lap,ms\n"), [])
        self.assertEqual(parse_laps("car,lap,ms,tyre\n"), [])
        self.assertEqual(parse_laps("car,lap,ms\nVega,1,70000\n")[0].driver, "Vega")
        self.assertEqual(parse_laps("car,lap,ms,tyre\nVega,1,70000,S\n")[0].tyre, "S")
        old_errors = {
            "car,lap,ms\nVega,1\n": "line 2: expected driver,lap,ms",
            "car,lap,ms,tyre\nVega,1,70000\n": "line 2: expected driver,lap,ms,tyre",
            "car,lap,ms,tyre\nVe ga,1,70000,S\n": "line 2: bad driver",
            "car,lap,ms,tyre\nVega,1,70000,X\n": "line 2: bad tyre",
            "car,lap\nVega,1\n": "line 1: expected driver,lap,ms",
            "driver,lap,ms,car\nVega,1,70000,S\n": "line 1: expected driver,lap,ms",
            "Car,lap,ms\nVega,1,70000\n": "line 1: expected driver,lap,ms",
        }
        for text, message in old_errors.items():
            with self.subTest(text=text), self.assertRaises(LapsError) as caught:
                parse_laps(text)
            self.assertEqual(str(caught.exception), message)

    def test_tyre_file(self):
        self.assertEqual(parse_laps("driver,lap,ms,tyre\n"), [])
        laps = parse_laps("driver,lap,ms,tyre\nVega,1,70000,H\nVega,2,70500,M\n")
        self.assertEqual([lap.tyre for lap in laps], ["H", "M"])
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
            "driver,lap,ms\nVega,1,70000,S\n": "line 2: expected driver,lap,ms",
            "driver,lap,ms,tyre\nVega,1,70000\n": "line 2: expected driver,lap,ms,tyre",
            "driver,lap,ms,tyre\nVega,1,70000,S,x\n": "line 2: expected driver,lap,ms,tyre",
            "driver,lap,ms,tyre\nVega,1,70000,S\n\n": "line 3: expected driver,lap,ms,tyre",
            "driver,lap,ms,tyre\nVega,1,70000,X\n": "line 2: bad tyre",
            "driver,lap,ms,tyre\nVega,1,70000,s\n": "line 2: bad tyre",
            "driver,lap,ms,tyre\nVega,1,70000,\n": "line 2: bad tyre",
            "driver,lap,ms,tyre\nVe ga,1,70000,X\n": "line 2: bad driver",
            "driver,lap,ms,tyre\nVega,2,70000,S\nVega,2,70000,S\n": "line 3: lap out of order",
            "driver,lap,ms,\nVega,1,70000,S\n": "line 1: expected driver,lap,ms",
            "driver,lap,ms,tyres\nVega,1,70000,S\n": "line 1: expected driver,lap,ms",
            "driver,lap,ms,tyre\r\n": "line 1: expected driver,lap,ms",
        }
        for text, message in cases.items():
            with self.subTest(text=text), self.assertRaises(LapsError) as caught:
                parse_laps(text)
            self.assertEqual(str(caught.exception), message)


if __name__ == "__main__":
    unittest.main()
