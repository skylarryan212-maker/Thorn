"""Direct convolution of padded slices, independent of the ring-buffer code."""
import sys

frames = [(0, 0)] * 16 + [tuple(map(int, line.split())) for line in sys.stdin.buffer]
taps = [-min(i + 1, 17 - i) for i in range(17)]
taps[8] += 162


def meter(start):
    samples = []
    clips = 0
    for t in range(start, min(len(frames), start + 1024)):
        left, right = zip(*frames[t - 16:t + 1])
        l = sum(k * v for k, v in zip(taps, left))
        r = sum(k * v for k, v in zip(taps, right))
        frame = [(7 * l + r) // 648, (7 * r + l) // 648]
        clips += sum(not -32768 <= v <= 32767 for v in frame)
        samples.append(tuple(max(-32768, min(32767, v)) for v in frame))
    peak_l, peak_r = (max(map(abs, channel)) for channel in zip(*samples))
    energy = sum(l * l + r * r for l, r in samples)
    signed = sum(i * (l + 3 * r) for i, (l, r) in enumerate(samples, 1))
    print(len(samples), peak_l, peak_r, clips, energy, signed)


for first in range(16, len(frames), 1024):
    meter(first)
