# 41: Stereo meter

Analyze a recording at 48 kHz. Each line is a pair of signed 16-bit decimal
samples, left then right. At most 1,000,000 frames. For each input frame,
process both channels with the same causal 17-tap FIR using this kernel,
from the current sample back to the oldest:

```text
-1 -2 -3 -4 -5 -6 -7 -8 153 -8 -7 -6 -5 -4 -3 -2 -1
```

This boosts detail relative to a triangular moving average, with a delay of
eight frames. Keep the last 17 frames in circular storage, initially zero.
Use all taps for every frame. No end padding. Call the two raw dot products
L and R. Apply stereo crossfeed and scale only once:
`left=floor((7*L+R)/648)`, `right=floor((7*R+L)/648)`. Clamp both to
[−32768,32767]. Use signed 64-bit accumulators; the largest magnitude before
division is at most 8 × 225 × 32768.

Emit one line for each 1,024-frame block including any final nonempty partial
block. Filter history carries across blocks. Print frame count, absolute peak
left, absolute peak right, number of **channel samples** that clipped, total
energy (sum of both squared outputs), and sum of
`i*(left+3*right)` with i restarting at 1 in each block. Peaks, energy and
checksum use the clamped results.

Input:

```text
648 -648
0 0
```

Output:

```text
2 12 12 0 360 60
```
