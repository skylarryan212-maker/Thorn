# Phase 3: memory

**Decision.** Values never alias, as in v0. Assignment, argument passing and storing copy a value in
O(1) through a reference count; changing a value that something else also holds copies it first
(copy-on-write); a value with one owner changes in place. There is no null, no pointer and no
garbage collector, and every value is freed when its last owner lets go. v1 adds one way to change a
caller's value, the `&` parameter. Read-only parameters cost no reference counting. Shared mutable
structures use indexes into lists for now. Allocation control and unsafe code are deferred, with the
constraints below so that they stay possible. Prototype behind `--v1`, commit `ada14f8`.

## Changing a caller's value: `&` parameters

```
add(&xs,v)=xs.push(v)      # changes the caller's list
add(&ys,1)                 # the call says which variable changes
ys.add(1)                  # the same call, written as a method
move(&ps[i].pos,d)         # any place: a variable, an element, a field
```

v0 had two problems here. A function that changes a parameter changes its own copy, so the change
is silently lost, which is the opposite of what a model used to Python's shared lists expects. The
workaround `xs=add(xs,v)` copied the whole list on every call, because the caller still held it,
so a loop of such calls was quadratic.

The rules keep "values never alias" true, and the compiler enforces all of them with an error that
names the fix (`tests/v1/fail/ref_*`, `lost_change*`):

- The call site marks every `&` argument, or uses the method form. Leaving the mark out, or adding it
  where the function changes nothing, is an error.
- The same variable cannot be passed with `&` twice (`swap(&p,&p)`). A function that reads a
  top-level variable, itself or through anything it calls, cannot receive that variable with `&`.
  Functions cannot assign top-level variables at all (a v0 rule), so they cannot pass them with `&`
  either. So the callee never sees a value half-changed: the idea of Swift's exclusivity rule,
  checked entirely at compile time.
- A function that changes a plain parameter it never reads, and returns nothing, is an error ("the
  change is lost"), with the `&` fix.
- A function with `&` parameters cannot be a function value, because a call through a function
  value would have to check these rules at run time.

Under these rules a `&` parameter behaves as copy-in, copy-out (Swift's `inout`, Hylo's mutable value
semantics), but it is implemented as an update in place.

| Alternative (probe: change the caller's list through a helper) | Tokens |
|---|---:|
| `&` parameter, method call | 14.86 |
| `&` parameter, `&` argument | 15.71 |
| `mut` parameter, plain call | 16.14 |
| `inout` parameter, `&` argument | 16.71 |
| Python, reference semantics | 19.0 |
| v0, return and reassign | 19.71 |
| Swift `inout` | 29.29 |
| Rust `&mut` | 32.14 |

A `mut` parameter with a plain call costs only 0.4 tokens more, but the call would not show which
variable changes. A reader of the call, model or person, would have to look up the callee. Rust's
ownership and borrowing would give the strongest guarantees without counting, but at about twice
the tokens here. It would also bring lifetimes and borrow-checker errors into the spec and into
repairs, a cost this phase did not measure. It was not taken for v1; Phase 4 may still use its
analyses inside the compiler.

## Reference counting that the code does not ask for

- **Read-only parameters are borrowed.** A call passes the caller's reference without counting it,
  and the callee releases nothing (see the generated C for any function). A parameter that the
  function changes receives a reference of its own.
- **`x=f(..x..)` hands the value over** when `x` is used once in the call, v0 included, so the
  callee owns the only reference and changes it in place. Returned calls such as
  `f(xs,n)=...f(xs,n-1)` do the same, and returning an owned local moves it out.

Measured on the `inplace` pair in [phase3-runtime.md](../../bench/report/phase3-runtime.md):
building a 20,000-item list through a helper took 173.2 ms with main's compiler (v0, quadratic),
1.56 ms with this branch (v0) and 1.62 ms with `&` (v1). Measuring this also found a bug: a copied
string grew its capacity on every copy, and failed with "out of memory" after about 100 copies
(fixed in `5426034`).

Locals and loop variables still count: `for w in ws` takes a reference to each string. Removing
that traffic is Phase 4 work, with the candidates in the roadmap: precise counting and reuse in
place (Koka's Perceus) and inferring which references can be borrowed (Lean 4).

## Shared mutable structures

A graph, a scene or an entity list whose parts refer to each other is written as records in lists
with integer indexes into them, the arena pattern common in Rust. With `&` places, such a structure
is changed in place: `&g.nodes[i].edges`. v1 adds no reference type. A shared mutable box would
break "values never alias", needs weak references or a cycle collector, and must come with the
concurrency rules for sharing ([phase-3-concurrency.md](phase-3-concurrency.md)). It is deferred
until a flagship program needs identity that indexes cannot express, such as a GUI widget tree
with parent links.

## Deferred, with constraints

- **Allocation control** (arenas, allocator parameters as in Zig, a no-allocation mode) belongs to
  the real-time and embedded domains (Phase 7). What keeps it possible, as theory: memory is
  allocated only by known operations (constructors and the collection and string builtins), all
  visible in the typed IR, and every free is deterministic. So a checker could reject the allocating
  operations in a no-allocation mode. An arena could free its contents at once if no value escapes
  it; checking that is the hard part, and it is not designed yet.
- **Unsafe code and raw memory** come with C interop (Phase 5): raw pointers inside an `unsafe`
  boundary, with the rest of the language unchanged. Nothing in v1 reserves syntax for them yet.

## Costs

- **Spec:** +82 tokens (pinned mean) for `&`.
- **Run time:** none measured beyond noise. The 22 benchmark programs run at main's speed (geometric
  mean 1.000), and the v0 idiom it replaces became linear.
- **Pilot:** `&` was used once, by Haiku on 07-expressions, for the parser's cursor, correctly.
  Sonnet passed the cursor by value and returned it beside each parsed value.
