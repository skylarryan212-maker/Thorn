"""Run the Jelly interpreter as it runs on a UTF-8 system (Linux, Try It Online).

The interpreter decides how to print from `locale.getdefaultlocale()`. On Windows that reports the
ANSI code page (e.g. cp1252) whatever the environment says, and the interpreter then prints Jelly
code-page bytes, so a newline comes out as byte 0x7F. Reporting UTF-8 here lets canonical Jelly
(`Y`, `¶`) print real newlines on every platform.

Usage: python jelly_utf8.py <jelly arguments...>   (same arguments as `python -m jelly`)
"""

import locale
import runpy
import sys

locale.getdefaultlocale = lambda *args, **kwargs: ("en_US", "UTF-8")
sys.stdout.reconfigure(encoding="utf-8", newline="\n")
sys.argv = ["jelly", *sys.argv[1:]]
runpy.run_module("jelly", run_name="__main__", alter_sys=True)
