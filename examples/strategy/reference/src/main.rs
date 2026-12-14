use strategy::report as pit;

fn main() {
    println!("{}", pit::summary("Vega", 12000, 5400, 650));
    println!("{}", pit::summary("Aster", 10000, 9700, 120));
    println!("{}", pit::summary("North", 4600, 4900, 300));
}
