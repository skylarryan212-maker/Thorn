//! The stream and ring guards are independent and use typed, closed locals.
use thorn::{compile_to_c, diag::Source, Options};

fn selected(src: &str, v1: bool, marker: &str) -> bool {
    compile_to_c(&mut Source::new("input.th", src), Options { v1 })
        .unwrap_or_else(|e| panic!("{src}: {e}"))
        .contains(marker)
}

#[test]
fn closed_decimal_row() {
    let marker = "/* streamed decimal row */";
    let row = "for row in stdin.lines:\n a,b=row.split\n u=int(a)\n v=int(b)\n print(u,v)\n";
    for v1 in [false, true] {
        assert!(selected(row, v1, marker));
        assert!(selected(
            include_str!("../../tests/run/stream_decimal_rows.th"),
            v1,
            marker
        ));
        assert!(selected("for l in stdin.lines:\n a,b,c,d=l.split\n x=int(a);y=int(b);z=int(c);w=int(d)\n print(w,x,y,z)\n",v1,marker));
        for s in [
            row.replace("row.split", "row.split(\",\")"),
            row.replace("u=int(a)", "u=int(b)"),
            row.replace("u=int(a)", "u=int(a,16)"),
            row.replace("print(u,v)", "print(u,v,row)"),
            row.replace("print(u,v)", "print(u,v,a)"),
            row.replace("print(u,v)", "print([1].map{b})"),
            row.replace("u=int(a)", "u=1+int(a)"),
            row.replace("v=int(b)", "if b==\"q\":break\n v=int(b)"),
            "a=\"before\"\n".to_string() + row + "print(a)\n",
            row.to_string() + "print(stdin)\n",
        ] {
            assert!(!selected(&s, v1, marker), "{s}");
        }
    }
    assert!(!selected(&row.replace("int(b)", "int(b)??3"), true, marker));
}

#[test]
fn circular_products_only() {
    let marker = "/* bounded circular dot */";
    let dot = "co=[1,-2,3,-4,5,6,7,8]\na=[1]*8\ns=0;p=3\nfor x in co:\n s+=a[p]*x\n p=p==0?7:p-1\nprint(s,p)\n";
    for v1 in [false, true] {
        assert!(selected(dot, v1, marker));
        assert!(selected(
            include_str!("../../tests/run/circular_dot.th"),
            v1,
            marker
        ));
        assert!(selected(
            include_str!("../../tests/panic/circular_overflow.th"),
            v1,
            marker
        ));
        for s in [
            dot.replace("a[p]*x", "a[p]*x+1"),
            dot.replace("a[p]*x", "a[0]*x"),
            dot.replace("p-1", "p-2"),
            dot.replace("?7", "?6"),
            dot.replace("s+=", "p+="),
            dot.replace("s+=", "s+=a[p]*x\n s+="),
            dot.replace("s+=", "print(s)\n s+="),
            dot.replace("for x", "co[1]=1\nfor x"),
            dot.replace("for x", "co.push(9)\nfor x"),
            dot.replace("1,-2", "2147483648,-2"),
            dot.replace("1,-2", "2147483647,-2147483648"),
        ] {
            assert!(!selected(&s, v1, marker), "{s}");
        }
    }
}
