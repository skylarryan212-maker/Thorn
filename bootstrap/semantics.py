"""Exercise the standalone compiler, not the regular Rust CLI."""

from pathlib import Path
import subprocess
import json


# RHS mutation, a subscript with an effect, COW after indexed-map growth,
# nested paths, order-independent map equality, reordered tuple storage,
# short circuiting, and multiply retained containers.
PROGRAM = """square(i)=i*i
index(&i:int):int=
 i+=1
 0
change(&i:int):int=
 i=5
 4
xs=[10]
i=0
xs[index(&i)]+=1
print(i)
print(xs[0])
i+=change(&i)
print(i)
m:{str:int}={}
for j in range(1024):m[str(j)]=j+2
copy=m
m["1"]+=1
m["extra"]+=11
print(m["1"])
print(copy["1"])
print(m["extra"])
print(m.len)
print(copy.len)
ordered:{str:int}={}
for j in range(1023,-1,-1):ordered[str(j)]=j+2
print(ordered==copy)
table:{str:{str:int}}={}
table["a"]["b"]+=5
print(table["a"]["b"])
x,y=10,20
x,y=y,x
print(x*100+y)
print(false&&xs[1]>0)
a=[["k"]]
b=a
a[0].push("j")
print(a[0][1])
print(b[0].len)
print(square(9),range(1,6).map{_*_}.sum)
print("éñ空".chars[2],"éñ空".find("ñ"))
type Cell(name:str,values:[int])
v=[]
z={}
for key in ["x","y","x"]:
 z[key].push(key.len)
 v.push([key])
print(v,z,z.get("absent",[]),z.keys,z.values)
print(Cell("k",z["x"]),3*[1],2*"x")
print(0xFF,0b101,0o21,1_000,-9223372036854775808,int("a",16))
print("{42:08x} {0x44:5d} {10:06b} {(-4):+04d}")
print([1,2,3].filter{_!=2},[1,2,3].any{_==2},[1].all{_>0})
print([[1,2],[-1]].map{xs->xs.filter{_>0}})
parse(text:str):int!str=
 num=int(text)?
 Ok(num+7)
print(parse("23")??0,parse("oops")??11)
print([1,2,3][10]??17,"xyz"[1]??"bad")
nested={"A":[1],"B":[2]}
print(nested["bad"]??[5])
counts:{str:int}={}
for raw in ["stop","5"]:
 counts[raw]+=int(raw)??continue
print(counts)
show(x)=int(x)?+10
print(show("3"),show("no"))
usefirst(a:str)=
 n=int(a)??return 3
 n
print(usefirst("one"),usefirst("7"))
type Earlier(key)
seen:[Earlier]=[]
for item in ["c","a","c"]:
 print(seen.any{_.key==item})
 if seen.len>0:print(item<seen[-1].key)
 seen.push(Earlier(item))
print(seen)
type Pair(a,b)
pairs=[(3,"b"),(3,"a"),(1,"c")]
sortedpairs=pairs.sort
print(sortedpairs,pairs)
for at,pair in sortedpairs.enumerate:print(at,pair[0],pair[1])
for tag,batch in z.items:print(tag,batch)
print(["a","b","c"].zip([1,2]),Pair("a",5))
tup=(1,(5,"hi"))
left,right=tup
print(left,right)
route(x:str):str!str=
 match parse(x):
  Ok(n):return Ok("got "+str(n))
  Err(e):return Err(e)
print(route("42")?,route("bad")??"recovered")
for word in ["10","hello"]:
 match int(word):
  Ok(k):print(k+10)
  Err(msg):print(msg)
choice=match nested["absent"]:
 Ok(xs):xs
 Err(_):[5]
print(choice)
print(1.0//0.1,1.0%0.1,-1.0//0.1,-1.0%0.1)
print(6/4,5**3,-0.0,[1.25,2.0].sum)
print("{3.14159:.3f}",int(-3.8),sqrt(9.0),abs(-4.2))
print(float("33.5")??0.0,float("err")??-4.5,int(1e30)??13)
print(21==21.0,3.5>=2,4<7.7)
print(min(0.0,-0.0),max(-0.0,0.0))
words=["tea","cat","ate","tea","eat","at"]
print(words.uniq,words.freq,words.freq.items.sort{(-_[1],_[0])})
print(words.group{_.chars.sort.join}.values.sort)
print(words.min{_.len},words.max{_.len},words.sum{_.len})
print(words.count{_.len==2},words.find{_=="cat"},words.find{_=="dog"})
print("éèé".freq,[3,7,5].min,[3,7,5].max)
print(["a","b"].find("x"),[4,2,3].find(2))
print([[2,3],[4,5,6]].transpose,["a","2","A"].map{_.islower})
factor=10
baseval=7
top(x:int):int=x*factor+baseval
print(top(2))
factor=6
print(top(2))
d={"one":"1"}
resolve(key:str):str=key in d?d[key]:""
print(resolve("one"),resolve("two"))
cache={}
if !("a" in cache):cache["a"]=3
print(cache)
seed=[4]
extend(old,x)=
 old.push(x)
 old
data=[1,2,3]
print(data.fold(seed){a,x->extend(a,x)},seed,data)
print([].fold(seed){a,x->extend(a,x)},seed)
print(fold(data,1){p,x->p*x},sum(data){_*3})
print([].len,[1,2].map{[_].fold(4){a,x->a+x}})
flag=10
value=if flag<0:
 "no"
elif flag==10:
 "match"
else:
 "other"
print(value)
tagged=match flag:
 -3:"bad"
 1|5|10:"small"
 _:"unknown"
print(tagged)
for word in ["A","B","C","D"]:
 picked=match word:
  "B":continue
  "D":break
  _:word+word
 print(picked)
simple(n)=
 if n==0:return 1
 n*simple(n-1)
print(simple(8))
print(copy.pop("15"),copy.get("15",-1),copy.len,copy.get("17",-1),ordered.len)
q=[]
q.heappush((4,"b"))
q.heappush((2,"x"))
q.heappush((4,"a"))
while q:print(q.heappop)
stack=[1,3]
stack.insert(1,2)
print(stack.pop(1),stack)
counts2={}
counts2["ab"]["cd"]+=9
print(counts2)
print([3.0,float("nan"),1.0].sort{_})
big:u64=18446744073709551615
print(big,u64(1)<<63,big+%1,u32(3)<<%32,i8(-127)-%2)
print(u64("18446744073709551616")??0,int(big)??1)
print([big,0,1,big-1].sort)
w32:f32=0.2
print(w32,w32*3.0,sqrt(w32),f32("0.25")??0.0)
e:i8=-128
print(e,"{e:+d}","{big:,}",u16("ff",16))
firstset=set([3,1,2,2])
secondset=firstset
firstset.remove(1)
firstset.remove(99)
firstset.add(4)
print(firstset,secondset,firstset==set([2,4,3]),set())
typedset:{str}=set()
typedset.add("z")
for member in typedset:print(member)
floats={-0.0:9}
for i2 in range(1,32):floats[float(i2)]=i2
print(floats[0.0],floats[-0.0],floats.len)
num0=0
num0+=w32
print(num0)
print(["x","y","x"].count("x"),max("y","x"))
type End(n:int)
mutual(x)=helper(x+1)
helper(x)=
 if x>=5:return End(x)
 next=mutual(x)
 next.n+=1
 next
print(mutual(0))
# An indexed map or set can drop back below the cutoff. A newly inserted
# key must remain findable, both before and after detaching a shared value.
slots:{int:int}={}
for k in range(17):slots[k]=k*10
print(slots.pop(2),slots.pop(3))
snapshot=slots
slots[50]=42
print(slots.len,50 in slots,slots.get(50,-1),50 in snapshot)
slots[50]+=1
print(slots.len,slots.get(50,-1),snapshot.len)
tags=set(range(30))
for k in range(22):tags.remove(k)
tags.add(50)
tags.add(50)
print(tags.len,50 in tags,tags)
# Repeatedly remove from the middle of a nontrivial indexed map and
# add a new key. Check lookups, insertion order and COW snapshots.
rows={}
for k in range(193):rows[str(k)]=[k]
savedrows=rows
for k in range(193):
 key=str((k*47)%193)
 rows[str(1000+k)]=rows.pop(key)
print(rows.keys,rows.values,savedrows.values)
for k in range(193):print(savedrows[str(k)],rows[str(1000+k)])
# Key encodings include tuples and floats, and predicates can return
# any condition type. Never use the integer field of a string or float.
pairkeys=[(1,2),(1,2),(2,3)]
print(pairkeys.uniq,pairkeys.freq,pairkeys.group{_})
floatkeys=[0.0,-0.0,1.0,2.0,1.0]
print(floatkeys.uniq,floatkeys.freq,floatkeys.group{_})
texts=["hi","","again"]
print(texts.filter{_},texts.any{_},texts.all{_},texts.count{_},texts.find{_})
print(floatkeys.filter{_},floatkeys.count{_},[[],[3],[]].find{_})
weight=0
for weightpart in [0.1,0.2]:weight+=weightpart
print(weight)
hours=3
originalhours=hours
for day in range(3):hours=hours+0.25
print(hours,originalhours)
stringmut(&w:str)=
 w="replacement"
 "after"
st="before"
st+=stringmut(&st)
print(st)
fresh(xs,n)=
 xs.push(n)
 xs
a1=[5]
a2=a1
a1=fresh(a1,2)
print(a1,a2)
type Tree=Node(left:Tree,v:int,right:Tree)|Leaf
echoShape(item)=item
print(echoShape(1),echoShape("text"),echoShape([1,2]),echoShape((1,true)))
markers=[true,true]
digits=[1,0,1]
markers[digits.pop]=digits==digits.rev
print(markers,digits)
digits[0],digits[1]=digits[1],digits[0]
print(digits)
step=7
scaleBy={_+step}
step=11
ops=[scaleBy,{_*2}]
print(scaleBy(3),ops[0](5),ops[1](5))
makeProjector(offset)={j->j+offset}
print(makeProjector(3)(4),[1,2].map(scaleBy))
ratioCheck(n)=n==0?Err("division by zero"):10//n
print(ratioCheck(2),ratioCheck(0))
type Failure=Absent(value:str)|Stale
labelOf(n):int!Failure=n==0?Err(Absent("key")):n
print(labelOf(0),labelOf(4))
tree=Node(Leaf,4,Leaf)
print(tree,Leaf)
match tree:
 Node(firstNode,middleNode,finalNode):print(firstNode,middleNode,finalNode)
 Leaf:print("empty")
match [("a",2),("b",3)]:
 [("a",part1),(_,part2)]:print(part1+part2)
 _:print("unexpected")
"""

REJECT = [
    ('type Earlier(key)\nxs:[Earlier]=[]\nprint(xs.any{_.key=="x"})\nxs.push(Earlier(2))',
     b"field `key` of `Earlier`: expected str but found int"),
    ('if (1,2):print(1)', b"a condition must be bool"),
    ('while (1,2):break', b"a condition must be bool"),
    ('print((1,2)?2:3)', b"a condition must be bool"),
    ('x=3\nx+=float(x)', b"this int variable cannot take a float"),
    ('x=3\ny=[0,1].map{_+x}\nx+=0.5', b"this int variable cannot take a float"),

    ("row=[1]\npeek()=row[0]\nchange(&v:[int])=v.push(peek())\nchange(&row)", b"`change` can run `peek`, and `peek` reads the top-level variable `row`"),

    ('print(1.25 & 3)', b"`&` needs integers, not float"),
    ('print([3][1.5])', b"expected i"),
    ("return", b"return outside a function"),
    ('print(int("5")??"none")', b"the fallback after `??`: expected int but found str"),
    ('f(x)=x*2\nprint(f(3)?)', b"`?` needs something that can fail, but this is int"),
    ("xs=[]\nprint(xs[0].len)", b"cannot infer the type of this expression"),
    ("xs=[]\nxs.push(xs)", b"cannot infer the type of this expression"),
    ('xs=[]\nxs.push(3)\nxs.push("a")', b"expected int but found str"),
    ('m={}\nm[1]=2\nm["a"]=3', b"expected i"),
    ("add(xs,v)=xs.push(v)\nys=[]\nadd(ys,1)\nprint(ys)",
     b"`add` changes `xs` but never reads it: `xs` is its own copy, so the change is lost when `add` returns"),
    ("xs=[print(1)]", b"a list cannot hold `()`, which is no value"),
    ("x:u8=1\nprint(-x)", b"u8 has no negative values"),
    ("square(n)=x=n*n\nsquare(2)", b"`square` ends by setting `x`"),
    ("f()=\n break\nf()", b"`break`/`continue` outside a loop"),
    ("f(x:int):int=\n if x>2:return 4\nprint(f(3))", b"`f` returns nothing here but int elsewhere"),
    ("f(x:int):bool=\n if x>0:return true\n else:return 2\nprint(f(1))", b"expected b"),
    ("f(&x:int):int=\n x+=1\n x\nprint(f(&1))", b"`&` needs a variable or a part of one"),
]


def verify(root: Path, stages: Path, engine: Path, normal: Path, env):
    out = stages / "standalone-controls"
    out.mkdir()

    def run(*args, code=0, data=b"", cwd=out):
        p = subprocess.run(args, env=env if args[0] != normal else None,
                           cwd=cwd, input=data, capture_output=True, timeout=90)
        if p.returncode != code:
            raise RuntimeError(f"{args}: {p.returncode}, expected {code}: {p.stderr[:512]!r}")
        return p

    sample = out / "checks.th"
    sample.write_text(PROGRAM, encoding="utf-8")
    reference = run(normal, "run", "--v1", sample).stdout
    src = run(engine, "emit-c", "--v1", sample).stdout
    run("gcc", "-std=gnu11", "-DTHORN_DEBUG_ALLOC", "-DTHORN_PLAIN_MALLOC=1",
        "-I", root / "bootstrap", "-I", root / "compiler/runtime", "-x", "c", "-",
        "-lm", "-o", out / "program", data=src)
    if run(out / "program").stdout != reference:
        raise RuntimeError("standalone compiler diverged on value semantics")
    for source, message in REJECT:
        sample.write_text(source + "\n", encoding="ascii")
        run(normal, "check", "--v1", sample, code=1)
        rejected = run(engine, "emit-c", "--v1", sample, code=101)
        if message not in rejected.stderr or rejected.stdout:
            raise RuntimeError(f"expected {message!r}, not {rejected.stderr!r}")
    # Application roots, not otherwise uninstantiated function bodies,
    # determine reachability. Appending a call must expose the error.
    for decl, use in [("f()=not_present()", "f()"), ("f(p:int)=not_present(p)", "f(1)"),
                      ("f(p:Missing)=p", "f(1)")]:
        sample.write_text(decl + "\nprint(3)\n", encoding="ascii")
        run(normal, "check", "--v1", sample)
        run(engine, "emit-c", "--v1", sample)
        sample.write_text(decl + "\n" + use + "\n", encoding="ascii")
        run(normal, "check", "--v1", sample, code=1)
        run(engine, "emit-c", "--v1", sample, code=101)
    # Prevent passing a known negative solely because an earlier feature
    # is unsupported. Compare the exact primary line and message; the
    # standalone human renderer has a different prefix. Full JSON parity is checked separately.
    diagnostics = [
        "fail/cannot_infer", "fail/infinite_type", "v1/fail/ok_is_builtin","fail/pattern_global","fail/compare_fn","v1/fail/field_or_function","v1/fail/fn_unknown_params",
        "fail/arity", "fail/argument_of_nothing", "v1/fail/method_ambiguous",
        "v1/fail/fn_call_arity", "v1/fail/fn_param_type", "v1/fail/fn_type_arity",
        "v1/fail/fn_type_result", "v1/fail/literal_list_stored",
        "v1/fail/lost_change_field", "v1/fail/lost_store_check", "v1/fail/match_not_fallible",
        "v1/fail/module_missing", "v1/fail/ref_fn_value", "v1/fail/stored_literal_is_int",
        "v1/fail/unit_binding",
        "v1/fail/ref_missing", "v1/fail/ref_not_inout", "v1/fail/ref_widen",
        "v1/fail/literal_argument_range", "v1/fail/literal_list_range",
        "v1/fail/compound_narrow", "v1/fail/narrowing_needs_conversion",
        "v1/fail/mixed_number_types", "v1/fail/mixed_int_float", "v1/fail/negate_unsigned",
        "v1/fail/literal_range", "v1/fail/float_literal_range", "v1/fail/unsigned_literal_negative",
        "v1/fail/while_condition_break", "v1/fail/while_condition_continue",
        "v1/fail/lost_change", "v1/fail/lost_store", "v1/fail/lost_store_param",
        "v1/fail/float_literal_infinite", "fail/assign_global", "v1/fail/ref_global_in_fn",
        "v1/fail/try_on_plain", "v1/fail/fallback_type", "v1/fail/discarded_result",
    ]
    for test in diagnostics:
        item = root / "tests" / (test + ".th")
        ref = run(normal, "check", "--v1", "--diagnostic-format", "json", item, code=1)
        first = json.loads(ref.stdout)["diagnostics"][0]
        line = first["span"]["start"]["line"]
        expected = f"{item.stem}:{line}: {first['message']}\n".encode()
        rejection = run(engine, "emit-c", "--v1", item, code=101)
        if rejection.stdout or not rejection.stderr.endswith(expected):
            raise RuntimeError(f"{item}: expected {expected!r}, not {rejection.stderr!r}")
    print(f"Exact diagnostic primary controls: {len(diagnostics)}", flush=True)
    # The fixed-width path must detect the overflow, not print 300.
    sample.write_text("xs:[u8]=[200,100]\nprint(xs[0]+xs[1])\n", encoding="ascii")
    src = run(engine, "emit-c", "--v1", sample).stdout
    run("gcc", "-std=gnu11", "-DTHORN_PLAIN_MALLOC=1", "-I", root / "bootstrap",
        "-I", root / "compiler/runtime", "-x", "c", "-", "-lm", "-o", out / "byte", data=src)
    if b"u8 overflow in +" not in run(out / "byte", code=101).stderr:
        raise RuntimeError("standalone byte addition did not trap")
    sample.write_text("x:u64=18446744073709551615\nprint(int(x))\n", encoding="ascii")
    for compiler in (normal, engine):
        err = run(compiler, "run", "--v1", sample, code=101).stderr
        if b"cannot convert 18446744073709551615 to int" not in err:
            raise RuntimeError("unchecked conversion of a high unsigned integer")
    # Run from inside a fresh project. Test should build but not execute
    # main, and a broken app or an empty test suite must not be green.
    run(engine, "new", "reviewed")
    project = out / "reviewed"
    if run(engine, "run", "--", "Vega", cwd=project / "src").stdout != b"Hello, Vega!\n":
        raise RuntimeError("could not run the enclosing project")
    app = project / "src/main.th"
    app.write_text("exit(3)\n")
    run(engine, "test", cwd=project)
    app.write_text("print(missing_variable)\n")
    if b"missing_variable" not in run(engine, "test", cwd=project, code=101).stderr:
        raise RuntimeError("test did not check the app")
    app.write_text("print(3)\n")
    tests = project / "tests"
    (tests / "nested").mkdir()
    (tests / "greeting.th").rename(tests / "nested/greeting.th")
    if b"no tests" not in run(engine, "test", cwd=project, code=1).stderr:
        raise RuntimeError("test accepted an empty suite")
    print("Standalone semantic controls passed", flush=True)
