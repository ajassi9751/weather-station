use crate::io::csvmanager::MatchIntoType;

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
            Self::Tempurature(v) => (to_cell(v), 0),
            Self::Humidity(v) => (to_cell(v), 1),
            Self::AirPressure(v) => (to_cell(v), 2),
            Self::WindSpeed(v) => (to_cell(v), 3),
            // More decimals than this would only be rounding noise
            Self::Rain(v) => (format!("{:.3}", v), 4),
        }
    }
    fn adds_up(&self) -> bool {
        matches!(self, Self::Rain(_))
    }
}
