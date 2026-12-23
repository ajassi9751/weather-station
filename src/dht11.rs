// Reads a DHT11 temperature and humidity sensor. The station uses the BME280 instead,
// this is only for trying out a DHT11
#[cfg(not(feature = "no_pi"))]
use crate::c::wiring_pi::{self, HIGH, INPUT, LOW, OUTPUT};
#[cfg(not(feature = "no_pi"))]
use std::{
    thread::sleep,
    time::{Duration, Instant},
};

// Returns the temperature (C°) and humidity (%)
#[cfg(not(feature = "no_pi"))]
pub fn read(pin: i32) -> Result<(f64, f64), String> {
    wiring_pi::setup();
    // Ask for a reading by pulling the pin low for 20 ms
    wiring_pi::pin_mode(pin, OUTPUT);
    wiring_pi::digital_write(pin, LOW);
    sleep(Duration::from_millis(20));
    wiring_pi::digital_write(pin, HIGH);
    wiring_pi::pin_mode(pin, INPUT);
    // The sensor answers with one low and one high pulse, then sends 40 bits
    wait_while(pin, HIGH)?;
    wait_while(pin, LOW)?;
    wait_while(pin, HIGH)?;
    let mut bytes = [0u8; 5];
    for i in 0..40 {
        wait_while(pin, LOW)?;
        // A high pulse of about 27 us is a 0 and about 70 us is a 1
        let bit = wait_while(pin, HIGH)? > Duration::from_micros(48);
        bytes[i / 8] = bytes[i / 8] << 1 | u8::from(bit);
    }
    decode(bytes)
}

// Waits for the pin to change and returns how long that took
#[cfg(not(feature = "no_pi"))]
fn wait_while(pin: i32, level: i32) -> Result<Duration, String> {
    let start = Instant::now();
    while wiring_pi::digital_read(pin) == level {
        if start.elapsed() > Duration::from_millis(2) {
            return Err(String::from("no answer from the DHT11"));
        }
    }
    Ok(start.elapsed())
}

// The last byte is a checksum of the other four
fn decode(bytes: [u8; 5]) -> Result<(f64, f64), String> {
    let [humidity, humidity_tenths, temperature, temperature_tenths, check] = bytes;
    let sum = humidity
        .wrapping_add(humidity_tenths)
        .wrapping_add(temperature)
        .wrapping_add(temperature_tenths);
    if sum != check {
        return Err(format!("checksum doesn't match: {:?}", bytes));
    }
    Ok((
        f64::from(temperature) + f64::from(temperature_tenths) / 10.0,
        f64::from(humidity) + f64::from(humidity_tenths) / 10.0,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_and_checks_the_sum() {
        assert_eq!(decode([45, 0, 21, 3, 69]), Ok((21.3, 45.0)));
        assert!(decode([45, 0, 21, 3, 70]).is_err());
    }
}
