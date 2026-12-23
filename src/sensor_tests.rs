// Small programs for checking one sensor at a time, for example: cargo run -- bme280
use crate::c::{wind_speed, wiring_pi};
use crate::{bme280, dht11, rain_gauge};
use std::{thread::sleep, time::{Duration, Instant}};

const WIND_SENSOR_PIN: i32 = 18;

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
        ["dht11"] => print_dht11(22),
        ["dht11", pin] if pin.parse::<u8>().is_ok_and(|pin| pin < 28) => print_dht11(pin.parse().unwrap()),
        _ => {
            eprintln!("{}", USAGE);
            std::process::exit(2);
        }
    }
}

fn print_bme280() {
    loop {
        match bme280::read_station_sensor() {
            Ok(r) => println!("{:.2} C°  {:.2} hPa  {:.2} %", r.temperature, r.pressure, r.humidity),
            Err(e) => eprintln!("BME280 reading failed: {}", e),
        }
        sleep(Duration::from_secs(1));
    }
}

fn graph_bme280() {
    let mut readings: Vec<bme280::Reading> = Vec::new();
    loop {
        match bme280::read_station_sensor() {
            Ok(reading) => {
                if readings.len() == 60 {
                    readings.remove(0);
                }
                readings.push(reading);
                // Clear the terminal and draw again from the top
                print!("\x1b[2J\x1b[H");
                print_graph("Temperature (C°)", readings.iter().map(|r| r.temperature).collect());
                print_graph("Humidity (%)", readings.iter().map(|r| r.humidity).collect());
                print_graph("Pressure (hPa)", readings.iter().map(|r| r.pressure).collect());
            }
            Err(e) => eprintln!("BME280 reading failed: {}", e),
        }
        sleep(Duration::from_secs(1));
    }
}

fn print_graph(name: &str, values: Vec<f64>) {
    const BARS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let min = values.iter().copied().fold(f64::INFINITY, f64::min);
    let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let step = (max - min).max(0.01) / 7.0;
    let graph: String = values.iter().map(|v| BARS[((v - min) / step) as usize]).collect();
    println!("{}: {:.2}  (lowest {:.2}, highest {:.2})\n{}\n", name, values[values.len() - 1], min, max, graph);
}

fn find_bme280() {
    let mut found = false;
    for bus in 0..=u8::MAX {
        if !std::path::Path::new(&format!("/dev/i2c-{}", bus)).exists() {
            continue;
        }
        for address in [0x76, 0x77] {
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
    wiring_pi::pin_mode(WIND_SENSOR_PIN, wiring_pi::INPUT);
    let mut last = None;
    loop {
        let level = wiring_pi::digital_read(WIND_SENSOR_PIN);
        if last != Some(level) {
            println!("{}", if level == wiring_pi::HIGH { "White" } else { "Black" });
            last = Some(level);
        }
        sleep(Duration::from_millis(1));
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
        // The DHT11 needs a pause between readings
        sleep(Duration::from_secs(2));
    }
}
