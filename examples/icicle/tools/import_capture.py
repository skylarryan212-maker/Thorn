"""Validate one complete bench interval trace before writing a catalogue input."""
import argparse
from dataclasses import dataclass
import json
from pathlib import Path
import re
import zlib

MAX_BYTES = 16 * 1024
MAX_SAMPLES = 128
FIRST_MS, LAST_MS = 10000, 14095
INITIAL_STATE = 2048
READY = b"THORN22 1\n"
COUNT = rb"[1-9][0-9]{0,2}"
NUMBER = rb"(?:0|[1-9][0-9]*)"
BEGIN = re.compile(rb"B (" + COUNT + rb")\n")
ROW = re.compile(rb"D (" + COUNT + rb") ([0-9]{5}) ([0-9]{5})\n")
END = re.compile(rb"E (" + COUNT + rb") ([a-f0-9]{8}) (" + NUMBER + rb") (" + NUMBER + rb")\n")


@dataclass(frozen=True)
class Capture:
    rows: tuple[tuple[int, int, int], ...]  # sequence, raw ms, filtered ms
    stack_touched: int
    timer_ticks: int


def reference(raw):
    """Integer oracle, not a compiler/emulator implementation."""
    state = INITIAL_STATE
    for ms in raw:
        error = ms - FIRST_MS - state
        state += min(128, max(-128, error)) // 4
        yield FIRST_MS + state


def decode(data):
    if not data or len(data) > MAX_BYTES:
        raise ValueError("empty or oversized capture")
    parts = data.splitlines(keepends=True)
    if parts[0] != READY or any(len(line) > 64 for line in parts):
        raise ValueError("missing reset marker or invalid record framing")
    if len(parts) < 4:
        raise ValueError("capture lacks a complete begin/end pair")
    opened, closed = BEGIN.fullmatch(parts[1]), END.fullmatch(parts[-1])
    if not opened or not closed:
        raise ValueError("capture lacks a complete begin/end pair")
    count, ended = int(opened[1]), int(closed[1])
    if not 1 <= count <= MAX_SAMPLES or ended != count or len(parts) != count + 3:
        raise ValueError("incorrect sample count")
    if len(closed[3]) > 4 or len(closed[4]) > 20:
        raise ValueError("oversized diagnostics")
    stack, ticks = int(closed[3]), int(closed[4])
    if stack > 4096 or ticks >= 1 << 64:
        raise ValueError("diagnostics out of range")
    rows, crc = [], 0
    for i, line in enumerate(parts[2:-1], 1):
        rec = ROW.fullmatch(line)
        if not rec:
            raise ValueError("invalid sample record")
        seq, raw, filtered = map(int, rec.groups())
        if seq != i or not FIRST_MS <= raw <= LAST_MS or not FIRST_MS <= filtered <= LAST_MS:
            raise ValueError("sample out of order or unsupported interval")
        rows.append((seq, raw, filtered))
        crc = zlib.crc32(line, crc)
    if crc != int(closed[2], 16):
        raise ValueError("capture checksum mismatch")
    expected = reference(raw for _, raw, _ in rows)
    if any(filtered != want for (_, _, filtered), want in zip(rows, expected, strict=True)):
        raise ValueError("filter output differs from the independent integer reference")
    return Capture(tuple(rows), stack, ticks)


def catalogue_input(capture, label):
    if not label or len(label) > 128 or "\0" in label or any(0xd800 <= ord(c) <= 0xdfff for c in label):
        raise ValueError("use a 1..128 scalar test-lane name without NUL")
    rows = [{"car": label, "lap": i, "ms": ms} for i, _, ms in capture.rows]
    rows.append({"end": len(capture.rows)})
    return b"".join(
        (json.dumps(row, ensure_ascii=False, separators=(",", ":")) + "\n").encode("utf-8")
        for row in rows
    )


def convert(source, output, label):
    if not source.is_file():
        raise ValueError("capture must be a saved regular file")
    with source.open("rb") as file:
        capture = decode(file.read(MAX_BYTES+1))
    result = catalogue_input(capture, label)
    with output.open("xb") as file:
        file.write(result)
    return capture


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("capture", type=Path)
    parser.add_argument("jsonl", type=Path, help="new file; do not use a live serial device")
    parser.add_argument("--label", default="Icicle bench replay")
    args = parser.parse_args()
    try:
        trace = convert(args.capture, args.jsonl, args.label)
    except (ValueError, OSError) as e:
        parser.exit(1, f"{e}\n")
    print(f"validated {len(trace.rows)} bench intervals")
