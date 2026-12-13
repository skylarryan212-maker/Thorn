import tempfile
import unittest
from pathlib import Path

from laps.cli import USAGE, run
from laps.model import LapsError
from laps.parse import parse_laps
from laps.stats import median
from laps.timefmt import clock, gap

FIXTURES = Path(__file__).resolve().parent.parent / "fixtures"
FIXTURE = str(FIXTURES / "laps.csv")
TYRE_FIXTURE = str(FIXTURES / "laps_tyres.csv")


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
            run(["table", "--min-laps", "3", FIXTURE]),
            run(["table", FIXTURE]),
        )

    def test_min_laps_filters(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "race.csv"
            path.write_text(
                "driver,lap,ms\nA,1,60000\nB,1,70000\nB,2,71000\nC,1,72000\nC,2,73000\n"
                "C,3,74000\nC,4,75000\n",
                encoding="utf-8",
            )
            self.assertEqual(
                run(["summary", "--min-laps", "2", str(path)]),
                '{"file":"race.csv","results":['
                '{"driver":"B","laps":2,"best_ms":70000,"mean_ms":70500,"median_ms":70500,"tyres":[]},'
                '{"driver":"C","laps":4,"best_ms":72000,"mean_ms":73500,"median_ms":73500,"tyres":[]}]}',
            )
            self.assertEqual(
                run(["table", "--min-laps", "4", str(path)]),
                "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP\n"
                "  1 C               4 1:12.000 1:13.500 1:13.500        -",
            )
            self.assertEqual(
                run(["table", "--min-laps", "5", str(path)]),
                "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP",
            )

    def test_table_gap_is_from_leader(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "race.csv"
            path.write_text(
                "driver,lap,ms\nA,1,60000\nB,1,61000\nC,1,63000\n", encoding="utf-8"
            )
            self.assertEqual(
                run(["table", str(path)]).splitlines()[3],
                "  3 C               1 1:03.000 1:03.000 1:03.000   +3.000",
            )

    def test_min_laps_bad_value(self):
        for value in ("0", "000", "-1", "x", "", "1.5", "1234567890", " 1", "١"):
            for command in ("summary", "table"):
                with self.subTest(command=command, value=value):
                    with self.assertRaises(LapsError) as caught:
                        run([command, "--min-laps", value, FIXTURE])
                    self.assertEqual(str(caught.exception), USAGE)

    def test_min_laps_accepted_values(self):
        self.assertEqual(
            run(["table", "--min-laps", "000000001", FIXTURE]), run(["table", FIXTURE])
        )
        self.assertEqual(
            run(["summary", "--min-laps", "999999999", FIXTURE]),
            '{"file":"laps.csv","results":[]}',
        )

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
            ["summary", "--min-laps"],
            ["table", "--min-laps", "3"],
            ["table", FIXTURE, "--min-laps", "3"],
            ["driver", "--min-laps", "3", FIXTURE, "Vega"],
            ["table", "--min-laps", "1", "--min-laps", "1", FIXTURE],
            ["tyres"],
            ["tyres", FIXTURE, FIXTURE],
            ["tyres", "--min-laps", "2", FIXTURE],
        ):
            with self.subTest(argv=argv), self.assertRaises(LapsError) as caught:
                run(argv)
            self.assertEqual(str(caught.exception), USAGE)

    def test_usage_text(self):
        self.assertEqual(
            USAGE,
            "usage: laps summary [--min-laps N] FILE | laps table [--min-laps N] FILE "
            "| laps driver FILE DRIVER | laps tyres FILE",
        )

    def test_unreadable_file(self):
        with self.assertRaisesRegex(LapsError, "^cannot read missing.csv$"):
            run(["summary", "missing.csv"])


class CarAliasTest(unittest.TestCase):
    """The old `car` names still work as input and as a command alias."""

    def test_car_command_is_an_alias_of_driver(self):
        for path, driver in ((FIXTURE, "Vega"), (TYRE_FIXTURE, "Comet")):
            with self.subTest(path=path):
                self.assertEqual(
                    run(["car", path, driver]), run(["driver", path, driver])
                )

    def test_car_alias_reports_unknown_driver(self):
        with self.assertRaisesRegex(LapsError, "^no such driver: Zed$"):
            run(["car", FIXTURE, "Zed"])

    def test_car_alias_wrong_arguments_are_a_usage_error(self):
        for argv in (["car"], ["car", FIXTURE], ["car", FIXTURE, "Vega", "x"]):
            with self.subTest(argv=argv), self.assertRaises(LapsError) as caught:
                run(argv)
            self.assertEqual(str(caught.exception), USAGE)

    def test_old_fixtures_still_use_car_headers(self):
        for path, header in ((FIXTURE, "car,lap,ms"), (TYRE_FIXTURE, "car,lap,ms,tyre")):
            with open(path, encoding="utf-8") as f:
                self.assertEqual(f.readline().rstrip("\n"), header)

    def test_both_headers_give_the_same_results(self):
        body = "Vega,1,73200,M\nComet,1,73010,S\nVega,2,71425,S\n"
        with tempfile.TemporaryDirectory() as tmp:
            outputs = []
            for name in ("car", "driver"):
                path = Path(tmp) / f"{name}.csv"
                path.write_text(f"{name},lap,ms,tyre\n{body}", encoding="utf-8")
                outputs.append(
                    [run([c, str(path)]).replace(f"{name}.csv", "x.csv") for c in ("summary", "table", "tyres")]
                )
            self.assertEqual(outputs[0], outputs[1])

    def test_old_headers_parse(self):
        self.assertEqual(parse_laps("car,lap,ms\nVega,1,70000\n")[0].driver, "Vega")
        self.assertEqual(parse_laps("car,lap,ms,tyre\nVega,1,70000,H\n")[0].tyre, "H")
        self.assertEqual(parse_laps("driver,lap,ms\nVega,1,70000\n")[0].driver, "Vega")

    def test_errors_quote_the_new_header_for_old_headers_too(self):
        cases = {
            "car,lap,ms\nVega,1\n": "line 2: expected driver,lap,ms",
            "car,lap,ms,tyre\nVega,1,70000\n": "line 2: expected driver,lap,ms,tyre",
            "car,lap,ms\nV a,1,70000\n": "line 2: bad driver",
            "car,lap\nVega,1\n": "line 1: expected driver,lap,ms",
            "car,lap,ms,tyres\n": "line 1: expected driver,lap,ms",
            "Car,lap,ms\n": "line 1: expected driver,lap,ms",
            "driver,lap,ms,tyre,x\n": "line 1: expected driver,lap,ms",
            "driver,lap,ms\nVega,1,70000,S\n": "line 2: expected driver,lap,ms",
        }
        for text, message in cases.items():
            with self.subTest(text=text), self.assertRaises(LapsError) as caught:
                parse_laps(text)
            self.assertEqual(str(caught.exception), message)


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

    def test_tyres_without_tyre_information_is_empty(self):
        self.assertEqual(run(["tyres", FIXTURE]), "")

    def test_tyres_orders_drivers_like_summary_and_tyres_s_m_h(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "r.csv"
            path.write_text(
                "driver,lap,ms,tyre\nB,1,70000,H\nB,2,80000,S\nB,3,90000,H\nA,1,75000,M\n",
                encoding="utf-8",
            )
            self.assertEqual(
                run(["tyres", str(path)]),
                "B S 1 1:20.000 1:20.000\n"
                "B H 2 1:10.000 1:20.000\n"
                "A M 1 1:15.000 1:15.000",
            )

    def test_tyres_ignores_min_laps_and_does_not_accept_it(self):
        with self.assertRaises(LapsError):
            run(["tyres", "--min-laps", "1", TYRE_FIXTURE])

    def test_summary_tyres(self):
        self.assertEqual(
            run(["summary", TYRE_FIXTURE]),
            '{"file":"laps_tyres.csv","results":['
            '{"driver":"Vega","laps":4,"best_ms":71425,"mean_ms":72161,"median_ms":72010,'
            '"tyres":["S","M","H"]},'
            '{"driver":"Comet","laps":3,"best_ms":72190,"mean_ms":72553,"median_ms":72460,'
            '"tyres":["S","M"]}]}',
        )

    def test_driver_shows_tyres(self):
        self.assertEqual(
            run(["driver", TYRE_FIXTURE, "Vega"]),
            "Vega: 4 laps, best 1:11.425 on lap 2\n"
            "  1 1:13.200 +1.775 M\n"
            "  2 1:11.425 best S\n"
            "  3 1:12.120 +0.695 H\n"
            "  4 1:11.900 +0.475 S",
        )

    def test_table_unchanged_by_tyres(self):
        self.assertEqual(
            run(["table", TYRE_FIXTURE]).splitlines()[0],
            "POS DRIVER       LAPS     BEST     MEAN   MEDIAN      GAP",
        )


class RegressionTest(unittest.TestCase):
    def write(self, tmp, text):
        path = Path(tmp) / "race.csv"
        path.write_text(text, encoding="utf-8")
        return str(path)

    def test_table_gaps_are_from_leader_not_previous_row(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = self.write(
                tmp, "driver,lap,ms\nA,1,71425\nB,1,71900\nC,1,72100\nD,1,72100\n"
            )
            gaps = [line[-8:] for line in run(["table", path]).splitlines()[1:]]
            self.assertEqual(gaps, ["       -", "  +0.475", "  +0.675", "  +0.675"])

    def test_table_gap_after_min_laps_filter_uses_remaining_leader(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = self.write(
                tmp,
                "driver,lap,ms\nA,1,60000\nB,1,70000\nB,2,70000\nC,1,71000\nC,2,71000\n"
                "D,1,72500\nD,2,72500\n",
            )
            lines = run(["table", "--min-laps", "2", path]).splitlines()[1:]
            self.assertEqual(
                [line[-8:] for line in lines], ["       -", "  +1.000", "  +2.500"]
            )

    def test_seconds_below_ten_are_zero_padded(self):
        self.assertEqual(clock(65_123), "1:05.123")
        self.assertEqual(clock(60_000), "1:00.000")
        self.assertEqual(clock(69_999), "1:09.999")
        self.assertEqual(clock(70_000), "1:10.000")
        self.assertEqual(clock(5_007), "0:05.007")
        self.assertEqual(clock(86_400_000), "1440:00.000")

    def test_gap_format(self):
        self.assertEqual(gap(0), "+0.000")
        self.assertEqual(gap(675), "+0.675")
        self.assertEqual(gap(65_123), "+65.123")

    def test_table_pads_seconds(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = self.write(tmp, "driver,lap,ms\nA,1,65123\nA,2,65123\n")
            self.assertEqual(
                run(["table", path]).splitlines()[1],
                "  1 A               2 1:05.123 1:05.123 1:05.123        -",
            )

    def test_driver_report_pads_seconds(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = self.write(tmp, "driver,lap,ms\nA,1,65123\nA,2,66000\n")
            self.assertEqual(
                run(["driver", path, "A"]),
                "A: 2 laps, best 1:05.123 on lap 1\n"
                "  1 1:05.123 best\n"
                "  2 1:06.000 +0.877",
            )


class MedianTest(unittest.TestCase):
    def test_median(self):
        self.assertEqual(median([5]), 5)
        self.assertEqual(median([9, 1, 5]), 5)
        self.assertEqual(median([4, 1, 3, 2]), 2)
        self.assertEqual(median([1, 2]), 1)
        self.assertEqual(median([72460, 72190, 73010, 73200]), 72735)


class ParseTest(unittest.TestCase):
    def test_header_only(self):
        self.assertEqual(parse_laps("driver,lap,ms\n"), [])

    def test_tyre_file(self):
        laps = parse_laps("driver,lap,ms,tyre\nVega,1,70000,S\nVega,2,71000,H\n")
        self.assertEqual([lap.tyre for lap in laps], ["S", "H"])
        self.assertEqual(parse_laps("driver,lap,ms,tyre\n"), [])

    def test_file_without_tyres_has_no_tyre(self):
        self.assertEqual(parse_laps("driver,lap,ms\nVega,1,70000\n")[0].tyre, None)

    def test_invalid_tyre_input(self):
        cases = {
            "driver,lap,ms,tyre\nVega,1,70000\n": "line 2: expected driver,lap,ms,tyre",
            "driver,lap,ms,tyre\nVega,1,70000,S,x\n": "line 2: expected driver,lap,ms,tyre",
            "driver,lap,ms,tyre\nVega,1,70000,S\n\n": "line 3: expected driver,lap,ms,tyre",
            "driver,lap,ms,tyre\nVega,1,70000,X\n": "line 2: bad tyre",
            "driver,lap,ms,tyre\nVega,1,70000,s\n": "line 2: bad tyre",
            "driver,lap,ms,tyre\nVega,1,70000,\n": "line 2: bad tyre",
            "driver,lap,ms,tyre\nVega,1,70000,SM\n": "line 2: bad tyre",
            "driver,lap,ms,tyre\nV a,1,70000,S\n": "line 2: bad driver",
            "driver,lap,ms,tyre\nVega,2,70000,S\nVega,1,70000,S\n": "line 3: lap out of order",
            "driver,lap,ms\nVega,1,70000,S\n": "line 2: expected driver,lap,ms",
            "driver,lap,ms,tyres\nVega,1,70000,S\n": "line 1: expected driver,lap,ms",
            "driver,lap,ms,\nVega,1,70000,S\n": "line 1: expected driver,lap,ms",
        }
        for text, message in cases.items():
            with self.subTest(text=text), self.assertRaises(LapsError) as caught:
                parse_laps(text)
            self.assertEqual(str(caught.exception), message)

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
