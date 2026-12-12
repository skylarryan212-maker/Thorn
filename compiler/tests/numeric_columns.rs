//! Only closed, monotonically indexed, numeric map projections of a
//! whitespace split. All dynamic, escaped and reordered uses stay stock.
use thorn::{compile_to_c, diag::Source, Options};
fn chosen(code: &str, v1: bool) -> bool {
    compile_to_c(&mut Source::new("column.th", code), Options { v1 })
        .unwrap()
        .contains("/* held numeric split columns */")
}
#[test]
fn numeric_column_guards() {
    for v1 in [false, true] {
        for expr in [
            "float(w[3+2*_])",
            "int(w[_])",
            "float(w[_*2+4])",
            "int(w[1+_])",
        ] {
            let code = format!("w=stdin.split\nn=int(w[0])\nx=range(n).map{{{expr}}}\nprint(x)\n");
            assert!(chosen(&code, v1), "{code}");
        }
        for expr in [
            "float(w[4-_])",
            "int(w[0*_])",
            "int(w[1])",
            "int(w[_+n])",
            "w[_]",
            "int(w[_])+1",
            "int(w[_+1])+int(w[_])",
        ] {
            let code = format!("w=stdin.split\nn=int(w[0])\nx=range(n).map{{{expr}}}\nprint(x)\n");
            assert!(!chosen(&code, v1), "{code}");
        }
        for other in [
            "print(w)",
            "w[0]=\"0\"",
            "print(w[-1])",
            "a=w",
            "print(w[8])",
            "print(w.len)",
            "for item in w:print(item)",
            "w=stdin.split",
        ] {
            let code = format!(
                "w=stdin.split\nn=int(w[0])\nx=range(n).map{{float(w[1+_])}}\n{other}\nprint(x)\n"
            );
            assert!(!chosen(&code, v1), "{code}");
        }
    }
}
