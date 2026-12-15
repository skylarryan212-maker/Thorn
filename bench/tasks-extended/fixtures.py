"""Recreate or check the frozen inputs. Only generated 3.in files are writable."""
import argparse
import hashlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent


def draws(state):
    """xorshift32. Avoid version-specific choices of sampling and shuffle."""
    def pick(n):
        nonlocal state
        state ^= (state << 13) & 0xffffffff
        state ^= state >> 17
        state ^= (state << 5) & 0xffffffff
        return state % n
    return pick


def messages(large):
    pick = draws(39003 if large else 39002)
    n, q, vocab = (60000, 256, 4096) if large else (84, 16, 40)
    roots = ["pack", "温度", "café", "cafe\u0301", "🚗", "région", "ضغط", "β"]
    words = [roots[i % len(roots)] + str(i // len(roots)) for i in range(vocab)]
    # Frequent tags, a long tail, repeated words, blank and malformed records.
    def word():
        return words[pick(vocab if pick(3) else 16)]

    yield f"{n} {q}"
    for i in range(n):
        if i < 6 or i % 37 == 0:
            yield ["no-header", "X|ignored", "I|too|many", "W|", "|bad", ""][i if i < 6 else i // 37 % 6]
            continue
        tag = "IWE"[pick(3)]
        first = word()
        line = tag + "|" + first
        for j in range(3 + pick(9)):
            separator = [" ", "\t", "\u3000", "  ", " \t"][pick(5)]
            line += separator + (first if j == 2 and i % 4 == 0 else word())
        yield line
    for i in range(q):
        a = word()
        b = "missing" if i % 17 == 0 else a if i % 13 == 0 else word()
        yield f"{a} {b}"


def graph(large):
    pick = draws(40003 if large else 40002)
    n = 65536 if large else 1057

    def shuffle(xs):
        for i in range(len(xs) - 1, 0, -1):
            j = pick(i + 1)
            xs[i], xs[j] = xs[j], xs[i]

    vertices = list(range(n))
    shuffle(vertices)
    # Shuffled rings connected only in the forward direction. Retain isolated
    # vertices, duplicate links, self-loops and a potentially deep DFS path.
    edges = []
    start = 0
    end = n - 7
    while start < end:
        stop = min(end, start + [1, 1, 2, 3, 7, 11, 31, 89][pick(8)])
        for i in range(start, stop):
            u = vertices[i]
            if stop - start > 1 or pick(2):
                edges.append((u, vertices[i + 1 if i + 1 < stop else start]))
            if stop - start > 1:
                edges.append((u, vertices[start + pick(stop - start)]))
            if stop < end:
                edges.append((u, vertices[stop + pick(end - stop)]))
                edges.append((u, vertices[stop] if i == start else vertices[stop + pick(end - stop)]))
                if pick(19) == 0:
                    edges.append(edges[-1])
        start = stop
    shuffle(edges)
    yield f"{n} {len(edges)}"
    for u, v in edges:
        yield f"{u} {v}"


def audio(large):
    pick = draws(41003 if large else 41002)
    # Piecewise-linear waves with different periods plus noise, impulses,
    # a silence window and full-scale transients across block boundaries.
    def wave(i, period):
        return 29000 - 116000 * abs(i % period - period // 2) // period

    def sample(i, period):
        return max(-32768, min(32767, wave(i, period) + pick(12001) - 6000))

    for i in range(240017 if large else 1051):
        if i % 4096 in (0, 1023, 1024):
            yield "-32768 32767"
        elif i % 4096 in (1, 1022, 1025):
            yield "32767 -32768"
        elif i % 4096 < 40:
            yield "0 0"
        else:
            yield f"{sample(i, 218)} {sample(i, 146)}"


TASKS = {"39-message-index": messages, "40-cycle-audit": graph, "41-stereo-meter": audio}


def check(prepare=False):
    pinned = dict(line.split() for line in (ROOT / "inputs.sha256").read_text().splitlines())
    for name, generator in TASKS.items():
        for i in (1, 2, 3):
            path = ROOT / name / "tests" / f"{i}.in"
            data = path.read_bytes() if i == 1 else ("\n".join(generator(i == 3)) + "\n").encode()
            digest = hashlib.sha256(data).hexdigest()
            rel = path.relative_to(ROOT).as_posix()
            if pinned.get(digest) != rel:
                raise SystemExit(f"unexpected generated input: {rel}")
            if prepare and i == 3 and not path.exists():
                with path.open("xb") as stream:
                    stream.write(data)
            if not path.exists():
                raise SystemExit(f"missing {rel}: run fixtures.py --prepare")
            if path.read_bytes() != data:
                raise SystemExit(f"input differs from frozen bytes: {rel}")
            print(f"{digest}  {rel}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--prepare", action="store_true", help="write missing large inputs first")
    check(parser.parse_args().prepare)
