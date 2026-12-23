// C functions
#[cfg(not(feature = "rust_only"))]
mod c;
// Stuff for csvs
mod io;
// Sensors that are read with rust code
#[cfg(any(test, not(feature = "no_pi")))]
mod bme280;
#[cfg(any(test, not(feature = "no_pi")))]
mod dht11;
#[cfg(any(test, not(feature = "no_pi")))]
mod rain_gauge;
#[cfg(not(feature = "no_pi"))]
mod sensor_tests;
// Used for multithreading and data collection
#[cfg(not(feature = "no_pi"))]
use std::{thread, time, sync::{Arc, Mutex}};

// Manages files and has the Data type
use crate::io::{csvmanager::csvmanager, data::Data};
// We basically have a rust storage backend for managing data but tons of c code for interacting with sensors and wiringPi
// To individually compile a c file that uses wiringPi make sure to use the -l wiringPi flag

// To install wiring pi use wget https://github.com/WiringPi/WiringPi/releases/download/3.18/wiringpi_3.18_arm64.deb
// Then use sudo apt install ./[filename]
// Wiringpi is only build for arm so it will have to be tested on the pi

// This program polls the instruments every DATA_FREQUENCY seconds and should take battery life into account
// Writing to files will not use buffered writes, so every row is saved right away
fn main() {
    // let headers: Vec<String> = vec![String::from("Temp"), String::from("Coolness")];
    // let body: Vec<Vec<String>> = vec![
    //     vec![String::from("Nice"), String::from("and Cool")],
    //     vec![String::from("Really"), String::from("Cool")],
    // ];
    // let mut mycsv = crate::io::csv::csv::new(headers, body);
    // let _ = mycsv.save_to_file("data/my.csv");
    // let _ = mycsv.write_new_row(
    //     "data/my.csv",
    //     vec![String::from("really"), String::from("really")],
    // );
    #[cfg(test)]
    {
        let headers: Vec<String> = vec![
            String::from("Tempurature"),
            String::from("Humidity"),
            String::from("Air Pressure"),
            String::from("Wind Speed (m/s)"),
            String::from("Rain (mm)")
        ];
        let mut csvman = csvmanager::new(headers);
        csvman.give_data(Data::Tempurature(1.0));
        csvman.give_data(Data::Humidity(2.0));
        csvman.give_data(Data::AirPressure(3.0));
        csvman.give_data(Data::WindSpeed(4.0));
        csvman.give_data(Data::Rain(5.0));
    }
    #[cfg(not(feature = "rust_only"))]
    {
        c_tests()
    }
    #[cfg(not(feature = "no_pi"))]
    {
        let args: Vec<String> = std::env::args().skip(1).collect();
        if !args.is_empty() {
            return sensor_tests::run(&args);
        }
        pi_data();
    }
}

// Seconds between two rows in the csv. It has to be more than wind_speed::MEASURE_SECONDS
#[cfg(not(feature = "no_pi"))]
const DATA_FREQUENCY: u64 = 20;

#[cfg(not(feature = "no_pi"))]
fn pi_data() {
    // Set up headers, in the same order as the column numbers in io/data.rs
    let headers: Vec<String> = vec![
        String::from("Tempurature (C°)"),
        String::from("Humidity (%)"),
        String::from("Air Pressure (hPa)"),
        String::from("Wind Speed (m/s)"),
        String::from("Rain (mm)")
    ];
    // The csv manager instance
    let csvman: Arc<Mutex<csvmanager>> = Arc::new(Mutex::new(csvmanager::new(headers)));
    // Do this before the threads start, wiringPi can't be set up by two threads at once
    rain_gauge::setup();
    // Handles for threads
    let mut handles = vec![];
    // Wind speed
    {
        let csvman_clone = Arc::clone(&csvman);
        let handle = thread::spawn(
            move || {
                loop {
                    let value = c::wind_speed::get_wind_speed();
                    #[cfg(debug_assertions)]
                    {
                        println!("Speed: {}", value.windspeed);
                    }
                    // Make sure to only keep the lock for as little as possible
                    {
                        let mut man = csvman_clone.lock().expect("Couldn't obtain mutex lock");
                        man.give_data(Data::WindSpeed(value.windspeed));
                    }
                    // Measuring already took some of the time, so only wait for the rest to keep the rate consistent
                    thread::sleep(time::Duration::from_secs(DATA_FREQUENCY - c::wind_speed::MEASURE_SECONDS));
                }
            }
        );
        handles.push(handle);
    }
    // BME280
    // Tempurature
    // Humidity
    // Air Pressure
    {
        let csvman_clone = Arc::clone(&csvman);
        let handle = thread::spawn(
            move || {
                loop {
                    // If the sensor fails, save empty cells and try again next time
                    let reading = bme280::read_station_sensor().unwrap_or_else(|e| {
                        eprintln!("BME280 reading failed: {}", e);
                        bme280::Reading { temperature: f64::NAN, humidity: f64::NAN, pressure: f64::NAN }
                    });
                    {
                        let mut man = csvman_clone.lock().expect("Couldn't obtain mutex lock");
                        man.give_data(Data::Tempurature(reading.temperature));
                        man.give_data(Data::Humidity(reading.humidity));
                        man.give_data(Data::AirPressure(reading.pressure));
                    }
                    // Wait for the next reading
                    thread::sleep(time::Duration::from_secs(DATA_FREQUENCY));
                }
            }
        );
        handles.push(handle);
    }
    // Rain
    {
        let csvman_clone = Arc::clone(&csvman);
        let handle = thread::spawn(
            move || {
                let mut counter = rain_gauge::TipCounter::new(rain_gauge::read_level());
                // Tips since the last time rain was given to the csv manager
                let mut tips = 0;
                let mut last_given = time::Instant::now();
                loop {
                    thread::sleep(rain_gauge::POLL_TIME);
                    if counter.tipped(rain_gauge::read_level(), time::Instant::now()) {
                        tips += 1;
                    }
                    if last_given.elapsed() >= time::Duration::from_secs(DATA_FREQUENCY) {
                        last_given = time::Instant::now();
                        let mut man = csvman_clone.lock().expect("Couldn't obtain mutex lock");
                        man.give_data(Data::Rain(f64::from(tips) * rain_gauge::MM_PER_TIP));
                        tips = 0;
                    }
                }
            }
        );
        handles.push(handle);
    }
    // Join all handles
    for handle in handles {
        handle.join().unwrap();
    }
}

#[cfg(not(feature = "rust_only"))]
fn c_tests() {
    #[cfg(debug_assertions)]
    {
        // println!("{}", c::add::add(1,2));
        println!("C time: {}", c::ctime::get_c_time());
    }
}
