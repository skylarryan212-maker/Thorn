# 39: Message index

Given a batch of service messages, build an inverted index and answer
two-term AND queries. First line: `D Q`. Next D lines: records numbered
1 through D **including rejected lines**. Accept exactly one `|` with
`I`, `W` or `E` to its left. The right side may be empty. Split it into
nonempty words at runs of space, tab or ideographic space (U+3000).
Input contains no other whitespace inside records. Words are exact UTF-8;
case, punctuation, emoji and combining marks are significant. No folding or
normalization. Each of the Q final lines gives two words separated by one
ASCII space. Either may be absent or both may be the same.
D ≤ 100,000; each record ≤ 1,024 bytes; Q ≤ 1,024.

Build one increasing posting list of document IDs per word, suppressing
duplicates within each document. Answer each query by an ordinary two-cursor
intersection, advancing both cursors on equality. A missing word has no hits.
Print the accepted and rejected record counts, number of word occurrences,
number of distinct words and total postings on the first line. For each
query print its match count and sum of matching document IDs.

Input (the space between `blue` and `港` on line 3 is U+3000):

```text
5 4
I|blue blue
W|blue　港
X|blue
E|港 blue
I|
blue 港
blue blue
港 silver
港 港
```

Output:

```text
4 1 6 2 5
2 6
3 7
0 0
2 6
```
