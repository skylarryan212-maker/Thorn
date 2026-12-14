use strategy::{adjust, burn::Stint, report as crew};

#[test]
fn baseline() {
    assert_eq!(
        Stint {
            start: 12000,
            finish: 5400
        }
        .estimate(650),
        7250
    );
    assert_eq!(crew::summary("Vega", 12000, 5400, 650), "Vega: 7300 mL");
    assert_eq!(adjust::pad(50), 100);
    assert_eq!(
        Stint {
            start: 410,
            finish: 200
        }
        .estimate(10),
        220
    );
}
