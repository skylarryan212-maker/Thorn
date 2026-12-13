import sys

from .cli import run
from .model import LapsError


def main() -> int:
    try:
        output = run(sys.argv[1:])
    except LapsError as err:
        print(f"error: {err}", file=sys.stderr)
        return 1
    if output:
        print(output)
    return 0


sys.exit(main())
