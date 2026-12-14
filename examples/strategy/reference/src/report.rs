use crate::{adjust as sensor, burn as model};

pub fn summary(car: &str, start: i64, finish: i64, reserve: i64) -> String {
    let stint = model::Stint { start, finish };
    let forecast = stint.estimate(reserve);
    let operation = model::Stint::estimate;
    assert_eq!(forecast, operation(stint, reserve));
    format!("{car}: {} mL", sensor::pad(forecast))
}
