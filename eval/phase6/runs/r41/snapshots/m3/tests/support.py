import os
import tempfile
from contextlib import contextmanager
from typing import Iterator

PROJECT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FIXTURE = os.path.join(PROJECT, "fixtures", "budget.txt")
LIMITS_FIXTURE = os.path.join(PROJECT, "fixtures", "limits.txt")
EXTRA_FIXTURE = os.path.join(PROJECT, "fixtures", "extra.txt")


@contextmanager
def budget_file(text: str, newline: str = "\n") -> Iterator[str]:
    """Yield the path of a temporary budget file holding ``text``."""
    with tempfile.TemporaryDirectory() as directory:
        path = os.path.join(directory, "budget.txt")
        with open(path, "w", encoding="utf-8", newline=newline) as handle:
            handle.write(text)
        yield path
