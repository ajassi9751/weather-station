// The parts of wiringPi that rust code uses directly. Pins use the GPIO (BCM) numbers
mod c {
    use std::ffi::c_int;
    unsafe extern "C" {
        pub fn wiringPiSetupGpio() -> c_int;
        pub fn pinMode(pin: c_int, mode: c_int);
        pub fn digitalRead(pin: c_int) -> c_int;
        pub fn digitalWrite(pin: c_int, value: c_int);
        pub fn pullUpDnControl(pin: c_int, pud: c_int);
    }
}

// These values are from wiringPi.h
pub const LOW: i32 = 0;
pub const HIGH: i32 = 1;
pub const INPUT: i32 = 0;
pub const OUTPUT: i32 = 1;
const PUD_UP: i32 = 2;

pub fn setup() {
    unsafe { c::wiringPiSetupGpio(); }
}

pub fn pin_mode(pin: i32, mode: i32) {
    unsafe { c::pinMode(pin, mode); }
}

pub fn digital_read(pin: i32) -> i32 {
    unsafe { c::digitalRead(pin) }
}

pub fn digital_write(pin: i32, value: i32) {
    unsafe { c::digitalWrite(pin, value); }
}

// Makes an input read high while nothing is pulling it low
pub fn pull_up(pin: i32) {
    unsafe { c::pullUpDnControl(pin, PUD_UP); }
}
