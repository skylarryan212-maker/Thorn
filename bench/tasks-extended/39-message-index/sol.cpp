#include <charconv>
#include <cstdint>
#include <iostream>
#include <iterator>
#include <string>
#include <string_view>
#include <unordered_map>
#include <vector>

using View = std::string_view;

static View take(View &text, char sep) {
    auto pos = text.find(sep);
    auto field = text.substr(0, pos);
    text.remove_prefix(pos == View::npos ? text.size() : pos + 1);
    return field;
}

int main() {
    std::ios::sync_with_stdio(false);
    std::string input((std::istreambuf_iterator<char>(std::cin)), std::istreambuf_iterator<char>());
    View rest(input);
    auto header = take(rest, '\n');
    int n = 0, q = 0;
    auto docs = take(header, ' ');
    std::from_chars(docs.data(), docs.data() + docs.size(), n);
    std::from_chars(header.data(), header.data() + header.size(), q);
    using List = std::vector<int>;
    std::unordered_map<View, List> index;
    int accepted = 0, words = 0, postings = 0;
    for (int id = 1; id <= n; ++id) {
        auto message = take(rest, '\n');
        if (message.size() < 2 || message[1] != '|' ||
            (message[0] != 'I' && message[0] != 'W' && message[0] != 'E')) continue;
        message.remove_prefix(2);
        if (message.find('|') != View::npos) continue;
        ++accepted;
        // In valid UTF-8 these byte sequences cannot start inside another scalar.
        size_t start = 0, i = 0;
        while (i <= message.size()) {
            bool end = i == message.size();
            bool wide = !end && message[i] == '\xe3' && message.substr(i, 3) == "\xe3\x80\x80";
            if (!end && !wide && message[i] != ' ' && message[i] != '\t') {
                ++i;
                continue;
            }
            if (i > start) {
                ++words;
                auto &ids = index[message.substr(start, i - start)];
                if (ids.empty() || ids.back() != id) {
                    ids.push_back(id);
                    ++postings;
                }
            }
            i += wide ? 3 : 1;
            start = i;
        }
    }
    std::cout << accepted << ' ' << n - accepted << ' ' << words << ' '
              << index.size() << ' ' << postings << '\n';
    const List empty;
    auto lookup = [&](View term) -> const List & {
        auto it = index.find(term);
        return it == index.end() ? empty : it->second;
    };
    for (int k = 0; k < q; ++k) {
        auto query = take(rest, '\n');
        const auto &left = lookup(take(query, ' '));
        const auto &right = lookup(query);
        size_t i = 0, j = 0, count = 0;
        int64_t total = 0;
        while (i < left.size() && j < right.size()) {
            if (left[i] < right[j]) ++i;
            else if (left[i] > right[j]) ++j;
            else {
                total += left[i];
                ++count;
                ++i;
                ++j;
            }
        }
        std::cout << count << ' ' << total << '\n';
    }
}
