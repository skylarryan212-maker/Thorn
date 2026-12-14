use super::Scratch;

// Worker messages must be independent (including lazy string hashes and
// ASCII tests), joined in input order, and released on early failures.
#[test]
fn task_scope_orders_cancels_and_joins() {
    let d = Scratch::project();
    d.write(
        "src/main.th",
        r#"use std.tasks as t
transform(s:str):str!str=
 old=s
 index={s:1,"🏁":2}
 s+=":"
 if old=="broken":return Err("bad row")
 if !("🏁" in index):return Err("bad hash")
 s+old.upper
pause(s:str)=
 if s=="cancel":t.cancel()
 t.wait(2000)
 s
ids(s:str)=
 t.wait(25)
 str(t.worker())
inputs=["a","b","🚀","\0",""]*32
offset=17
for i in range(6):
 actual=t.map(inputs,4,1,0,transform)?
 if actual!=inputs.map{_+":"+_.upper}:panic("bad result")
 if inputs[0]!="a":panic("mutated input")
if t.map(["a","b"],1,1,0,{_+str(offset)})? !=["a17","b17"]:panic("capture")
if t.map([],2,1,0,transform)?.len!=0:panic("empty")
if t.map(["x"]*24,3,3,0,ids)?.uniq.len<2:panic("no overlap")
if t.worker()!=0||t.cancel()||t.drain()||t.cancelled()||t.wait(0):panic("owner context")
for n in [0,65]:
 if (t.map(inputs,n,1,0,transform)??[]).len!=0:panic("worker bound")
for n in [-1,0,4097]:
 if (t.map(inputs,1,n,0,transform)??[]).len!=0:panic("queue bound")
match t.map(["x","broken"]+inputs,2,1,0,transform):
 Err(e):print(e)
 Ok(_):panic("worker failed")
match t.map(["cancel"]+inputs,2,1,0,pause):
 Err(e):print(e)
 Ok(_):panic("cancel ignored")
match t.map(inputs,2,1,20,pause):
 Err(e):print(e)
 Ok(_):panic("deadline ignored")
print((t.map(["x"],2,1,0,transform)?)[0])
"#,
    );
    d.ok(&["check", "--library"]);
    assert_eq!(
        d.ok(&["run"]),
        "bad row\ntask scope cancelled\ntask scope deadline expired\nx:X\n"
    );
}

#[test]
fn task_effects_are_checked_transitively() {
    let d = Scratch::project();
    for (program, expected) in [
        (
            "top=\"a\"\ninner(x)=top+x\njob(x)=inner(x)",
            "read a top-level value",
        ),
        ("job(x)=\n print(x)\n x", "process I/O"),
        (
            "inner(x)=\n print(x)\n x\njob(x)=[x].map(inner)[0]",
            "process I/O",
        ),
        ("job(x)=(t.map([x],1,1,0,{_})?)[0]", "another worker scope"),
        ("bad(x)=\n exit(2)\n x\njob(x)=bad(x)", "exit or panic"),
        (
            "id(x)=x\ncall(f:str->str,x)=f(x)\njob(x)=call(id,x)",
            "dynamic function",
        ),
        ("job(x)=x.len", "str"),
        ("job(x)=args[0]", "process I/O"),
    ] {
        d.write(
            "src/main.th",
            &format!("use std.tasks as t\n{program}\nprint(t.map([\"a\"],2,1,0,job)?)\n"),
        );
        let out = d.invoke(&["check", "--diagnostic-format=json"]);
        let json = String::from_utf8_lossy(&out.stdout);
        assert!(
            !out.status.success() && json.contains("THORN_TYPE") && json.contains(expected),
            "{program}: {json}"
        );
    }
    for captured in ["\"shared\"", "[42]", "{\"a\":2}"] {
        d.write(
            "src/main.th",
            &format!(
                "use std.tasks\ns={captured}\nprint(tasks.map([\"a\"],2,1,0,{{_+str(s)}})?)\n"
            ),
        );
        let out = d.invoke(&["check"]);
        assert!(
            !out.status.success()
                && String::from_utf8_lossy(&out.stderr).contains("managed captures"),
            "{out:?}"
        );
    }
    d.write("src/main.th","use std.tasks as t\nuse std.time\njob(x)=str(time.unix_ms()?)\nprint(t.map([\"a\"],1,1,0,job)?)\n");
    let bad = d.invoke(&["check"]);
    assert!(
        !bad.status.success() && String::from_utf8_lossy(&bad.stderr).contains("host or native"),
        "{bad:?}"
    );
}

#[test]
fn numeric_tasks_copy_buffers_preserve_order_and_join_on_failure() {
    let d = Scratch::project();
    d.write(
        "src/main.th",
        r#"use std.tasks as t
mutate(x:[f32]):[f32]!str=
 if !x:return x
 if x[0]<0.0:return Err("bad sample")
 if t.cancelled():return Err("stopped")
 x[0]+=1.0
 x.push(0.125)
 x
identity(x:[f32]):[f32]=x
cancel(x:[f32]):[f32]=
 if !x:t.cancel()
 t.wait(2000)
 x
wait(x:[f32]):[f32]=
 t.wait(2000)
 x
a:[f32]=[3.5,0.0,0.0000152587890625]
b:[f32]=[1.0,2.0]
empty:[f32]=[]
inputs=[a,b,empty,b,a]*29
for workers in [1,2,4]:
 for i in range(4):
  res=t.map_f32(inputs,workers,1,0,mutate)?
  if res.len!=inputs.len||res[0]!=[4.5,0.0,0.0000152587890625,0.125]||res[2].len!=0:panic("bad numeric result")
  for j in range(res.len):
   if res[j]!=(mutate(inputs[j])?):panic("order or content")
 if t.map_f32(inputs,workers,4,0,identity)? != inputs:panic("copy")
if t.map_f32([],2,1,0,identity)?.len!=0:panic("empty batch")
if a[0]!=3.5||a.len!=3||b.len!=2:panic("borrow escaped")
offset:f32=0.25
if (t.map_f32([a],2,1,0,{_.map{_+offset}})?)[0][0]!=3.75:panic("scalar capture")
negative:[f32]=[-1.0]
match t.map_f32([a,negative]+inputs,4,2,0,mutate):
 Err(e):print(e)
 Ok(_):panic("published failed batch")
match t.map_f32([empty]+inputs,2,1,0,cancel):
 Err(e):print(e)
 Ok(_):panic("cancel ignored")
match t.map_f32(inputs,2,1,20,wait):
 Err(e):print(e)
 Ok(_):panic("deadline ignored")
if t.map_f32([b],2,1,0,identity)? !=[b]:panic("pool did not recover")
"#,
    );
    assert_eq!(
        d.ok(&["run"]),
        "bad sample\ntask scope cancelled\ntask scope deadline expired\n"
    );
}

#[test]
fn numeric_task_effects_and_types_are_checked() {
    let d = Scratch::project();
    for (program, expected) in [
        ("job(x:[f32])=x.len", "numeric worker"),
        ("job(x:[float])=x", "argument"),
        ("job(x:[f32])=\n print(x)\n x", "process I/O"),
        (
            "inner(x:[f32])=x\njob(x:[f32])=(t.map_f32([x],1,1,0,inner)?)[0]",
            "another worker scope",
        ),
        (
            "buf:[f32]=[1.0]\njob(x:[f32])=x+buf",
            "read a top-level value",
        ),
    ] {
        d.write(
            "src/main.th",
            &format!(
                "use std.tasks as t\n{program}\nx:[f32]=[1.0]\nprint(t.map_f32([x],2,1,0,job)?)\n"
            ),
        );
        let out = d.invoke(&["check"]);
        assert!(
            !out.status.success() && String::from_utf8_lossy(&out.stderr).contains(expected),
            "{program}: {out:?}"
        );
    }
    d.write(
        "src/main.th",
        "use std.tasks as t\nx:[f32]=[1.0]\nm=[x]\nprint(t.map_f32(m,2,1,0,{_+m[0]})?)\n",
    );
    let out = d.invoke(&["check"]);
    assert!(
        !out.status.success() && String::from_utf8_lossy(&out.stderr).contains("managed captures"),
        "{out:?}"
    );
}

#[test]
fn task_traps_keep_checked_semantics() {
    let d = Scratch::project();
    d.write(
        "src/main.th",
        r#"use std.tasks
job(x:str)=str(100//int(x))
print(tasks.map(["0"],1,1,0,job)?)
"#,
    );
    let o = d.invoke(&["run"]);
    assert_eq!(o.status.code(), Some(101), "{o:?}");
    assert!(
        String::from_utf8_lossy(&o.stderr).contains("division by zero"),
        "{o:?}"
    );
}

#[test]
fn invalid_serve_closes_the_owned_listener() {
    let d = Scratch::project();
    d.write(
        "src/main.th",
        r#"use std.http
respond(r:http.Request)=http.Response(200,"text/plain","ok")
match http.serve(1,1,1,1000,respond):
 Err(e):print(e)
 Ok(_):panic("missing listener accepted")
for i in range(3):
 http.listen(0)?
 match http.serve(1,0,1,1000,respond):
  Err(e):print(e)
  Ok(_):panic("bad worker count accepted")
"#,
    );
    assert_eq!(
        d.ok(&["run"]),
        format!(
            "serve requires an idle HTTP listener\n{}",
            "workers must be between 1 and 64\n".repeat(3)
        )
    );
}

#[test]
fn streaming_effects_follow_the_call_path() {
    let d = Scratch::project();
    let shared = r#"use std.http
use std.tasks
use std.sqlite as sql
data()=
 db=sql.open(":memory:")?
 sql.close(db)?
 "ok"
route(r:http.Request)=http.Response(200,"text/plain",data()??"error")
job(x:str):str!str=data()?
"#;
    // Visit a single specialization through both scopes in each order.
    let stream = "print(http.serve_stream(1,2,1,500,route)?)\n";
    let map = "print(tasks.map([\"x\"],1,1,10,job)?)\n";
    d.write("src/main.th", &format!("{shared}{stream}"));
    d.ok(&["check"]);
    for program in [
        format!("{shared}{map}{stream}"),
        format!("{shared}{stream}{map}"),
        format!("{shared}print(http.serve(1,2,1,500,route)?)\n"),
        "use std.http\njob(r:http.Request)=http.Response(200,\"text/plain\",(http.get(\"localhost\",80,\"/\")??http.Response(404,\"text/plain\",\"err\")).body)\nprint(http.serve_stream(1,2,1,500,job)?)\n".into(),
        "use std.http\njob(r:http.Request)=http.Response(200,\"text/plain\",http.body_line()??\"\")\nprint(http.serve(1,2,1,500,job)?)\n".into(),
    ] {
        d.write("src/main.th", &program);
        let out = d.invoke(&["check"]);
        let error = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success() && error.contains("a task cannot"), "{program}: {error}");
    }
}

#[test]
fn streaming_dispatch_copies_unmanaged_handler_captures() {
    let d = Scratch::project();
    // serve_stream wraps the user callback. Exercise the same nested
    // envelope on concurrent workers without needing a listening socket.
    d.write(
        "src/main.th",
        r#"use std.http
use std.tasks
type Config(code:int,scale:float)
cfg=Config(203,1.5)
label={x->x+str(cfg.code)+":"+str(cfg.scale)}
if tasks.map(["x"]*64,4,2,0,{s->label(s)})?!=["x203:1.5"]*64:panic("bad capture")
print(http.serve_stream(1,2,1,1000,{r->http.Response(cfg.code,"text/plain",r.target)})??"no listener")
"#,
    );
    assert_eq!(d.ok(&["run"]), "no listener\n");
    d.write(
        "src/main.th",
        r#"use std.http
type Config(code:int,label:str)
cfg=Config(202,"stored")
print(http.serve_stream(1,2,1,1000,{r->http.Response(cfg.code,"text/plain",cfg.label)})?)
"#,
    );
    let out = d.invoke(&["check"]);
    assert!(
        !out.status.success() && String::from_utf8_lossy(&out.stderr).contains("managed captures"),
        "{out:?}"
    );
}
