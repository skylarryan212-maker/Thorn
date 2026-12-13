# Thorn quick reference

Thorn is statically typed and compiled to native code. Its meaning is close to Python's, its syntax
is denser. Types are inferred. Values never alias: assignment, arguments and loops copy (cheaply).

## Syntax

- Indent blocks by **one space** per level. `:` opens a block or a one-line body (`if x>0:print(x)`);
  `;` separates statements; `#` starts a comment. No spaces around operators or after commas.
- Functions: `sq(x)=x*x`. A block body's last expression is the result:

  ```
  gcd(a,b)=
   while b:a,b=b,a%b
   a
  ```

  Annotate when inference needs it: `f(n:int,s:str):int!str=...`. Unannotated parameters are generic.
- `a.f(b)` means `f(a,b)` and `a.f` means `f(a)`. Lambdas: `{_*2}`, `{a,b->a+b}`; a trailing lambda is
  the last argument: `xs.map{_*2}`, `xs.fold(0){a,x->a+x}`.
- A `&` parameter changes the caller's variable: `add(&xs,v)=xs.push(v)`, called `add(&ys,1)` or
  `ys.add(1)`. Otherwise a function changes only its own copy.
- Operators: `c?a:b`, `|| && !`, `== != < > <= >= in !in`, `+ - * / // % **` (`/` gives a float, `//`
  floors), `x?` and `x??y` (Errors). `==` compares structurally; `<` orders tuples and lists.
- Statements: `x=1`, `x+=2`, `a,b=b,a`, `n,w=line.split` (exactly that many items), `p.x=3`,
  `m[k]+=1` and `m[k].push(x)` (a missing key starts at 0, "", []), `if`/`elif`/`else`, `while`,
  `for x in xs`, `for i,x in xs.enumerate`, `for k,v in m.items`, `break`, `continue`, `return x`.
- Functions can read top-level variables but not assign them.

## Types

`int` (64-bit; overflow is an error), `float`, `bool` (`true`, `false`), `str` (immutable;
`"x={x} {f:.2f} {n:>5} {s:<10} {n:03}"` interpolates with Python format specs; `{{` `}}` are braces),
lists `[1,2]`, maps `{"a":1}` (insertion-ordered), sets `set()`, tuples `(a,b)` with `t[0]`,
records `type P(x:int,name:str)` → `P(1,"a")`, `p.x`, enums `type S=Circle(r)|Dot`.
Write the type of an empty collection: `xs:[int]=[]`, `m:{str:[int]}={}`.

## Match

```
match v:
 Circle(r):3.14*r*r
 ["add",x]:x          # a list of exactly two items
 "a"|"b":0
 _:1
```

A match over an enum or result covers every variant; other matches need `_`. `match` and `if` blocks
give a value as a function's last statement or on the right of `=`.

## Errors

A function that can fail returns `T!E`, often `T!str`: `Ok(v)` or `Err(e)`; a plain value means `Ok`.

- `x?` returns `x`'s error from the current function at once.
- `x??y` gives `y` when `x` fails; also `??continue`, `??break`, `??return Err("...")`.
- `match r:` with arms `Ok(v):` and `Err(e):`.
- `int(s)`, `xs[i]`, `m[k]`, `read(p)` fail as `Err(str)` under `?`, `??` or `match`; otherwise they
  stop the program (exit 101) as bugs do. A result cannot be ignored.
- `?` in top-level code prints `FILE:LINE: error: MESSAGE` on stderr and exits with status 1.

## Builtins (functions or methods)

- I/O: `print(a,b)` (space-separated), `stdin`, `args`, `read(p)`, `write(p,s)`, `exit(n)`, `panic(m)`
- conversion: `int(x)`, `float(x)`, `str(x)`, `ord(c)`, `chr(n)`
- lists: `len push(x) pop insert(i,x) sum min max sort rev range(a,b) enumerate zip(ys) join(sep)
  find(x) count(x) uniq flat`, slices `xs[a:b]`, `xs[-1]`
- with a lambda: `map filter fold any all count sum min max find` (`find{f}` gives an index or -1),
  `sort{key}` (stable; `sort{(-_.n,_.name)}`), `group{key}` (map key → list); `freq` counts values
- strings: `split` (whitespace), `split(sep)`, `lines`, `words`, `trim`, `upper`, `lower`,
  `replace(a,b)`, `starts(p)`, `ends(p)`, `find(sub)`, `count(sub)`, `chars`, `isdigit`, `isalpha`,
  `isalnum`, `isspace`
- maps: `m[k]`, `get(k,default)`, `keys`, `values`, `items`, `pop(k)`; sets: `add(x)`, `remove(x)`, `in`

`sort`, `map`, `filter` and the like return new values; `push`, `pop`, `insert`, `add` and `remove`
change the variable, field or element they are called on.

## Modules and projects

`use geo` loads `geo.th` (`src/geo.th` in a project); its names are `geo.area`, `geo.Circle`. Names
starting with `_` are private; module values are constants. A project has `thorn.toml` and starts at
`src/main.th`; `args` holds the command-line arguments. Standard modules: `use std.files` (`text(p)?`,
`lines(p)?`, `save(p,s)?`), `std.path` (`join name parent extension`), `std.json` (`quote(s)` gives a
JSON string, `parse(s)?`), `std.strings` (`cut pad_left pad_right`), `std.math` (`clamp gcd mean`).

`thorn check` checks the program; `thorn run -- ARGS` runs it; `thorn build` writes `target/NAME`;
`thorn test` runs each `tests/*.th` as a program that can `use` the project's modules and fails on a
panic or nonzero exit; `thorn fmt` formats.
