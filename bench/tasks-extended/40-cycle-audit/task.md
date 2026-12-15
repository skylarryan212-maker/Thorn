# 40: Cycle audit

Audit a directed dependency graph. The first line contains `n m` (1 ≤ n ≤
100,000, 0 ≤ m ≤ 500,000), followed by m lines of two vertex IDs `u v`:
an edge u → v. IDs are zero-based and valid. Keep parallel edges and
self-loops, even when isolated from the rest of the graph.

Use iterative Kosaraju: build outgoing and transpose adjacency lists in
input order. Start outgoing searches at ascending unvisited vertices,
remember each vertex's next edge and append the vertex on exit. Flood the
transpose in reverse exit order, marking on push. Scan all outgoing edges
again for component statistics. A component is cyclic if it has more than
one vertex or a self-loop. A source/sink has no incoming/outgoing edge from/to
a **different** component. Count duplicate crossing edges individually.

Print the component count, largest size, cyclic component count, number of
sources, number of sinks and count of crossing edges. Then identify the
partition in consecutive blocks of 512 vertex IDs (include a final short
block). For each block print the sum of labels and the sum of
`(vertex+1)*label`, where a vertex's label is one plus the smallest ID in its
component. These block checksums test membership, not just component counts.

Input:

```text
6 7
0 1
1 0
1 2
1 2
2 2
2 3
3 4
```

Output:

```text
5 2 2 2 2 4
20 89
```
