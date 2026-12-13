//! The library-v1 surface contains no Thorn layouts. Signatures come from
//! the resolved root instances, the same instances the ordinary backend emits.
use super::*;
use crate::check::CLibrary;

pub struct LibraryOutput {
    pub header: String,
    pub code: String,
    pub probe: String,
}

pub(super) struct Roots<'a> {
    prefix: &'a str,
    entries: &'a [(String, FnId)],
}

pub fn generate_library(
    library: CLibrary,
    src: &Source,
    name: &str,
    version: &str,
) -> LibraryOutput {
    let prefix = format!("th_{name}_v1");
    let p = &prefix;
    let upper = prefix.to_ascii_uppercase();
    let mut header = include_str!("../../runtime/thorn_library_api.h")
        .replace("$P", p)
        .replace("$U", &upper)
        .replace("$VERSION", version);
    let mut probe = format!("#include \"thorn.h\"\nint main(void) {{\n    {p}_handle *h = NULL;\n    {p}_buffer out = {{0}};\n    int64_t value = 0;\n    {p}_create(({p}_view){{0}}, &h);\n");
    for (name, id) in &library.entries {
        let ret = library.program.fns[*id as usize].ret;
        let (signature, argument) = if is_integer(&library.program.types, ret) {
            ("int64_t *value, ", "&value, ")
        } else {
            ("", "")
        };
        writeln!(
            header,
            "int {p}_call_{name}(const {p}_handle *input, {signature}{p}_buffer *out);"
        )
        .unwrap();
        writeln!(
            probe,
            "    {p}_call_{name}(h, {argument}&out);\n    {p}_release(&out);"
        )
        .unwrap();
    }
    header.push_str("#ifdef __cplusplus\n}\n#endif\n#endif\n");
    writeln!(probe, "    {p}_destroy(&h);\n    return 0;\n}}").unwrap();
    let roots = Roots {
        prefix: p,
        entries: &library.entries,
    };
    let code = emit(library.program, src, None, None, Some(roots));
    LibraryOutput {
        header,
        code,
        probe,
    }
}

fn is_integer(types: &TypeTable, result: Ty) -> bool {
    matches!(types.result_parts(result), Some((Ty::INT, Ty::STR)))
}

impl Gen<'_> {
    pub(super) fn export_wrappers(&self, roots: Roots<'_>, set_files: &str) -> String {
        let p = roots.prefix;
        let upper = p.to_ascii_uppercase();
        let mut c = include_str!("../../runtime/thorn_library.h")
            .replace("$P", p)
            .replace("$U", &upper)
            .replace("$SET_FILES", set_files);
        for (name, id) in roots.entries {
            let f = &self.fns[*id as usize];
            let integer = is_integer(&self.t, f.ret);
            let (arg, check) = if integer {
                ("int64_t *value, ", "!value || ")
            } else {
                ("", "")
            };
            let input = if self.consumed[*id as usize][0] {
                "retain_str(input->value)"
            } else {
                "input->value"
            };
            let discard = if integer {
                "if (!result.ok) release_str(result.u.e);"
            } else {
                "release_str(result.ok ? result.u.v : result.u.e);"
            };
            writeln!(
                c,
                "
int {p}_call_{name}(const {p}_handle *input, {arg}{p}_buffer *out) {{
    if (!input || {check}!out || out->data || out->len) return {upper}_INVALID_ARGUMENT;
    library_numbers scope = {{0}};
    if (!library_numbers_enter(&scope)) return {upper}_LOCALE;
    {} result = {}({input});
    if (!library_numbers_leave(&scope)) {{
        {discard}
        return {upper}_LOCALE;
    }}
    if (!result.ok) return library_copy(false, result.u.e, out);",
                self.cty(f.ret),
                f.name
            )
            .unwrap();
            if integer {
                writeln!(c, "    *value = result.u.v;\n    return {upper}_OK;\n}}").unwrap();
            } else {
                c.push_str("    return library_copy(true, result.u.v, out);\n}\n");
            }
        }
        c
    }
}
