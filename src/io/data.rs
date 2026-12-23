use crate::io::csvmanager::MatchIntoType;

// The column of each value in the csv, in the same order as the headers in main.rs
const TEMPERATURE_COLUMN: usize = 0;
const HUMIDITY_COLUMN: usize = 1;
const PRESSURE_COLUMN: usize = 2;
const WIND_SPEED_COLUMN: usize = 3;
const RAIN_COLUMN: usize = 4;

// More decimals than this would only be rounding noise
pub const RAIN_DECIMALS: usize = 3;

#[non_exhaustive]
pub enum Data {
    Tempurature(f64),
    Humidity(f64),
    AirPressure(f64),
    WindSpeed(f64),
    // Rain in mm since the last time it was given
    Rain(f64)
}

// A failed reading is given as NaN and saved as an empty cell
fn to_cell(value: f64) -> String {
    if value.is_nan() {
        String::new()
    } else {
        value.to_string()
    }
}

// Consumes data to give to csvmanager
impl MatchIntoType for Data {
    fn match_into_type(self) -> (String, usize) {
        match self {
            Self::Tempurature(v) => (to_cell(v), TEMPERATURE_COLUMN),
            Self::Humidity(v) => (to_cell(v), HUMIDITY_COLUMN),
            Self::AirPressure(v) => (to_cell(v), PRESSURE_COLUMN),
            Self::WindSpeed(v) => (to_cell(v), WIND_SPEED_COLUMN),
            Self::Rain(v) => (format!("{:.1$}", v, RAIN_DECIMALS), RAIN_COLUMN),
        }
    }
    fn adds_up(&self) -> bool {
        matches!(self, Self::Rain(_))
    }
}
