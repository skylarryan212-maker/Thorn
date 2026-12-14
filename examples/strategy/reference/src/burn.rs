use pitfuel as fuel;

#[derive(Clone, Copy)]
pub struct Stint {
    pub start: i64,
    pub finish: i64,
}

impl Stint {
    pub fn estimate(self, reserve: i64) -> i64 {
        fuel::burned(self.start, self.finish) + fuel::reserve(reserve)
    }
}
