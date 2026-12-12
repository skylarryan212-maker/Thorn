//! A bounded decimal row may be formatted straight into scratch storage.
//! Only the body of the program is eligible; no recursion or escaping data.
use super::*;

enum Piece<'a> {
    Lit(&'a str),
    Signed(&'a TExpr, usize, bool),
}

impl<'a> Gen<'a> {
    /// Check the whole print before emitting anything, including helpers.
    /// The ordinary formatter remains the single fallback.
    fn decimal_plan(&self, parts: &'a [TInterp]) -> Option<(usize, Vec<Piece<'a>>)> {
        let mut width: usize = 0;
        let mut padded = false;
        let mut row = vec![];
        for p in parts {
            let bytes = match p {
                TInterp::Lit(s) => {
                    row.push(Piece::Lit(s));
                    s.len()
                }
                TInterp::Val(v, spec) => {
                    if self.kind(v.ty) != TyKind::Int
                        || !matches!(v.kind, TExprKind::Local(_) | TExprKind::Int(_))
                    {
                        return None;
                    }
                    let (digits, zero) = if let Some(spec) = spec {
                        let f = crate::format::parse(spec).ok()?;
                        if !matches!(f.ty, 'd' | '\0')
                            || f.sign != '-'
                            || f.align != '\0'
                            || f.fill != ' '
                            || f.comma
                            || f.precision.is_some()
                            || f.width > 128
                        {
                            return None;
                        }
                        (f.width, f.zero)
                    } else {
                        (0, false)
                    };
                    padded |= digits > 0;
                    row.push(Piece::Signed(v, digits, zero));
                    // Decimal signed i64: at most 19 digits plus the minus.
                    digits.max(20)
                }
            };
            width = width.checked_add(bytes)?;
            if width > 512 {
                return None;
            }
        }
        padded.then_some((width, row))
    }

    pub(super) fn print_decimal_row(&mut self, fx: &mut Fx<'a>, arg: &'a TExpr) -> bool {
        let TExprKind::Interp(parts) = &arg.kind else {
            return false;
        };
        if !fx.is_main {
            return false;
        }
        let Some((capacity, row)) = self.decimal_plan(parts) else {
            return false;
        };
        if self.lazy_done.insert("rt_decimal_field".into()) {
            // The runtime already handles INT64_MIN and returns the byte count;
            // it never writes an extra terminator. Move only a bounded suffix.
            self.helpers += r#"
static size_t rt_decimal_field(char *dst, int64_t v, size_t width, bool zero) {
    size_t n = (size_t)rt_fmt_i64(dst, v);
    if (n >= width) return n;
    size_t pad = width - n;
    size_t sign = zero && v < 0;
    memmove(dst + sign + pad, dst + sign, n - sign);
    memset(dst + sign, zero ? '0' : ' ', pad);
    return width;
}
"#;
        }
        fx.line("{ /* bounded decimal row */");
        fx.indent += 1;
        fx.line(&format!("char dec_row[{capacity}]; size_t dec_n = 0;"));
        for p in row {
            match p {
                Piece::Lit("") => {}
                Piece::Lit(s) => fx.line(&format!(
                    "memcpy(dec_row + dec_n, \"{}\", {}); dec_n += {};",
                    c_escape(s),
                    s.len(),
                    s.len()
                )),
                Piece::Signed(v, width, zero) => {
                    let x = self.expr(fx, v);
                    fx.line(&format!(
                        "dec_n += rt_decimal_field(dec_row + dec_n, {}, {width}, {zero});",
                        x.c
                    ));
                }
            }
        }
        // Match print_str and builtin print: one write of the payload, then LF.
        fx.line("rt_write(dec_row, dec_n);");
        fx.line("rt_putc('\\n');");
        fx.indent -= 1;
        fx.line("}");
        true
    }
}
