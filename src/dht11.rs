// Reads a DHT11 temperature and humidity sensor. The station uses the BME280 instead,
// this is only for trying out a DHT11
#[cfg(not(feature = "no_pi"))]
use crate::c::wiring_pi::{self, HIGH, INPUT, LOW, OUTPUT};
#[cfg(not(feature = "no_pi"))]
use std::{
    thread::sleep,
    time::{Duration, Instant},
};

// How long the pin is pulled low to ask for a reading, the sensor needs at least 18 ms
#[cfg(not(feature = "no_pi"))]
const REQUEST_TIME: Duration = Duration::from_millis(20);
// A high pulse of about 27 us is a 0 and about 70 us is a 1, this is halfway
#[cfg(not(feature = "no_pi"))]
const ONE_BIT_MIN_TIME: Duration = Duration::from_micros(48);
// Every pulse is shorter than 0.1 ms, so after this long the sensor isn't answering
#[cfg(not(feature = "no_pi"))]
const PULSE_TIMEOUT: Duration = Duration::from_millis(2);

// An answer is the humidity, its tenths, the temperature, its tenths and a checksum
const ANSWER_BYTES: usize = 5;
#[cfg(not(feature = "no_pi"))]
const BITS_PER_BYTE: usize = 8;
const TENTHS: f64 = 10.0;

// Returns the temperature (C°) and humidity (%)
#[cfg(not(feature = "no_pi"))]
pub fn read(pin: i32) -> Result<(f64, f64), String> {
    wiring_pi::setup();
    // Ask for a reading by pulling the pin low
    wiring_pi::pin_mode(pin, OUTPUT);
    wiring_pi::digital_write(pin, LOW);
    sleep(REQUEST_TIME);
    wiring_pi::digital_write(pin, HIGH);
    wiring_pi::pin_mode(pin, INPUT);
    // The sensor answers with one low and one high pulse, then sends the bits
    wait_while(pin, HIGH)?;
    wait_while(pin, LOW)?;
    wait_while(pin, HIGH)?;
    let mut bytes = [0u8; ANSWER_BYTES];
    for i in 0..ANSWER_BYTES * BITS_PER_BYTE {
        wait_while(pin, LOW)?;
        // The length of the high pulse says if it is a 0 or a 1
        let bit = wait_while(pin, HIGH)? > ONE_BIT_MIN_TIME;
        // Bits arrive highest first, so move the earlier ones up
        bytes[i / BITS_PER_BYTE] = bytes[i / BITS_PER_BYTE] << 1 | u8::from(bit);
    }
    decode(bytes)
}

// Waits for the pin to change and returns how long that took
#[cfg(not(feature = "no_pi"))]
fn wait_while(pin: i32, level: i32) -> Result<Duration, String> {
    let start = Instant::now();
    while wiring_pi::digital_read(pin) == level {
        if start.elapsed() > PULSE_TIMEOUT {
            return Err(String::from("no answer from the DHT11"));
        }
    }
    Ok(start.elapsed())
}

// The last byte is a checksum, the lowest 8 bits of the sum of the other four
fn decode(bytes: [u8; ANSWER_BYTES]) -> Result<(f64, f64), String> {
    let [humidity, humidity_tenths, temperature, temperature_tenths, check] = bytes;
    let sum = humidity
        .wrapping_add(humidity_tenths)
        .wrapping_add(temperature)
        .wrapping_add(temperature_tenths);
    if sum != check {
        return Err(format!("checksum doesn't match: {:?}", bytes));
    }
    Ok((
        f64::from(temperature) + f64::from(temperature_tenths) / TENTHS,
        f64::from(humidity) + f64::from(humidity_tenths) / TENTHS,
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
