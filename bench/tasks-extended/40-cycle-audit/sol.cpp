#include <algorithm>
#include <charconv>
#include <cstdint>
#include <cstdlib>
#include <iostream>
#include <iterator>
#include <string>
#include <vector>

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
    int n = next_int(), m = next_int();
    std::vector<std::vector<int>> graph(n), transpose(n);
    for (int i = 0; i < m; ++i) {
        int u = next_int(), v = next_int();
        graph[u].push_back(v);
        transpose[v].push_back(u);
    }

    std::vector<char> seen(n);
    std::vector<int> next(n), stack, order;
    order.reserve(n);
    for (int start = 0; start < n; ++start) {
        if (seen[start]) continue;
        seen[start] = true;
        stack.push_back(start);
        while (!stack.empty()) {
            int u = stack.back();
            if (next[u] < static_cast<int>(graph[u].size())) {
                int v = graph[u][next[u]++];
                if (!seen[v]) {
                    seen[v] = true;
                    stack.push_back(v);
                }
            } else {
                order.push_back(u);
                stack.pop_back();
            }
        }
    }

    std::vector<int> group(n, -1), labels;
    std::vector<char> cyclic;
    int largest = 0;
    for (auto it = order.rbegin(); it != order.rend(); ++it) {
        int start = *it;
        if (group[start] != -1) continue;
        int c = static_cast<int>(labels.size()), first = start, size = 0;
        stack.push_back(start);
        group[start] = c;
        while (!stack.empty()) {
            int u = stack.back();
            stack.pop_back();
            first = std::min(first, u);
            ++size;
            for (int v : transpose[u]) {
                if (group[v] == -1) {
                    group[v] = c;
                    stack.push_back(v);
                }
            }
        }
        largest = std::max(largest, size);
        labels.push_back(first + 1);
        cyclic.push_back(size > 1);
    }

    std::vector<char> sources(labels.size(), true), sinks(labels.size(), true);
    int crossing = 0;
    for (int u = 0; u < n; ++u) {
        for (int v : graph[u]) {
            if (group[u] != group[v]) {
                sinks[group[u]] = sources[group[v]] = false;
                ++crossing;
            } else if (u == v) {
                cyclic[group[u]] = true;
            }
        }
    }
    auto count = [](const auto &xs) { return std::count(xs.begin(), xs.end(), true); };
    std::cout << labels.size() << ' ' << largest << ' ' << count(cyclic) << ' '
              << count(sources) << ' ' << count(sinks) << ' ' << crossing << '\n';
    for (int start = 0; start < n; start += 512) {
        int64_t sum = 0, weighted = 0;
        for (int i = start; i < std::min(n, start + 512); ++i) {
            int64_t label = labels[group[i]];
            sum += label;
            weighted += (i + 1) * label;
        }
        std::cout << sum << ' ' << weighted << '\n';
    }
}
