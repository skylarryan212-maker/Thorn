use trackscale as units;

pub fn burned(start: i64, finish: i64) -> i64 {
    units::nonnegative(start - finish)
}

pub fn reserve(reserve: i64) -> i64 {
    units::nonnegative(reserve)
}
