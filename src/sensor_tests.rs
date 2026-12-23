// Small programs for checking one sensor at a time, for example: cargo run -- bme280
use crate::c::{wind_speed, wiring_pi};
use crate::{bme280, dht11, rain_gauge};
use std::{thread::sleep, time::{Duration, Instant}};

// How often the BME280 is read
const BME280_INTERVAL: Duration = Duration::from_secs(1);
// How often to look at the wind sensor
const REFLECTOR_POLL_TIME: Duration = Duration::from_millis(1);
// The DHT11 needs a pause between readings
const DHT11_INTERVAL: Duration = Duration::from_secs(2);

const DHT11_DEFAULT_PIN: i32 = 22;
// The Pi's connector has GPIO 0 to 27
const HIGHEST_GPIO_PIN: u8 = 27;

// The graphs show this many readings, which is about a minute
const GRAPH_READINGS: usize = 60;
// Characters for the graphs, from the lowest value to the highest
const GRAPH_BARS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
// Smaller changes than this are only noise, so don't stretch them over the whole graph
const GRAPH_MIN_RANGE: f64 = 0.01;
// Terminal codes that erase everything and move the cursor to the top left
const CLEAR_TERMINAL: &str = "\x1b[2J\x1b[H";

// Exit code for wrong arguments, the same as most command line programs use
const EXIT_WRONG_ARGUMENTS: i32 = 2;


const USAGE: &str = "Run without arguments to collect data, or check one sensor:
  bme280         print a reading every second
  bme280-graph   show the last minute of readings as graphs
  find-bme280    look for a BME280 on every I2C bus
  wind           measure the wind speed for 10 seconds
  reflector      show what the wind sensor sees, black or white
  rain           count the tips of the rain gauge, also for calibrating it
  dht11 [pin]    read a DHT11, on GPIO 22 unless you give another pin";

pub fn run(args: &[String]) {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["bme280"] => print_bme280(),
        ["bme280-graph"] => graph_bme280(),
        ["find-bme280"] => find_bme280(),
        ["wind"] => wind_speed::print_wind_speed(),
        ["reflector"] => print_reflector(),
        ["rain"] => print_rain(),
        ["dht11"] => print_dht11(DHT11_DEFAULT_PIN),
        ["dht11", pin] if pin.parse::<u8>().is_ok_and(|pin| pin <= HIGHEST_GPIO_PIN) => print_dht11(pin.parse().unwrap()),
        _ => {
            eprintln!("{}", USAGE);
            std::process::exit(EXIT_WRONG_ARGUMENTS);
        }
    }
}

fn print_bme280() {
    loop {
        match bme280::read_station_sensor() {
            Ok(r) => println!("{:.2} C°  {:.2} hPa  {:.2} %", r.temperature, r.pressure, r.humidity),
            Err(e) => eprintln!("BME280 reading failed: {}", e),
        }
        sleep(BME280_INTERVAL);
    }
}

fn graph_bme280() {
    let mut readings: Vec<bme280::Reading> = Vec::new();
    loop {
        match bme280::read_station_sensor() {
            Ok(reading) => {
                if readings.len() == GRAPH_READINGS {
                    readings.remove(0);
                }
                readings.push(reading);
                print!("{}", CLEAR_TERMINAL);
                print_graph("Temperature (C°)", readings.iter().map(|r| r.temperature).collect());
                print_graph("Humidity (%)", readings.iter().map(|r| r.humidity).collect());
                print_graph("Pressure (hPa)", readings.iter().map(|r| r.pressure).collect());
            }
            Err(e) => eprintln!("BME280 reading failed: {}", e),
        }
        sleep(BME280_INTERVAL);
    }
}

fn print_graph(name: &str, values: Vec<f64>) {
    let min = values.iter().copied().fold(f64::INFINITY, f64::min);
    let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    // The difference in value between one bar and the next
    let step = (max - min).max(GRAPH_MIN_RANGE) / (GRAPH_BARS.len() - 1) as f64;
    let graph: String = values.iter().map(|v| GRAPH_BARS[((v - min) / step) as usize]).collect();
    println!("{}: {:.2}  (lowest {:.2}, highest {:.2})\n{}\n", name, values[values.len() - 1], min, max, graph);
}

fn find_bme280() {
    let mut found = false;
    for bus in 0..=u8::MAX {
        if !std::path::Path::new(&format!("/dev/i2c-{}", bus)).exists() {
            continue;
        }
        for address in [bme280::ADDRESS_SDO_LOW, bme280::ADDRESS_SDO_HIGH] {
            let result = bme280::open_i2c(bus, address).and_then(|mut device| bme280::is_bme280(&mut device));
            match result {
                Ok(true) => {
                    println!("Bus {}, address {:#x}: found a BME280", bus, address);
                    found = true;
                }
                Ok(false) => println!("Bus {}, address {:#x}: found something else", bus, address),
                Err(e) => println!("Bus {}, address {:#x}: {}", bus, address, e),
            }
        }
    }
    if !found {
        println!("No BME280 found. Check the wiring and that I2C is on in raspi-config");
    }
}

fn print_reflector() {
    wiring_pi::setup();
    wiring_pi::pin_mode(wind_speed::PIN, wiring_pi::INPUT);
    let mut last = None;
    loop {
        let level = wiring_pi::digital_read(wind_speed::PIN);
        if last != Some(level) {
            println!("{}", if level == wiring_pi::HIGH { "White" } else { "Black" });
            last = Some(level);
        }
        sleep(REFLECTOR_POLL_TIME);
    }
}

fn print_rain() {
    let name = |level| if level == wiring_pi::LOW { "low" } else { "high" };
    rain_gauge::setup();
    let start = rain_gauge::read_level();
    let mut counter = rain_gauge::TipCounter::new(start);
    let mut tips = 0;
    println!("The sensor is {}. Waiting for the bucket to tip...", name(start));
    loop {
        let level = rain_gauge::read_level();
        if counter.tipped(level, Instant::now()) {
            tips += 1;
            println!("Tip {}, the sensor is {}: {:.3} mm of rain", tips, name(level), f64::from(tips) * rain_gauge::MM_PER_TIP);
        }
        sleep(rain_gauge::POLL_TIME);
    }
}

fn print_dht11(pin: i32) {
    loop {
        match dht11::read(pin) {
            Ok((temperature, humidity)) => println!("{:.1} C°  {:.1} %", temperature, humidity),
            Err(e) => eprintln!("DHT11 reading failed: {}", e),
        }
        sleep(DHT11_INTERVAL);
    }
}
