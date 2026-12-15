//! The byte guard is for a small stable indexed scan. It must not be
//! selected for mutations, captures, another string walk, or recovery.
use thorn::{compile_to_c, diag::Source, Options};
fn chosen(code: &str, v1: bool) -> bool {
    compile_to_c(&mut Source::new("scan.th", code), Options { v1 })
        .unwrap()
        .contains("/* checked ASCII character scan */")
}
#[test]
fn checked_byte_scan() {
    for v1 in [false, true] {
        for body in [
            "if ch==p[j]:n+=1\n if p[0]==ch:n+=1",
            "if p[j]!=ch:n+=1\n if ch!=p[j]:n+=1",
            "if ch==p[0]:continue\n if ch==p[j]:n+=1",
        ] {
            let code = format!("p=\"a\"\nn=0\nj=0\nfor ch in stdin:\n {body}\nprint(n)\n");
            assert!(chosen(&code, v1), "{code}");
        }
        for body in [
            "if ch==p[j]:n+=1",
            "p=\"xyz\"\n if ch==p[j]||ch==p[0]:n+=1",
            "ch=\"x\"\n if p[j]==ch||p[0]==ch:n+=1",
            "if ch==p[j]||ch==p[0]:print(ch)",
            "if ch==p[0]||p[j]==ch:break",
            "for v in p:\n  if ch==p[j]||p[0]==ch:n+=1",
            "if ch==p[j]&&ch!=q[j]:n+=1",
        ] {
            let code = format!("p=\"a\"\nq=\"z\"\nn=0\nj=0\nfor ch in stdin:\n {body}\nprint(n)\n");
            assert!(!chosen(&code, v1), "{code}");
        }
    }
}

#[test]
fn scalar_use_requires_a_closed_local_scan() {
    for v1 in [false, true] {
        let compiled =
            |s: &str| compile_to_c(&mut Source::new("one.th", s), Options { v1 }).unwrap();
        let selected = |body: &str| {
            let code = format!("s=stdin\np=\"ab\"\nn=0\nj=1\nfor ch in s:\n {body}\nprint(n)\n");
            compiled(&code).contains("/* delayed final byte */")
        };
        for body in [
            "if ch==p[j]:n+=1",
            "if p[j]!=ch:n+=2\n else:n-=1",
            "if n>0||ch==p[j]:continue\n n+=1",
            "if ch==p[j]:j-=1\n if j==0:j=1",
        ] {
            assert!(selected(body), "{body}");
        }
        for body in [
            "if ch==p[0]:n+=1",
            "if ch==s[j]:n+=1",
            "if ch==p[j]:n+=ch.len",
            "if ch==p[j]:n+=1\n if p[j]!=ch:n+=1",
            "if ch==p[j]:break",
            "p=\"a\"\n if ch==p[j]:n+=1",
            "ch=\"a\"\n if ch==p[j]:n+=1",
            "if ch==p[j]:print(ch)",
            "while n<1:\n  if ch==p[j]:n+=1\n  n+=1",
            "for k in range(2):\n  if ch==p[j]:n+=1",
        ] {
            assert!(!selected(body), "{body}");
        }
        assert!(
            !compiled("p=\"ab\"\nj=0\nn=0\nfor ch in stdin:\n if ch==p[j]:n+=1\nprint(n)\n")
                .contains("/* delayed final byte */")
        );
    }
}

#[test]
fn fallback_tables_require_a_stable_checked_transition() {
    let src = "p=\"abc\"\nm=p.len\nf=[0]*m\nj=0\nx=0\nfor c in stdin:
 while j>0&&c!=p[j]:j=f[j-1]
 if c==p[j]:
  j+=1
  if j==m:x+=1
";
    for v1 in [false, true] {
        let used = |s: &str| {
            compile_to_c(&mut Source::new("prefix.th", s), Options { v1 })
                .unwrap()
                .contains("/* packed ASCII fallback transitions */")
        };
        assert!(used(src));
        assert!(used(include_str!("../../tests/run/fallback_scan.th")));
        assert!(used(include_str!("../../tests/panic/fallback_scan.th")));
        for other in [
            src.replace("j>0", "j>=0"),
            src.replace("c!=p[j]", "c!=p[0]"),
            src.replace("j=f", "x=f"),
            src.replace("j-1", "x-1"),
            src.replace("j-1", "j-2"),
            src.replace("c==p[j]", "p[x]==c"),
            src.replace("j+=1", "j+=2"),
            src.replace("j==m", "j==j"),
            src.replace("j==m", "j>=m"),
            src.replace("x+=1", "m-=1"),
            src.replace("x+=1", "f[0]=1"),
            src.replace("x+=1", "x+=1\n  else:x-=1"),
            src.replace("x+=1", "x+=1\n else:x-=1"),
            src.replace("j=f[j-1]", "\n  x+=1\n  j=f[j-1]"),
            format!("{src} x=j\n"),
        ] {
            assert!(!used(&other), "{other}");
        }
    }
}

#[test]
fn membership_requires_a_stable_binder_and_plain_table() {
    for v1 in [false, true] {
        let selected = |body: &str| {
            let code = format!(
                "m={{\"a\":1}}\ns=set([\"a\"])\nn=0\nfor ch in stdin:\n {body}\nprint(n)\n"
            );
            compile_to_c(&mut Source::new("key.th", &code), Options { v1 })
                .unwrap()
                .contains("/* character membership */")
        };
        assert!(selected("if ch in m:n+=1"));
        assert!(selected("if ch !in s&&ch in \"az\":n+=1"));
        for body in [
            "if ch in \"abc\":n+=1",
            "if ch in [\"a\"]:n+=1",
            "if ch in {\"a\":1}:n+=1",
            "ch=\"b\"\n if ch in m:n+=1",
            "if n>0:ch+=\"a\"\n if ch in m:n+=1",
            "for x in \"b\":\n  if ch in m:n+=1",
        ] {
            assert!(!selected(body), "{body}");
        }
    }
    let code = "change(&v)=v=\"a\"\nm={\"a\":1}\nfor c in stdin:\n change(&c)\n print(c in m)\n";
    assert!(
        !compile_to_c(&mut Source::new("ref.th", code), Options { v1: true })
            .unwrap()
            .contains("/* character membership */")
    );
}
