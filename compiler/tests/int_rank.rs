//! Full signed-key ranking can cache the two merge heads, not the keys themselves anew.
use thorn::{compile_to_c, diag::Source, Options};

fn c(text: &str, v1: bool) -> String {
    compile_to_c(&mut Source::new("rank.th", text), Options { v1 }).unwrap()
}

#[test]
fn whole_signed_ranking_is_stable_and_keeps_insertion_sort() {
    for v1 in [false, true] {
        let out = c("a=[9,3,5,7,5]\nprint(a.sort{_%5},a.sort{-_})\n", v1);
        assert_eq!(out.matches("static void sortfull_int(").count(), 2);
        assert_eq!(out.matches("if (right_key < left_key)").count(), 1);
        assert!(out.contains("if (n <= 16)") && out.contains("if (++i == h) return;"));
        assert!(out.contains("if (cmp_int(keys[perm[h - 1]], keys[perm[h]]) <= 0) return;"));
        assert!(!out.contains("sorttop_int(") && !out.contains("sortperm_int("));
    }
}

#[test]
fn a_shortlist_keeps_its_original_full_sort_fallback() {
    for v1 in [false, true] {
        for (left, right) in [
            ("a.sort{_%5}", "a.sort{_}[:2]"),
            ("a.sort{_}[:2]", "a.sort{_%5}"),
        ] {
            let out = c(&format!("a=[9,3,5,7,5]\nprint({left},{right})\n"), v1);
            assert!(out.contains(" = sorttop_int("));
            assert!(out.contains("sortperm_int(keys, perm, tmp, n);"));
            assert_eq!(out.matches("if (right_key < left_key)").count(), 1);
        }
        let only = c("a=[9,3,5,7,5]\nprint(a.sort{-_}[:2])\n", v1);
        assert!(only.contains(" = sorttop_int(") && !only.contains("sortfull_int("));
    }
}

#[test]
fn leave_other_key_types_and_natural_sort_alone() {
    for v1 in [false, true] {
        for text in [
            "print([2,4,1].sort)\n",
            "print([1.5,4.0,-3.0].sort{_})\n",
            "print([2,3,4].sort{_>2})\n",
            "print([1,2,3].sort{(_%2,_)})\n",
            "print([1,2,3].sort{[_]})\n",
            "print([2,3,4].sort{str(_)})\n",
        ] {
            assert!(!c(text, v1).contains("sortfull_int("), "{text}");
        }
    }
    let unsigned = "a:[u8]=[3,1,2]\nprint(a.sort{_})\n";
    assert!(!c(unsigned, true).contains("sortfull_int("));
}
