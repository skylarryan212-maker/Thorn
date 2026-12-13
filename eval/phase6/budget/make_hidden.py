"""Build the hidden acceptance suites for the budget project from the Python references.

Each case runs `python -m budget ARGS` from ref/python/mK in a fresh directory holding the case's
input files. An error case must exit 1, print nothing on stdout and print the stated message on
stderr. Writes hidden/mK.json.

Usage: python make_hidden.py
"""
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent

FILES = {
    "budget.txt": (HERE / "starter" / "python" / "fixtures" / "budget.txt").read_text(encoding="utf-8"),
    "limits.txt": "# monthly limits\nfood 200.00\ntransport 30.00\nrent 950.00\nfun 50.00\n",
    "extra.txt": "2026-03-20 -40.00 fun\n2026-03-28 -25.10 food\n2026-04-02 -80.00 fun cinema\n",
    "com.txt": "# header comment\n\n   2026-01-05 -10.00 food   lunch with   notes\n#2026-01-06 -99.00 ignored\n"
               "2026-01-06 +100.00 gift\n    \n2026-01-31 -0.01 fees\n",
    "neg.txt": "2026-02-01 +10.00 pay\n2026-02-02 -25.50 food\n",
    "big.txt": "2026-05-01 +9999999.99 lottery\n2026-05-02 +9999999.99 lottery\n2026-05-03 -1234567.89 house\n",
    "tie.txt": "2028-02-29 -20.00 zoo\n2028-02-29 -20.00 art\n2028-02-29 -5.00 bus\n2028-02-29 +5.00 bus\n",
    "order.txt": "2026-03-01 -1.00 a\n2026-03-01 -2.00 b\n2026-03-02 -3.00 c\n2026-03-01 -4.00 d\n",
    "early.txt": "2026-03-01 -5.00 food\n2026-03-31 -7.50 food\n",
    "e_fields.txt": "2026-03-01 -1.00\n",
    "e_twofields.txt": "20260301 -1.00\n",
    "e_date1.txt": "2027-02-29 -1.00 a\n",
    "e_date2.txt": "# c\n2026-04-31 -1.00 a\n",
    "e_date3.txt": "1999-12-31 -1.00 a\n",
    "e_date4.txt": "2026-3-01 -1.00 a\n",
    "e_amt1.txt": "2026-03-01 0.00 a\n",
    "e_amt2.txt": "2026-03-01 5 a\n",
    "e_amt3.txt": "2026-03-01 12345678.00 a\n",
    "e_amt4.txt": "2026-03-01 +-1.00 a\n",
    "e_amt5.txt": "2026-03-01 -1.5 a\n",
    "e_cat1.txt": "2026-03-01 -1.00 Food\n",
    "e_cat2.txt": "2026-03-01 -1.00 abcdefghijklmnopqrstu\n",
    "e_first.txt": "2026-03-01 -1.00 a\n2026-02-30 xx a\n2026-03-02 -1.00 B\n",
    "spend.txt": "2026-06-01 -120.00 food\n2026-06-02 -70.00 fun\n2026-06-03 -45.00 books\n"
                 "2026-06-05 +100.00 food refund\n2026-07-01 -500.00 rent\n",
    "lim2.txt": "food 100.00\nfun 50.00\nbooks 25.00\nrent 900.00\n",
    "lim_e1.txt": "food 100.00 extra\n",
    "lim_e2.txt": "# c\n\nFood 100.00\n",
    "lim_e3.txt": "food -100.00\n",
    "lim_e4.txt": "food 0.00\n",
    "lim_e5.txt": "food 10.00\nfun 5.00\nfood 20.00\n",
    "lim_e6.txt": "food 10\n",
}

USAGE = {
    1: "usage: budget summary FILE | budget month FILE YYYY-MM",
    2: "usage: budget summary FILE | budget month FILE YYYY-MM | budget check FILE LIMITS YYYY-MM",
    3: "usage: budget summary FILE... | budget month YYYY-MM FILE... | budget check LIMITS YYYY-MM FILE...",
}

# (id, args, expected error message or None)
CASES = {
    1: [
        ("summary", "summary budget.txt", None),
        ("month", "month budget.txt 2026-03", None),
        ("month-april", "month budget.txt 2026-04", None),
        ("month-empty", "month budget.txt 2026-05", None),
        ("comments-notes", "summary com.txt", None),
        ("comments-month", "month com.txt 2026-01", None),
        ("negative-balance", "summary neg.txt", None),
        ("big-amounts", "month big.txt 2026-05", None),
        ("big-summary", "summary big.txt", None),
        ("ties-leap-zero", "month tie.txt 2028-02", None),
        ("same-date", "summary early.txt", None),
        ("fields", "summary e_fields.txt", "line 1: expected DATE AMOUNT CATEGORY"),
        ("fields-first", "summary e_twofields.txt", "line 1: expected DATE AMOUNT CATEGORY"),
        ("date-not-leap", "summary e_date1.txt", "line 1: bad date"),
        ("date-april-31", "summary e_date2.txt", "line 2: bad date"),
        ("date-year", "summary e_date3.txt", "line 1: bad date"),
        ("date-format", "summary e_date4.txt", "line 1: bad date"),
        ("amount-zero", "summary e_amt1.txt", "line 1: bad amount"),
        ("amount-no-point", "summary e_amt2.txt", "line 1: bad amount"),
        ("amount-8-digits", "summary e_amt3.txt", "line 1: bad amount"),
        ("amount-two-signs", "summary e_amt4.txt", "line 1: bad amount"),
        ("amount-one-decimal", "month e_amt5.txt 2026-03", "line 1: bad amount"),
        ("category-upper", "summary e_cat1.txt", "line 1: bad category"),
        ("category-long", "summary e_cat2.txt", "line 1: bad category"),
        ("first-bad-line", "summary e_first.txt", "line 2: bad date"),
        ("order", "summary order.txt", "line 4: out of date order"),
        ("usage-none", "", USAGE[1]),
        ("usage-command", "total budget.txt", USAGE[1]),
        ("usage-month-13", "month budget.txt 2026-13", USAGE[1]),
        ("usage-month-format", "month budget.txt 2026-3", USAGE[1]),
        ("usage-month-year", "month budget.txt 2100-01", USAGE[1]),
        ("usage-month-missing", "month budget.txt", USAGE[1]),
        ("usage-extra", "summary budget.txt budget.txt", USAGE[1]),
        ("unreadable", "summary nope.txt", "cannot read nope.txt"),
    ],
    2: [
        ("check-over", "check budget.txt limits.txt 2026-03", None),
        ("check-within", "check budget.txt limits.txt 2026-04", None),
        ("check-ties-income", "check spend.txt lim2.txt 2026-06", None),
        ("check-other-month", "check spend.txt lim2.txt 2026-07", None),
        ("check-no-entries", "check spend.txt lim2.txt 2026-01", None),
        ("limits-fields", "check budget.txt lim_e1.txt 2026-03", "limits line 1: expected CATEGORY AMOUNT"),
        ("limits-category", "check budget.txt lim_e2.txt 2026-03", "limits line 3: bad category"),
        ("limits-signed", "check budget.txt lim_e3.txt 2026-03", "limits line 1: bad amount"),
        ("limits-zero", "check budget.txt lim_e4.txt 2026-03", "limits line 1: bad amount"),
        ("limits-duplicate", "check budget.txt lim_e5.txt 2026-03", "limits line 3: duplicate category"),
        ("limits-no-point", "check budget.txt lim_e6.txt 2026-03", "limits line 1: bad amount"),
        ("file-error-first", "check e_date1.txt lim_e1.txt 2026-03", "line 1: bad date"),
        ("limits-unreadable", "check budget.txt nope.txt 2026-03", "cannot read nope.txt"),
        ("usage-month", "check budget.txt limits.txt 2026-13", USAGE[2]),
        ("usage-missing", "check budget.txt limits.txt", USAGE[2]),
        ("summary", "summary budget.txt", None),
        ("month", "month budget.txt 2026-03", None),
        ("order", "summary order.txt", "line 4: out of date order"),
    ],
    3: [
        ("summary-two", "summary budget.txt extra.txt", None),
        ("month-two", "month 2026-03 budget.txt extra.txt", None),
        ("month-two-april", "month 2026-04 extra.txt budget.txt", None),
        ("check-two", "check limits.txt 2026-04 budget.txt extra.txt", None),
        ("check-swapped", "check limits.txt 2026-03 extra.txt budget.txt", None),
        ("interleave", "summary budget.txt early.txt", None),
        ("same-file-twice", "summary budget.txt budget.txt", None),
        ("one-file", "month 2026-03 budget.txt", None),
        ("order-names-file", "summary budget.txt order.txt", "order.txt line 4: out of date order"),
        ("second-file-error", "summary budget.txt e_date2.txt", "e_date2.txt line 2: bad date"),
        ("limits-error-path", "check lim_e5.txt 2026-03 budget.txt", "lim_e5.txt line 3: duplicate category"),
        ("limits-error-first", "check lim_e1.txt 2026-03 e_date1.txt", "lim_e1.txt line 1: expected CATEGORY AMOUNT"),
        ("unreadable-second", "summary budget.txt nope.txt", "cannot read nope.txt"),
        ("usage-summary-none", "summary", USAGE[3]),
        ("usage-month-none", "month 2026-03", USAGE[3]),
        ("usage-old-order", "month budget.txt 2026-03", USAGE[3]),
        ("usage-check-none", "check limits.txt 2026-03", USAGE[3]),
        ("usage-check-order", "check limits.txt budget.txt 2026-03", USAGE[3]),
        ("comments", "summary com.txt", None),
        ("big", "month 2026-05 big.txt", None),
        ("ties", "check lim2.txt 2026-06 spend.txt", None),
    ],
}


def run_reference(milestone: int, args: list[str], workdir: Path) -> subprocess.CompletedProcess:
    env = dict(os.environ, PYTHONPATH=str(HERE / "ref" / "python" / f"m{milestone}"))
    return subprocess.run([sys.executable, "-m", "budget", *args], cwd=workdir, env=env,
                          capture_output=True, text=True, encoding="utf-8")


def main() -> None:
    out_dir = HERE / "hidden"
    out_dir.mkdir(exist_ok=True)
    for milestone, cases in CASES.items():
        suite = []
        for case_id, arg_text, error in cases:
            args = arg_text.split()
            files = {name: FILES[name] for name in args if name in FILES}
            with tempfile.TemporaryDirectory() as tmp:
                for name, text in files.items():
                    Path(tmp, name).write_text(text, encoding="utf-8", newline="\n")
                done = run_reference(milestone, args, Path(tmp))
            stdout = done.stdout.replace("\r\n", "\n")
            if error is None:
                assert done.returncode == 0, (milestone, case_id, done.stderr)
            else:
                assert done.returncode == 1 and not stdout.strip(), (milestone, case_id, stdout)
                assert error in done.stderr, (milestone, case_id, done.stderr, error)
            suite.append({"id": f"m{milestone}-{case_id}", "args": args, "files": files, "stdout": stdout,
                          "exit": done.returncode, "stderr_contains": error})
        path = out_dir / f"m{milestone}.json"
        path.write_text(json.dumps(suite, indent=1) + "\n", encoding="utf-8", newline="\n")
        print(f"{path.name}: {len(suite)} cases")


if __name__ == "__main__":
    main()
