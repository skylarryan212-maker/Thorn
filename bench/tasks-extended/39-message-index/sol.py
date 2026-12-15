"""Set-based reference, no streaming deduplication or two-cursor queries."""
import sys
from collections import defaultdict

lines = iter(sys.stdin.buffer.read().decode().splitlines())
n, q = map(int, next(lines).split())
postings = defaultdict(set)
good = words = 0
for i in range(1, n + 1):
    fields = next(lines).split("|")
    if len(fields) != 2 or fields[0] not in ("I", "W", "E"):
        continue
    good += 1
    terms = fields[1].split()
    words += len(terms)
    for term in terms:
        postings[term].add(i)
print(good, n - good, words, len(postings), sum(map(len, postings.values())))
for _ in range(q):
    a, b = next(lines).split()
    hits = postings[a] & postings[b]
    print(len(hits), sum(hits))
