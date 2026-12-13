import tempfile
import unittest
from pathlib import Path

from laps.cli import USAGE, run
from laps.model import LapsError
from laps.parse import parse_laps
from laps.stats import median
from laps.timefmt import clock, gap

FIXTURE = str(Path(__file__).resolve().parent.parent / "fixtures" / "laps.csv")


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
            run(["table", "--min-laps", "000000001", FIXTURE]), run(["table", FIXTURE])
        )
        self.assertEqual(
            run(["table", "--min-laps", "4", FIXTURE]),
            "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP",
        )

    def test_min_laps_filters_and_changes_leader(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = str(Path(tmp) / "x.csv")
            Path(path).write_text(
                "car,lap,ms\n"
                "Ace,1,60000\nBob,1,70000\nBob,2,71000\n"
                "Cy,1,65000\nCy,2,66000\nCy,3,67000\nCy,4,68000\n",
                encoding="utf-8",
            )
            self.assertEqual(
                run(["summary", "--min-laps", "2", path]),
                '{"file":"x.csv","results":['
                '{"driver":"Cy","laps":4,"best_ms":65000,"mean_ms":66500,"median_ms":66500,"tyres":[]},'
                '{"driver":"Bob","laps":2,"best_ms":70000,"mean_ms":70500,"median_ms":70500,"tyres":[]}]}',
            )
            self.assertEqual(
                run(["table", "--min-laps", "3", path]).splitlines()[1],
                "  1 Cy              4 1:05.000 1:06.500 1:06.500        -",
            )
            self.assertEqual(
                run(["summary", "--min-laps", "5", path]),
                '{"file":"x.csv","results":[]}',
            )

    def test_min_laps_invalid(self):
        for value in ["0", "000", "-1", "+1", "1.5", "x", "", "1234567890", " 1", "١"]:
            with self.subTest(value=value), self.assertRaises(LapsError) as caught:
                run(["table", "--min-laps", value, FIXTURE])
            self.assertEqual(str(caught.exception), USAGE)
        for argv in (
            ["table", "--min-laps"],
            ["table", "--min-laps", "2"],
            ["summary", "--min-laps", "2", "--min-laps", "2", FIXTURE],
            ["summary", FIXTURE, "--min-laps", "2"],
            ["driver", "--min-laps", "2", FIXTURE, "Vega"],
        ):
            with self.subTest(argv=argv), self.assertRaises(LapsError) as caught:
                run(argv)
            self.assertEqual(str(caught.exception), USAGE)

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
        for argv in ([], ["summary"], ["table", "a", "b"], ["lap", FIXTURE]):
            with self.subTest(argv=argv), self.assertRaises(LapsError) as caught:
                run(argv)
            self.assertEqual(str(caught.exception), USAGE)

    def test_unreadable_file(self):
        with self.assertRaisesRegex(LapsError, "^cannot read missing.csv$"):
            run(["summary", "missing.csv"])


class FormatTest(unittest.TestCase):
    def test_clock_pads_seconds(self):
        self.assertEqual(clock(65_123), "1:05.123")
        self.assertEqual(clock(60_000), "1:00.000")
        self.assertEqual(clock(71_425), "1:11.425")
        self.assertEqual(clock(5), "0:00.005")
        self.assertEqual(clock(86_400_000), "1440:00.000")

    def test_gap(self):
        self.assertEqual(gap(675), "+0.675")
        self.assertEqual(gap(12_005), "+12.005")


class RegressionTest(unittest.TestCase):
    def run_text(self, argv_head, text):
        with tempfile.TemporaryDirectory() as tmp:
            path = str(Path(tmp) / "r.csv")
            Path(path).write_text(text, encoding="utf-8")
            return run([*argv_head, path])

    def test_table_gap_is_from_leader_on_every_row(self):
        out = self.run_text(
            ["table"],
            "car,lap,ms\nA,1,71425\nB,1,71900\nC,1,72100\nD,1,75000\n",
        )
        gaps = [line.split()[-1] for line in out.splitlines()[1:]]
        self.assertEqual(gaps, ["-", "+0.475", "+0.675", "+3.575"])

    def test_times_with_small_seconds_in_every_command(self):
        text = "car,lap,ms\nA,1,65123\nA,2,61000\n"
        table_out = self.run_text(["table"], text)
        self.assertIn("1:01.000", table_out)
        self.assertIn("1:03.061", table_out)  # mean, and median
        self.assertEqual(table_out.splitlines()[1].count("1:03.061"), 2)
        with tempfile.TemporaryDirectory() as tmp:
            path = str(Path(tmp) / "r.csv")
            Path(path).write_text(text, encoding="utf-8")
            driver_out = run(["driver", path, "A"])
        self.assertEqual(
            driver_out.splitlines(),
            ["A: 2 laps, best 1:01.000 on lap 2", "  1 1:05.123 +4.123", "  2 1:01.000 best"],
        )


class MedianTest(unittest.TestCase):
    def test_median(self):
        self.assertEqual(median([5]), 5)
        self.assertEqual(median([9, 1, 5]), 5)
        self.assertEqual(median([4, 1]), 2)
        self.assertEqual(median([10, 1, 4, 7]), 5)
        self.assertEqual(median([3, 3, 4, 100]), 3)


class ParseTest(unittest.TestCase):
    def test_header_only(self):
        self.assertEqual(parse_laps("car,lap,ms\n"), [])

    def test_invalid_input(self):
        cases = {
            "": "line 1: expected driver,lap,ms",
            "car,lap\nVega,1,2\n": "line 1: expected driver,lap,ms",
            "car,lap,ms\nVega,1\n": "line 2: expected driver,lap,ms",
            "car,lap,ms\nVega,1,70000\n\n": "line 3: expected driver,lap,ms",
            "car,lap,ms\nVe ga,1,70000\n": "line 2: bad driver",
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


TYRE_FIXTURE = str(Path(__file__).resolve().parent.parent / "fixtures" / "tyres.csv")


class TyreTest(unittest.TestCase):
    def test_tyres_command(self):
        self.assertEqual(
            run(["tyres", TYRE_FIXTURE]),
            "Vega S 2 1:11.425 1:11.662\n"
            "Vega M 1 1:13.200 1:13.200\n"
            "Vega H 1 1:12.120 1:12.120\n"
            "Comet S 2 1:12.460 1:12.735\n"
            "Comet M 1 1:12.190 1:12.190",
        )

    def test_tyres_command_without_tyres(self):
        self.assertEqual(run(["tyres", FIXTURE]), "")

    def test_tyres_command_usage(self):
        for argv in (["tyres"], ["tyres", "--min-laps", "2", TYRE_FIXTURE]):
            with self.subTest(argv=argv), self.assertRaises(LapsError) as caught:
                run(argv)
            self.assertEqual(str(caught.exception), USAGE)

    def test_usage_message(self):
        self.assertEqual(
            USAGE,
            "usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE "
            "| laps driver FILE DRIVER | laps tyres FILE",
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

    def test_summary_tyres_in_order_smh(self):
        text = "car,lap,ms,tyre\nA,1,70000,H\nA,2,71000,S\n"
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "t.csv"
            path.write_text(text, encoding="utf-8")
            self.assertIn('"tyres":["S","H"]', run(["summary", str(path)]))

    def test_driver_with_tyres(self):
        self.assertEqual(
            run(["driver", TYRE_FIXTURE, "Vega"]),
            "Vega: 4 laps, best 1:11.425 on lap 2\n"
            "  1 1:13.200 +1.775 M\n"
            "  2 1:11.425 best S\n"
            "  3 1:12.120 +0.695 H\n"
            "  4 1:11.900 +0.475 S",
        )

    def test_table_unchanged_with_tyres(self):
        self.assertEqual(
            run(["table", TYRE_FIXTURE]).splitlines()[0],
            "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP",
        )

    def test_parse_tyres(self):
        laps = parse_laps("car,lap,ms,tyre\nA,1,70000,S\n")
        self.assertEqual(laps[0].tyre, "S")
        self.assertEqual(parse_laps("car,lap,ms,tyre\n"), [])
        self.assertIsNone(parse_laps("car,lap,ms\nA,1,70000\n")[0].tyre)

    def test_tyre_errors(self):
        head = "car,lap,ms,tyre\n"
        cases = {
            head + "A,1,70000\n": "line 2: expected driver,lap,ms,tyre",
            head + "A,1,70000,S,x\n": "line 2: expected driver,lap,ms,tyre",
            head + "A,1,70000,S\nA,2,7\n": "line 3: expected driver,lap,ms,tyre",
            head + "A,1,70000,\n": "line 2: bad tyre",
            head + "A,1,70000,X\n": "line 2: bad tyre",
            head + "A,1,70000,s\n": "line 2: bad tyre",
            head + "A,1,70000,SM\n": "line 2: bad tyre",
            head + "A,1,70000,S\n\n": "line 3: expected driver,lap,ms,tyre",
            "car,lap,ms\nA,1,70000,S\n": "line 2: expected driver,lap,ms",
            "car,lap,ms,tyre,x\n": "line 1: expected driver,lap,ms",
            "car,lap,tyre\n": "line 1: expected driver,lap,ms",
            "car,lap,ms,\n": "line 1: expected driver,lap,ms",
            head + "A,x,70000,S\n": "line 2: bad lap",
            head + "A,1,x,S\n": "line 2: bad time",
        }
        for text, message in cases.items():
            with self.subTest(text=text), self.assertRaises(LapsError) as caught:
                parse_laps(text)
            self.assertEqual(str(caught.exception), message)


class DriverRenameTest(unittest.TestCase):
    def write(self, tmp, text):
        path = Path(tmp) / "d.csv"
        path.write_text(text, encoding="utf-8")
        return str(path)

    def test_car_is_an_alias_of_driver(self):
        for fixture, name in ((FIXTURE, "Vega"), (TYRE_FIXTURE, "Comet")):
            with self.subTest(fixture=fixture):
                self.assertEqual(
                    run(["car", fixture, name]), run(["driver", fixture, name])
                )
        with self.assertRaisesRegex(LapsError, "^no such driver: Zed$"):
            run(["car", FIXTURE, "Zed"])

    def test_driver_command_usage(self):
        for argv in (["driver", FIXTURE], ["car", FIXTURE], ["driver", "a", "b", "c"]):
            with self.subTest(argv=argv), self.assertRaises(LapsError) as caught:
                run(argv)
            self.assertEqual(str(caught.exception), USAGE)

    def test_usage_message(self):
        self.assertEqual(
            USAGE,
            "usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE "
            "| laps driver FILE DRIVER | laps tyres FILE",
        )

    def test_driver_headers_are_accepted(self):
        body = "Vega,1,73200\nVega,2,71425\n"
        commands = (["summary"], ["table"], ["tyres"], ["driver", "{}", "Vega"])
        outputs = {}
        with tempfile.TemporaryDirectory() as tmp:
            for header in ("driver,lap,ms\n", "car,lap,ms\n"):
                path = self.write(tmp, header + body)
                for command in commands:
                    if command[0] == "driver":
                        argv = ["driver", path, "Vega"]
                    else:
                        argv = [*command, path]
                    outputs.setdefault(tuple(command), []).append(run(argv))
        for command, (new, old) in outputs.items():
            with self.subTest(command=command):
                self.assertEqual(new, old)
        self.assertIn('"driver":"Vega"', outputs[("summary",)][0])
        self.assertNotIn('"car"', outputs[("summary",)][0])
        self.assertIn("POS DRIVER ", outputs[("table",)][0])

    def test_driver_tyre_headers_are_accepted(self):
        with tempfile.TemporaryDirectory() as tmp:
            new = self.write(tmp, "driver,lap,ms,tyre\nVega,1,73200,M\nVega,2,71425,S\n")
            self.assertEqual(
                run(["driver", new, "Vega"]),
                "Vega: 2 laps, best 1:11.425 on lap 2\n  1 1:13.200 +1.775 M\n  2 1:11.425 best S",
            )
            self.assertEqual(
                run(["tyres", new]),
                "Vega S 1 1:11.425 1:11.425\nVega M 1 1:13.200 1:13.200",
            )

    def test_table_header_column_width(self):
        self.assertEqual(
            run(["table", FIXTURE]).splitlines()[0],
            "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP",
        )

    def test_parse_messages(self):
        cases = {
            "": "line 1: expected driver,lap,ms",
            "driver,lap\nVega,1,2\n": "line 1: expected driver,lap,ms",
            "Driver,lap,ms\n": "line 1: expected driver,lap,ms",
            "driver,lap,ms,tyre,x\n": "line 1: expected driver,lap,ms",
            "driver,lap,ms\nVega,1\n": "line 2: expected driver,lap,ms",
            "car,lap,ms\nVega,1\n": "line 2: expected driver,lap,ms",
            "driver,lap,ms\nVega,1,2,S\n": "line 2: expected driver,lap,ms",
            "driver,lap,ms,tyre\nVega,1,2\n": "line 2: expected driver,lap,ms,tyre",
            "car,lap,ms,tyre\nVega,1,2\n": "line 2: expected driver,lap,ms,tyre",
            "driver,lap,ms\nVe ga,1,70000\n": "line 2: bad driver",
            "car,lap,ms,tyre\nVe ga,1,70000,S\n": "line 2: bad driver",
            "driver,lap,ms,tyre\nVega,1,70000,X\n": "line 2: bad tyre",
        }
        for text, message in cases.items():
            with self.subTest(text=text), self.assertRaises(LapsError) as caught:
                parse_laps(text)
            self.assertEqual(str(caught.exception), message)

    def test_parse_driver_headers(self):
        self.assertEqual(parse_laps("driver,lap,ms\n"), [])
        self.assertEqual(parse_laps("driver,lap,ms,tyre\n"), [])
        laps = parse_laps("driver,lap,ms,tyre\nA,1,70000,H\n")
        self.assertEqual((laps[0].driver, laps[0].tyre), ("A", "H"))
        self.assertIsNone(parse_laps("driver,lap,ms\nA,1,70000\n")[0].tyre)


if __name__ == "__main__":
    unittest.main()
