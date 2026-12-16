"""Iterative Tarjan reference: one DFS, not a forward plus transpose pass."""
import sys

stream = sys.stdin.buffer
n, m = map(int, stream.readline().split())
edges = [tuple(map(int, stream.readline().split())) for _ in range(m)]
adj = [[] for _ in range(n)]
for u, v in edges:
    adj[u].append(v)

labels = [None] * n
index = {}
low = {}
active = []
sizes = {}
for root in range(n):
    if root in index:
        continue
    stack = [(root, iter(adj[root]))]
    while stack:
        u, children = stack[-1]
        if u not in index:
            index[u] = low[u] = len(index)
            active.append(u)
        v = next(children, None)
        if v is not None:
            if v not in index:
                stack.append((v, iter(adj[v])))
            elif labels[v] is None:
                low[u] = min(low[u], index[v])
            continue

        stack.pop()
        if stack:
            parent = stack[-1][0]
            low[parent] = min(low[parent], low[u])
        if low[u] == index[u]:
            group = [active.pop()]
            while group[-1] != u:
                group.append(active.pop())
            label = min(group) + 1
            sizes[label] = len(group)
            for v in group:
                labels[v] = label

arcs = [(labels[u], labels[v]) for u, v in edges if labels[u] != labels[v]]
cyclic = {c for c, size in sizes.items() if size > 1} | {labels[u] for u, v in edges if u == v}
sources = set(sizes) - {v for _, v in arcs}
sinks = set(sizes) - {u for u, _ in arcs}
print(len(sizes), max(sizes.values()), len(cyclic), len(sources), len(sinks), len(arcs))
for start in range(0, n, 512):
    block = labels[start:start + 512]
    print(sum(block), sum(i * label for i, label in enumerate(block, start + 1)))
