//! Test the checker, the generated boundary and the default host entry points.
use std::{path::Path, process::Command};
use thorn::{
    compile_to_c,
    diag::Source,
    driver::{build_cached, CCompiler},
    Options,
};

fn compile(s: &str) -> Result<String, String> {
    compile_to_c(&mut Source::new("probe.th", s), Options { v1: true })
}

#[test]
fn refuse_unproved_operations_in_specialized_bodies() {
    for source in [
        "no_alloc f(x)=str(x).len\nprint(f(1))",
        "no_alloc f(xs)=xs[0]\nprint(f([1]))",
        "no_alloc f(&xs)=\n alias=xs\n xs[0]=2\n alias[0]\na=[1]\nprint(f(&a))",
        "no_alloc f(&xs)=\n for x in xs:xs[0]+=x\na=[1]\nf(&a)",
        "no_alloc f(&xs)=xs[:].len\na=[1]\nprint(f(&a))",
        "no_alloc f(&xs)=xs[0]??0\na=[1]\nprint(f(&a))",
        "n=5\nno_alloc f(x)=n*x\nprint(f(2))",
        "no_alloc f(g:int->int,x)=g(x)\nprint(f({_*2},5))",
        "f(x)=x\nno_alloc outer(x)=f(x)\nprint(outer(1),outer(\"hi\"))",
        "no_alloc f(x)=\n if x>1:print(x)\n x\nprint(f(0))",
    ] {
        let err = compile(&format!("{source}\n")).unwrap_err();
        assert!(err.contains("no_alloc cannot verify"), "{source}\n{err}");
    }
}

#[test]
fn guard_trips_before_allocating_in_generated_code() {
    let cc = CCompiler::find().unwrap();
    let c = compile("no_alloc square(x)=x*x\nprint(square(2))\n").unwrap();
    let at = c.find("int prev = rt_hot_enter(").unwrap();
    let pos = at + c[at..].find(';').unwrap() + 1;
    // Simulate a future lowering regression *after* checking. Every public
    // runtime allocation entry point must still be guarded.
    for request in [
        "rt_alloc(8)",
        "rt_calloc(1,8)",
        "rt_realloc(NULL,8)",
        "rt_table_alloc(8)",
        "rt_table_realloc(NULL,8)",
    ] {
        let mut injected = c.clone();
        injected.insert_str(pos, &format!(" (void){request};"));
        let exe = build_cached(&injected, &cc, "-O1").unwrap();
        let out = Command::new(&exe).output().unwrap();
        assert_eq!(out.status.code(), Some(101), "{request}: {out:?}");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("allocation forbidden inside no_alloc")
        );
    }
}

#[test]
fn realtime_project_exercises_its_kernels() {
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../examples/realtime");
    let o = Command::new(env!("CARGO_BIN_EXE_thorn"))
        .arg("test")
        .current_dir(example)
        .output()
        .unwrap();
    assert!(o.status.success(), "{o:?}");
}
