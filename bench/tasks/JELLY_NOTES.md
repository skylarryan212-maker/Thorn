# Jelly notes

All 22 tasks have a `sol.jelly` that passes `1.in` and `2.in`. None was abandoned.

- 04-collatz: partial. The program is correct, but `3.in` (limit 1,000,000) exceeds the 180 s timeout because brute force is too slow in the interpreter.
- 22-nbody: `3.in` (200,000 steps) passes, but takes 95 to 180 s depending on machine load, so it can hit the 180 s timeout.
- Running: `bench/run.py` runs Jelly through `bench/jelly_utf8.py`, which makes the interpreter print as on a UTF-8 system (Linux, Try It Online), so the solutions use canonical newline handling (`Y`, `⁷`, `¶`). To run one by hand, use `.venv/Scripts/python.exe bench/jelly_utf8.py fu bench/tasks/NN-x/sol.jelly "<input>"`. Plain `python -m jelly` on Windows prints each newline as byte 0x7F.
- 12-roman, 18-expr-eval: these read stdin (`ƈƈ¹Ð¿`) instead of the argument, because the interpreter runs the argument through Python `eval`/`exec`. All-numeric lines turn into `[]`, and a line such as `1 + 2` would turn into its Python value.
- Strings: plain `“…”` literals are used throughout. Jelly's dictionary-compressed strings are fewer bytes but measured more tokens than plain literals.
