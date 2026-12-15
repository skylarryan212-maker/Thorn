"""Turn a complete local policy trace into a logical-clock input file."""
import argparse
import json
from pathlib import Path

REPLAYABLE = {"staged", "publish", "deadline", "cancelled", "exhausted", "corrupt",
              "count_mismatch", "incomplete"}


def need(ok, message):
    if not ok:
        raise ValueError(message)


def rows(source):
    need(source.is_file(), "trace must be a saved regular file")
    with source.open("rb") as f:
        for _ in range(65540):
            raw = f.readline(1025)
            if not raw:
                return
            need(len(raw) <= 1024 and raw.endswith(b"\n"), "invalid trace record framing")
            row = json.loads(raw)
            need(isinstance(row, dict), "trace rows must be JSON objects")
            yield row
        need(not f.read(1), "trace exceeds the one-batch limit")


def convert(source, output):
    it = iter(rows(source))
    p = next(it, None)
    need(p and p.get("kind") == "policy" and p.get("version") == 1, "expected a version 1 policy")
    limit, deadline = p.get("owned_bytes"), p.get("deadline_ms")
    need(type(limit) is int and 0 <= limit <= 524288 and limit % 8 == 0
         and type(deadline) is int and 0 <= deadline <= 600000, "invalid policy limits")
    previous, staged = 0, 0
    terminal = None
    replay = bytearray()
    for row in it:
        if row.get("kind") == "result":
            need(terminal is not None and row.get("staged") == staged
                 and row.get("at_ms") == previous and next(it, None) is None,
                 "trace lacks one matching terminal result")
            allowed = ({"committed", "duplicate", "committed_close_error", "store_error"}
                       if terminal == "publish" else {terminal})
            need(row.get("status") in allowed, "terminal result doesn't match its decision")
            with output.open("xb") as file:
                file.write(replay)
            return limit, deadline
        need(row.get("kind") == "event" and terminal is None, "unexpected event ordering")
        at, decision, text = row.get("at_ms"), row.get("decision"), row.get("record")
        need(type(at) is int and previous <= at <= 600000, "unusable event clock")
        need(isinstance(decision, str) and decision in REPLAYABLE,
             "event needs the original input or I/O conditions, not a synthetic replay")
        need(isinstance(text, str) and "\n" not in text and len(text.encode("utf-8")) <= 95,
             "record content exceeds replay framing")
        if decision == "staged":
            staged += 1
        else:
            terminal = decision
        need(staged <= limit//8 and row.get("staged") == staged, "invalid staged count")
        if decision != "incomplete":
            replay.extend(f"{at} {text}\n".encode("utf-8"))
        else:
            need(text == "" and at == previous, "incomplete capture lacks its original boundary")
        previous = at
    raise ValueError("missing final result")


if __name__ == "__main__":
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("trace", type=Path)
    args.add_argument("output", type=Path, help="new logical input file")
    opts = args.parse_args()
    try:
        owned, stop = convert(opts.trace, opts.output)
    except (OSError, ValueError) as e:
        args.exit(1, f"{e}\n")
    print(f"Use {owned} {stop} logical trace as the last four ingest arguments.")
