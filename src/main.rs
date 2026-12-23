// C functions
#[cfg(not(feature = "rust_only"))]
mod c;
// Stuff for csvs
mod io;
// Used for multithreading and data collection
#[cfg(not(feature = "no_pi"))]
use std::{thread, time, sync::{Arc, Mutex}, process::Command};

// Manages files and has the Data type
use crate::io::{csvmanager::csvmanager, data::Data};
// We basically have a rust storage backend for managing data but tons of c code for interacting with sensors and wiringPi
// To individually compile a c file that uses wiringPi make sure to use the -l wiringPi flag

// To install wiring pi use wget https://github.com/WiringPi/WiringPi/releases/download/3.18/wiringpi_3.18_arm64.deb
// Then use sudo apt install ./[filename]
// Wiringpi is only build for arm so it will have to be tested on the pi

// This program is optimized for battery usage and will poll instruments every 5 min and should take
// Battery life into account
// Writing to files will not use buffered writes as every 5 min makes them worthless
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
            String::from("Wind Speed (m/s)")
        ];
        let mut csvman = csvmanager::new(headers);
        csvman.give_data(Data::Tempurature(1.0));
        csvman.give_data(Data::Humidity(2.0));
        csvman.give_data(Data::AirPressure(3.0));
        csvman.give_data(Data::WindSpeed(4.0));
    }
    #[cfg(not(feature = "rust_only"))]
    {
        c_tests()
    }
    #[cfg(not(feature = "no_pi"))]
    {
        pi_data();
    }
}

#[cfg(not(feature = "no_pi"))]
const DATA_FREQUENCY: u64 = 20;

#[cfg(not(feature = "no_pi"))]
fn pi_data() {
    // Set up headers
    let headers: Vec<String> = vec![
        String::from("Tempurature (C°)"),
        String::from("Humidity (%)"),
        String::from("Air Pressure (hPa)"),
        String::from("Wind Speed (m/s)")
    ];
    // The csv manager instance
    let csvman: Arc<Mutex<csvmanager>> = Arc::new(Mutex::new(csvmanager::new(headers)));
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
                    // 300 seconds is 5 minutes and it takes 10 seconds to measure so the rate stays consistent
                    thread::sleep(time::Duration::from_secs(DATA_FREQUENCY-10));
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
                    let (temperature, humidity, pressure) = read_bme280().unwrap_or_else(|e| {
                        eprintln!("BME280 reading failed: {}", e);
                        (f64::NAN, f64::NAN, f64::NAN)
                    });
                    {
                        let mut man = csvman_clone.lock().expect("Couldn't obtain mutex lock");
                        man.give_data(Data::Tempurature(temperature));
                        man.give_data(Data::Humidity(humidity));
                        man.give_data(Data::AirPressure(pressure));
                    }
                    // Wait for the next reading
                    thread::sleep(time::Duration::from_secs(DATA_FREQUENCY));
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

// Runs the python script, which prints temperature, humidity and pressure on separate lines
#[cfg(not(feature = "no_pi"))]
fn read_bme280() -> Result<(f64, f64, f64), String> {
    let command = Command::new("./python/python/bin/python")
        .arg("./python/BME-clean.py")
        .output()
        .map_err(|e| format!("couldn't run ./python/python/bin/python: {}", e))?;
    if !command.status.success() {
        return Err(String::from_utf8_lossy(&command.stderr).trim().to_string());
    }
    let output = String::from_utf8_lossy(&command.stdout);
    let values: Vec<f64> = output.lines().filter_map(|line| line.trim().parse().ok()).collect();
    match values[..] {
        [temperature, humidity, pressure] => Ok((temperature, humidity, pressure)),
        _ => Err(format!("unexpected output: {:?}", output)),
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
