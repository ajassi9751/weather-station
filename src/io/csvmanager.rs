#[cfg(not(feature = "rust_only"))]
use crate::c::ctime::get_c_time;
use crate::io::csv::csv;
use crate::io::data::RAIN_DECIMALS;
use chrono::{Datelike, Duration, Local};
use std::fs::{File, create_dir_all, metadata, read_to_string, rename, write};
use std::io::Write;

// The folder for the csv files, inside the folder the program is started from
const HOME_DIRECTORY: &'static str = "data/";
// Remembers the name of the csv that was used last
const MANAGER_FILE: &'static str = "csvmanager.txt";
// Csv files are named after the monday of their week, for example 2026-12-21.csv
const CSV_NAME_FORMAT: &'static str = "%Y-%m-%d.csv";
// The smallest csv that makes sense has one value and the date
const MIN_COLUMNS: usize = 2;

#[cfg(feature = "rust_only")]
fn get_c_time() -> String {
    String::from("Disable the rust_only feature for dates to work")
}

#[allow(non_camel_case_types, reason = "Again Csvmanager or CSVmanager wouldn't make sense becuase of the format name")]
#[derive(Debug, Clone, PartialEq)]
pub struct csvmanager {
    // Manages adding times and creating weekly csvs, as well as file paths
    currentcsv: csv,     // Holds the current csv
    rowque: Vec<Option<String>>, // Holds info to be put into the row, None until it arrives
    prevcsvpath: String,
}

impl csvmanager {
    // Creates a new csvmanager based on the headers you give it
    // It tries to read from a csvmanager.txt which gives it info about the last week the program was active
    // If that week is this week then it recovers the weeks file
    // If that fails it just ignores it and moves on as it will auto create the file later on
    // If the weeks don't match, it writes this week to the manager file
    pub fn new(mut headers: Vec<String>) -> csvmanager {
        create_dir_all(HOME_DIRECTORY).expect("Error creating the data folder");
        headers.push(String::from("Date and Time"));
        let mut temp_csv = csv::new_default();
        let vecsize = headers.len();
        let result = read_to_string(HOME_DIRECTORY.to_owned() + MANAGER_FILE);
        let mut contents = String::from("");
        let csvname = this_weeks_csv_name();
        if let Err(e) = add_missing_columns(&(HOME_DIRECTORY.to_owned() + &csvname), &headers) {
            eprintln!("Couldn't add new columns to {}: {}", csvname, e);
        }
        temp_csv.give_headers(headers);
        match result {
            Ok(v) => contents = v,
            Err(_) => {
                write(HOME_DIRECTORY.to_owned() + MANAGER_FILE, &csvname)
                    .expect("Error writing to file");
            }
        }
        #[cfg(debug_assertions)]
        {
            println!("contents: {}, csvname: {}", contents, csvname);
        }
        if contents == csvname && std::path::Path::new(&(HOME_DIRECTORY.to_owned()+&csvname)).exists() {
            // If it cant read the file, just give it a default body to be safe
            match temp_csv.parse_into_body(format!("{}{}", HOME_DIRECTORY, csvname).as_str()) {
                Ok(_) => {}
                Err(_) => temp_csv.give_body(Vec::new()),
            }
            // Read the contents and parse them
        } else {
            // Write the this week to other file
            write(HOME_DIRECTORY.to_owned() + MANAGER_FILE, &csvname)
                .expect("Error writing to file");
        }
        let rowque: Vec<Option<String>> = vec![None; vecsize];
        csvmanager {
            currentcsv: temp_csv,
            rowque: rowque,
            prevcsvpath: String::from(""),
        }
    }
    // You can give data of any enum that implements the MatchIntoType trait
    // This is potentially needed for multithreading
    // Ensures data arrives in correct order with type saftey
    // This is the main function that users will interact with
    // Makes it easy to just shove whatever data in here and it handles the rest
    pub fn give_data<T: MatchIntoType>(&mut self, data: T) {
        let adds_up = data.adds_up();
        // I love this syntax
        let (mut value, position) = data.match_into_type();
        // Make sure position isn't out of the Vec or the last element (reserved for dates)
        if position >= self.rowque.len() - 1 {
            // Check this
            return;
        }
        // Rain that is still waiting for the other sensors must not get lost, so add to it
        if adds_up {
            if let Some(waiting) = &self.rowque[position] {
                let sum = waiting.parse::<f64>().unwrap_or(0.0) + value.parse::<f64>().unwrap_or(0.0);
                value = format!("{:.1$}", sum, RAIN_DECIMALS);
            }
        }
        // A newer value replaces one that is still waiting
        self.rowque[position] = Some(value);
        #[cfg(debug_assertions)]
        {
            println!("{:?}", self.rowque);
        }
        self.try_to_write_row();
    }
    // Tries to write a row by checking if any spaces are empty
    // If its valid, it adds the data and time and calls the write function
    fn try_to_write_row(&mut self) {
        for (i, cell) in self.rowque.iter().enumerate() {
            // Last element should be None
            if i == self.rowque.len() - 1 {
                break;
            }
            if cell.is_none() {
                return;
            }
        }
        // Make the last element the time and date
        let rowque_index: usize = self.rowque.len() - 1;
        self.rowque[rowque_index] = Some(get_c_time());
        // Write the row
        self.write_row();
    }
    // Does some cloning to write the new row and cleans up rowque
    fn write_row(&mut self) {
        #[cfg(debug_assertions)]
        {
            println!("writing row");
        }
        let empty = vec![None; self.rowque.len()];
        // Dumb heap allocation for no reason
        let csvpath = self.get_csv_path().to_owned();
        let rowque: Vec<String> = std::mem::replace(&mut self.rowque, empty)
            .into_iter()
            .map(Option::unwrap_or_default)
            .collect();
        #[cfg(debug_assertions)]
        {
            println!("Rowque:\n{:?}", rowque);
        }
        // A missing or empty file needs the headers too
        let result = if metadata(&csvpath).map_or(true, |m| m.len() == 0) {
            self.currentcsv.new_row(rowque);
            self.currentcsv.save_to_file(&csvpath)
        } else {
            self.currentcsv.write_new_row(&csvpath, rowque)
        };
        if let Err(e) = result {
            eprintln!("Couldn't save a row to {}: {}", csvpath, e);
        }
    }
    // Gets the path of the csv right now
    // Changes the csv if needed but idk if that should be done here
    fn get_csv_path(&mut self) -> &str {
        let csvpath = HOME_DIRECTORY.to_owned() + &this_weeks_csv_name();
        if self.prevcsvpath.is_empty() {
            // A file with the name of the date of this week's monday
            self.prevcsvpath = csvpath;
            &self.prevcsvpath
        } else if self.prevcsvpath != csvpath {
            self.prevcsvpath = csvpath;
            // Idk if this should be done here
            self.change_csv();
            &self.prevcsvpath
        } else {
            &self.prevcsvpath
        }
    }
    // Changes to a "new" csv by removing the body of it and writing to csvmanager.txt
    fn change_csv(&mut self) {
        self.currentcsv.remove_body();
        // csvmanager.txt holds the file name without the folder, same as in new()
        let csvname = self.prevcsvpath.trim_start_matches(HOME_DIRECTORY);
        if let Err(e) = write(HOME_DIRECTORY.to_owned() + MANAGER_FILE, csvname) {
            eprintln!("Couldn't update csvmanager.txt: {}", e);
        }
    }
}

// The name of the csv for the week we are in now
fn this_weeks_csv_name() -> String {
    let today = Local::now().date_naive();
    let days_since_monday = today.weekday().num_days_from_monday() as i64;
    let monday = today - Duration::days(days_since_monday);
    monday.format(CSV_NAME_FORMAT).to_string()
}

// If this week's file is from before a sensor was added, give its rows empty cells for the new columns
// New columns go before the date, which stays last
fn add_missing_columns(file_path: &str, headers: &[String]) -> std::io::Result<()> {
    let contents = match read_to_string(file_path) {
        Ok(v) => v,
        // There is no file yet, it will get the right headers when it is made
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    let mut lines = contents.lines();
    let old_columns = lines.next().map_or(0, |line| line.split(',').count());
    if old_columns < MIN_COLUMNS || old_columns >= headers.len() {
        return Ok(());
    }
    let new_cells = ",".repeat(headers.len() - old_columns);
    let mut updated = headers.join(",") + "\n";
    for line in lines {
        match line.rsplit_once(',') {
            // Leave rows that a power cut has broken as they are
            Some((values, date)) if line.split(',').count() == old_columns => {
                updated += &format!("{}{},{}\n", values, new_cells, date);
            }
            _ => updated += &format!("{}\n", line),
        }
    }
    // Write a second file and swap them, so a power cut can't lose the rows
    let temp_path = file_path.to_owned() + ".tmp";
    let mut file = File::create(&temp_path)?;
    file.write_all(updated.as_bytes())?;
    file.sync_all()?;
    rename(&temp_path, file_path)
}

pub trait MatchIntoType {
    fn match_into_type(self) -> (String, usize);
    // True if a newer value is added to one that is still waiting, instead of replacing it
    fn adds_up(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::data::Data;

    fn headers() -> Vec<String> {
        ["T", "H", "P", "W", "Rain (mm)", "Date and Time"].map(String::from).to_vec()
    }

    #[test]
    fn waiting_rain_adds_up() {
        let mut man = csvmanager {
            currentcsv: csv::new_default(),
            rowque: vec![None; 6],
            prevcsvpath: String::new(),
        };
        man.give_data(Data::Rain(0.174));
        man.give_data(Data::Rain(0.348));
        man.give_data(Data::WindSpeed(1.0));
        man.give_data(Data::WindSpeed(2.0));
        assert_eq!(man.rowque[4].as_deref(), Some("0.522"));
        assert_eq!(man.rowque[3].as_deref(), Some("2"));
    }

    #[test]
    fn old_files_get_the_new_column() {
        let path = std::env::temp_dir().join(format!("weather-station-{}.csv", std::process::id()));
        let path = path.to_str().unwrap();
        write(path, "T,H,P,W,Date and Time\n1,2,3,4,Mon\n,,,4,Tue\n1,2\n").unwrap();
        let expected = "T,H,P,W,Rain (mm),Date and Time\n1,2,3,4,,Mon\n,,,4,,Tue\n1,2\n";
        // The second time there is nothing left to do
        for _ in 0..2 {
            add_missing_columns(path, &headers()).unwrap();
            assert_eq!(read_to_string(path).unwrap(), expected);
        }
        std::fs::remove_file(path).unwrap();
    }
}
