# Phase 3: modules

**Decision.** A file is a module. `use geo` loads `geo.th` from the main file's folder; `use
util.text` loads `util/text.th`; `use util.text as t` names it `t`. Other files name a module's
things with the module's name: `geo.area(c)`, `geo.Circle(1.0)`, `geo.ORIGIN`. A name that starts
with `_` is private to its module. A module holds definitions and top-level values and runs
nothing else, and only the module itself can change its values. Its values are set before the main
file runs, each module after the modules it uses, and modules cannot use each other in a cycle. The
functions of the module that defines a type are that type's methods everywhere (`c.area`).
Prototype behind `--v1`, commit `b5ce47c`.

## Alternatives, measured

| Alternative (probe: import a module and call one of its functions) | Tokens |
|---|---:|
| `use`, then unqualified names | 9.43 |
| `use`, then qualified names (chosen) | 10.71 |
| Python `import` | 11.57 |
| Python `from … import` | 12.29 |
| Rust `use`, Go `import` | 13.43 |

- **Qualified names** cost about one token more per use than importing names into the file. In
  exchange, two modules can define the same name without a clash, and a reader sees at each use
  which module a name comes from, without searching the `use` lines. Models read code more often
  than they write it, so locality won over the token.
- **Privacy by a `_` prefix** costs 7.86 tokens in the probe, against 8.43 for a `priv` keyword.
  Marking public names with `pub` costs least in the probe (7.43), but only because its snippet
  has no public definition: in a library, where most definitions are public, it costs a token on
  each. Python's `_` convention is also the one models know best.
- **Module bodies that run statements** (Python) would make importing a module do work in an
  order the reader must reconstruct. Only definitions and values are allowed, and values are set
  in dependency order.

## Prototype

A new pass (`compiler/src/modules.rs`) loads the files, gives each module's names its prefix
(`util.text.`), rewrites every reference and merges the files into one program. The checker and
the C backend still see a single program, so a one-file program means exactly what it did before.
Inside a module, every free name resolves to the module's own name or a builtin, never to a name of
the main file. A method call finds its function in the module that defines the receiver's type, and
`match` names an enum's variants without a prefix. In v1, a function whose first parameter has a
written type is a method of that type only, so a module can define `push(&s:Stack,x)` and still call
the builtin `s.items.push(x)`. Runtime errors carry program-wide line numbers, which the runtime maps
back to the module's file and line.

Tests: `tests/v1/run/modules` (a module in a folder, an alias, methods that travel with a type, a
module's value set from another module's value although the main file uses them in the other
order), eleven fail tests (a cycle, a missing file, a private name, a statement in a module, a module
used as a value, a change to another module's value, a module using the main file's names, unknown
names, modules and variants) and one panic test (a runtime error reported at the module's own file
and line).

## Deferred

- **Separate compilation.** The merge compiles the whole program every time. That is simple and
  keeps whole-program inference, but compile time grows with the program. The Phase 4 architecture
  review decides it, together with whether exported functions must then declare their types
  ([phase-3-types.md](phase-3-types.md)).
- **Packages**, a manifest, versions and a search path beyond the main file's folder belong to the
  build tool and package manager (Phase 5).

## Costs

- **Spec:** +122 tokens (pinned mean), one section.
- **Run time:** none. The merged program compiles to the same C as one file would.
- **Pilot:** both models split 06-stats-module into the requested module and main file correctly on
  the first try, from the spec alone.
