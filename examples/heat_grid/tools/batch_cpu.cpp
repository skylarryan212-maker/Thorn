// Independent CPU baseline for the synthetic tray pipeline. C++20 library only.
#include <algorithm>
#include <chrono>
#include <cstdlib>
#include <functional>
#include <iomanip>
#include <cstdint>
#include <iostream>
#include <stdexcept>
#include <string>
#include <thread>
#include <vector>

using Rows = std::vector<std::vector<float>>;
extern "C" int64_t batch_peak_kib();

static void tick(const float *in, float *out, int side) {
    for (int y = 1; y < side - 1; ++y) {
        for (int x = 1; x < side - 1; ++x) {
            const auto i = y * side + x;
            float across = in[i-1] + in[i+1];
            float down = in[i-side] + in[i+side];
            out[i] = in[i]*0.5f + (across+down)*0.125f;
        }
    }
}

static void solve(const Rows &in, Rows &out, int from, int to, int side, int steps) {
    std::vector<float> scratch(side * side);
    for (int i = from; i < to; ++i) {
        const auto &src = in[i];
        if (src.size() != static_cast<size_t>(side * side) ||
            !std::all_of(src.begin(), src.end(), [](float v) { return v >= 0.0f && v <= 1.0f; }))
            throw std::runtime_error("invalid sample");
        auto a = src;
        std::copy(src.begin(), src.end(), scratch.begin());
        for (int j = 0; j < steps; ++j) {
            tick(a.data(), scratch.data(), side);
            a.swap(scratch);
        }
        out[i] = std::move(a);
    }
}

int main(int argc, char **argv) {
    if (argc != 6 && argc != 7) return 2;
    const int side = std::stoi(argv[1]), count = std::stoi(argv[2]);
    const int steps = std::stoi(argv[3]), workers = std::stoi(argv[4]), rounds = std::stoi(argv[5]);
    if (side < 3 || side > 256 || count < 1 || count > 512 || side*side*count > 8388608 ||
        steps < 1 || steps > 256 || (workers != 0 && workers != 1 && workers != 2 && workers != 4) ||
        rounds < 1 || rounds > 51) return 2;
    const bool dump = argc == 7 && std::string(argv[6]) == "cells" && side*side*count <= 4096;
    if (argc == 7 && !dump) return 2;
    for (int round = 0; round < rounds; ++round) {
        Rows in(count, std::vector<float>(side*side));
        for (int tray = 0; tray < count; ++tray) {
            for (int i = 0; i < side*side; ++i) {
                auto sample = (i*18731 + (i/side)*103 + i/17 + 73 + tray*307 + round*157) % 1024;
                in[tray][i] = static_cast<float>(sample) / 1024.0f;
            }
        }
        const auto start = std::chrono::steady_clock::now();
        Rows out(count);
        if (workers == 0) {
            solve(in, out, 0, count, side, steps);
        } else {
            const int chunk = (count + workers - 1) / workers;
            std::vector<std::jthread> pool;
            pool.reserve(workers);
            for (int lo = 0; lo < count; lo += chunk) {
                pool.emplace_back(solve, std::cref(in), std::ref(out), lo, std::min(lo+chunk,count), side, steps);
            }
        }
        double sum = 0;
        for (const auto &row : out)
            for (float x : row) sum += static_cast<double>(x);
        const auto stop = std::chrono::steady_clock::now();
        const auto ns = std::chrono::duration_cast<std::chrono::nanoseconds>(stop-start).count();
        std::cout << "peer " << round << ' ' << ns << ' ' << std::setprecision(17) << sum << '\n';
        if (dump) {
            for (const auto &row : out)
                for (float x : row) std::cout << "cell " << static_cast<double>(x) << '\n';
        }
    }
    std::cout << "host_peak_kib " << batch_peak_kib() << '\n';
    return 0;
}
