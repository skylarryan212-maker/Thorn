#include <algorithm>
#include <array>
#include <charconv>
#include <cstdint>
#include <cstdlib>
#include <iostream>
#include <iterator>
#include <string>

static int64_t scale(int64_t x) {
    return x / 648 - (x % 648 < 0);
}

int main() {
    std::ios::sync_with_stdio(false);
    std::string input((std::istreambuf_iterator<char>(std::cin)), std::istreambuf_iterator<char>());
    const char *p = input.data();
    auto end = p + input.size();
    auto next_int = [&]() {
        int value;
        auto result = std::from_chars(p, end, value);
        if (result.ec != std::errc{}) std::exit(1);
        p = result.ptr;
        while (p != end && (*p == ' ' || *p == '\n')) ++p;
        return value;
    };
    constexpr int64_t taps[] = {-1, -2, -3, -4, -5, -6, -7, -8, 153, -8, -7, -6, -5, -4, -3, -2, -1};
    std::array<int64_t, 17> left{}, right{};
    int head = 0;
    while (p != end) {
        int64_t n = 0, peak_l = 0, peak_r = 0, clips = 0, energy = 0, weighted = 0;
        while (n < 1024 && p != end) {
            left[head] = next_int();
            right[head] = next_int();
            int64_t l = 0, r = 0;
            int pos = head;
            for (auto k : taps) {
                l += left[pos] * k;
                r += right[pos] * k;
                pos = pos == 0 ? 16 : pos - 1;
            }
            head = (head + 1) % 17;
            auto x = scale(7 * l + r), y = scale(7 * r + l);
            auto a = std::clamp<int64_t>(x, -32768, 32767);
            auto b = std::clamp<int64_t>(y, -32768, 32767);
            ++n;
            peak_l = std::max(peak_l, std::abs(a));
            peak_r = std::max(peak_r, std::abs(b));
            clips += (a != x) + (b != y);
            energy += a * a + b * b;
            weighted += n * (a + 3 * b);
        }
        std::cout << n << ' ' << peak_l << ' ' << peak_r << ' ' << clips << ' '
                  << energy << ' ' << weighted << '\n';
    }
}
