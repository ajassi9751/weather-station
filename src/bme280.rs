// Reads the BME280 directly over I2C, using the formulas from the Bosch datasheet
use std::io::{Error, ErrorKind, Read, Result, Write};
use std::{thread::sleep, time::Duration};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reading {
    pub temperature: f64, // C°
    pub humidity: f64,    // %
    pub pressure: f64,    // hPa
}

const CHIP_ID: u8 = 0x60;
const REG_CALIBRATION_1: u8 = 0x88;
const REG_CHIP_ID: u8 = 0xD0;
const REG_RESET: u8 = 0xE0;
const REG_CALIBRATION_2: u8 = 0xE1;
const REG_CTRL_HUM: u8 = 0xF2;
const REG_STATUS: u8 = 0xF3;
const REG_CTRL_MEAS: u8 = 0xF4;
const REG_DATA: u8 = 0xF7;

const STATUS_MEASURING: u8 = 0b1000;
const STATUS_COPYING_CALIBRATION: u8 = 0b0001;

// Opens an I2C device such as /dev/i2c-1 at the given address
#[cfg(not(feature = "no_pi"))]
pub fn open_i2c(bus: u8, address: u8) -> Result<std::fs::File> {
    use std::ffi::{c_int, c_ulong};
    use std::os::fd::AsRawFd;
    unsafe extern "C" {
        fn ioctl(fd: c_int, request: c_ulong, ...) -> c_int;
    }
    const I2C_SLAVE: c_ulong = 0x0703;
    let file = std::fs::File::options().read(true).write(true).open(format!("/dev/i2c-{}", bus))?;
    if unsafe { ioctl(file.as_raw_fd(), I2C_SLAVE, c_ulong::from(address)) } < 0 {
        return Err(Error::last_os_error());
    }
    Ok(file)
}

// The station's sensor is on bus 1 at address 0x76
#[cfg(not(feature = "no_pi"))]
pub fn read_station_sensor() -> Result<Reading> {
    read(&mut open_i2c(1, 0x76)?)
}

pub fn is_bme280<D: Read + Write>(device: &mut D) -> Result<bool> {
    Ok(read_registers::<1, D>(device, REG_CHIP_ID)?[0] == CHIP_ID)
}

// Takes one measurement, after which the sensor goes back to sleep by itself
pub fn read<D: Read + Write>(device: &mut D) -> Result<Reading> {
    if !is_bme280(device)? {
        return Err(Error::new(ErrorKind::NotFound, "the I2C device is not a BME280"));
    }
    device.write_all(&[REG_RESET, 0xB6])?;
    sleep(Duration::from_millis(10));
    wait_until_clear(device, STATUS_COPYING_CALIBRATION)?;
    let calibration = Calibration::new(
        &read_registers(device, REG_CALIBRATION_1)?,
        &read_registers(device, REG_CALIBRATION_2)?,
    );
    // 16x oversampling for everything and forced mode, which means measure once
    device.write_all(&[REG_CTRL_HUM, 0b101])?;
    device.write_all(&[REG_CTRL_MEAS, 0b101_101_01])?;
    // The datasheet says this takes at most 112.8 ms
    sleep(Duration::from_millis(115));
    wait_until_clear(device, STATUS_MEASURING)?;
    let data: [u8; 8] = read_registers(device, REG_DATA)?;
    Ok(calibration.convert(&data))
}

fn read_registers<const N: usize, D: Read + Write>(device: &mut D, register: u8) -> Result<[u8; N]> {
    let mut data = [0u8; N];
    device.write_all(&[register])?;
    device.read_exact(&mut data)?;
    Ok(data)
}

fn wait_until_clear<D: Read + Write>(device: &mut D, bit: u8) -> Result<()> {
    for _ in 0..50 {
        if read_registers::<1, D>(device, REG_STATUS)?[0] & bit == 0 {
            return Ok(());
        }
        sleep(Duration::from_millis(2));
    }
    Err(Error::new(ErrorKind::TimedOut, "the BME280 did not finish in time"))
}

// Factory values that are different for every sensor
struct Calibration {
    t: [f64; 3],
    p: [f64; 9],
    h: [f64; 6],
}

impl Calibration {
    fn new(a: &[u8; 26], b: &[u8; 7]) -> Calibration {
        let unsigned = |i: usize| f64::from(u16::from_le_bytes([a[i], a[i + 1]]));
        let signed = |i: usize| f64::from(i16::from_le_bytes([a[i], a[i + 1]]));
        // h4 and h5 are 12 bit numbers that share a byte
        let h4 = (i16::from(b[3] as i8) << 4) | i16::from(b[4] & 0x0F);
        let h5 = (i16::from(b[5] as i8) << 4) | i16::from(b[4] >> 4);
        Calibration {
            t: [unsigned(0), signed(2), signed(4)],
            p: [
                unsigned(6), signed(8), signed(10), signed(12), signed(14),
                signed(16), signed(18), signed(20), signed(22),
            ],
            h: [
                f64::from(a[25]),
                f64::from(i16::from_le_bytes([b[0], b[1]])),
                f64::from(b[2]),
                f64::from(h4),
                f64::from(h5),
                f64::from(b[6] as i8),
            ],
        }
    }

    // The floating point formulas from the datasheet, appendix 8.1
    fn convert(&self, data: &[u8; 8]) -> Reading {
        let raw_20_bits = |i: usize| f64::from(u32::from_be_bytes([0, data[i], data[i + 1], data[i + 2]]) >> 4);
        let raw_pressure = raw_20_bits(0);
        let raw_temperature = raw_20_bits(3);
        let raw_humidity = f64::from(u16::from_be_bytes([data[6], data[7]]));
        let [t1, t2, t3] = self.t;
        let [p1, p2, p3, p4, p5, p6, p7, p8, p9] = self.p;
        let [h1, h2, h3, h4, h5, h6] = self.h;

        let offset = raw_temperature / 131072.0 - t1 / 8192.0;
        let t_fine = (raw_temperature / 16384.0 - t1 / 1024.0) * t2 + offset * offset * t3;

        let v1 = t_fine / 2.0 - 64000.0;
        let v2 = v1 * v1 * p6 / 32768.0 + v1 * p5 * 2.0;
        let v2 = v2 / 4.0 + p4 * 65536.0;
        let v1 = (p3 * v1 * v1 / 524288.0 + p2 * v1) / 524288.0;
        let v1 = (1.0 + v1 / 32768.0) * p1;
        let pressure = (1048576.0 - raw_pressure - v2 / 4096.0) * 6250.0 / v1;
        let v1 = p9 * pressure * pressure / 2147483648.0;
        let v2 = pressure * p8 / 32768.0;
        let pressure = pressure + (v1 + v2 + p7) / 16.0;

        let v = t_fine - 76800.0;
        let scale = 1.0 + h3 / 67108864.0 * v;
        let humidity = (raw_humidity - (h4 * 64.0 + h5 / 16384.0 * v))
            * (h2 / 65536.0 * (1.0 + h6 / 67108864.0 * v * scale) * scale);
        let humidity = humidity * (1.0 - h1 * humidity / 524288.0);

        Reading {
            temperature: t_fine / 5120.0,
            humidity: humidity.clamp(0.0, 100.0),
            pressure: pressure / 100.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Behaves like the sensor: the data registers only hold a real measurement after one is started
    struct FakeSensor {
        chip_id: u8,
        measured: bool,
        register: u8,
    }

    impl Write for FakeSensor {
        fn write(&mut self, buf: &[u8]) -> Result<usize> {
            self.register = buf[0];
            match buf {
                [REG_RESET, 0xB6] => self.measured = false,
                [REG_CTRL_MEAS, value] => self.measured = value & 0b11 == 0b01,
                _ => {}
            }
            Ok(buf.len())
        }
        fn flush(&mut self) -> Result<()> {
            Ok(())
        }
    }

    impl Read for FakeSensor {
        fn read(&mut self, buf: &mut [u8]) -> Result<usize> {
            let data: Vec<u8> = match self.register {
                REG_CHIP_ID => vec![self.chip_id],
                REG_STATUS => vec![0],
                REG_CALIBRATION_1 => {
                    // The example calibration from the datasheet
                    let mut data = 27504u16.to_le_bytes().to_vec();
                    for value in [26435i16, -1000, 36477u16 as i16, -10685, 3024, 2855, 140, -7, 15500, -14600, 6000] {
                        data.extend(value.to_le_bytes());
                    }
                    data.extend([0, 75]);
                    data
                }
                REG_CALIBRATION_2 => vec![0x6A, 0x01, 0, 0x14, 0x05, 0, 30],
                REG_DATA if self.measured => vec![0x65, 0x5A, 0xC0, 0x7E, 0xED, 0x00, 0x75, 0x30],
                REG_DATA => vec![0x80, 0, 0, 0x80, 0, 0, 0x80, 0],
                other => panic!("unexpected register {:#x}", other),
            };
            buf.copy_from_slice(&data);
            Ok(buf.len())
        }
    }

    #[test]
    fn reads_a_finished_measurement() {
        let mut sensor = FakeSensor { chip_id: CHIP_ID, measured: false, register: 0 };
        let reading = read(&mut sensor).unwrap();
        // The values that Pimoroni's Python library gives for the same data
        assert!((reading.temperature - 25.08247793).abs() < 1e-6, "{:?}", reading);
        assert!((reading.pressure - 1006.53266776).abs() < 1e-6, "{:?}", reading);
        assert!((reading.humidity - 51.60392274).abs() < 1e-6, "{:?}", reading);
    }

    #[test]
    fn rejects_other_chips() {
        // 0x58 is a BMP280, which has no humidity sensor
        let mut sensor = FakeSensor { chip_id: 0x58, measured: false, register: 0 };
        assert!(read(&mut sensor).is_err());
    }
}
