use std::fs::{OpenOptions, read_to_string, write};
use std::io::{Read, Seek, SeekFrom, Write};

#[allow(non_camel_case_types, reason = "csv is the file format name so making it CSV or Csv doesn't make sense")]
#[derive(Debug, Clone, PartialEq)]
pub struct csv {
    headers: Vec<String>,   // Vec of strings is kind of sad
    body: Vec<Vec<String>>, // Vec of Vec of strings is even sadder
}

#[allow(dead_code, reason = "I made some helpful functions even if they aren't used")]
impl csv {
    pub fn new_default() -> csv {
        csv {
            headers: Vec::new(),
            body: Vec::new(),
        }
    }
    pub fn new(headers: Vec<String>, body: Vec<Vec<String>>) -> csv {
        csv {
            headers: headers,
            body: body,
        }
    }
    pub fn give_headers(&mut self, headers: Vec<String>) {
        self.headers = headers;
    }
    pub fn give_body(&mut self, body: Vec<Vec<String>>) {
        self.body = body;
    }
    pub fn save_to_file(&self, file_path: &str) -> std::io::Result<()> {
        let mut contents: String = String::from("");
        for header in &self.headers {
            // The reason I don't add the commas after is because it will mess it up at the end of
            // a row
            if !contents.is_empty() {
                contents = contents + "," + header.as_str();
            } else {
                contents += header.as_str();
            }
        }
        contents += "\n";
        for i in &self.body {
            let mut is_first_iter = true;
            for v in i {
                if !is_first_iter {
                    contents = contents + "," + v.as_str();
                } else {
                    contents += v.as_str();
                    is_first_iter = false;
                }
            }
            contents += "\n";
        }
        write(file_path, contents)?;
        Ok(())
    }
    pub fn write_new_row(&mut self, file_path: &str, row: Vec<String>) -> std::io::Result<()> {
        #[cfg(debug_assertions)]
        {
            println!("File path: {}", file_path);
        }
        // Only add to the end of the file, so a power cut can't lose the earlier rows
        let mut file = OpenOptions::new().read(true).append(true).open(file_path)?;
        let mut line = row.join(",") + "\n";
        // If a power cut left a half written row, start on a new line
        if file.metadata()?.len() > 0 {
            let mut last = [0u8; 1];
            file.seek(SeekFrom::End(-1))?;
            file.read_exact(&mut last)?;
            if last[0] != b'\n' {
                line.insert(0, '\n');
            }
        }
        self.body.push(row);
        file.write_all(line.as_bytes())?;
        // Make sure the row is really on the SD card
        file.sync_data()
    }
    pub fn new_row(&mut self, row: Vec<String>) {
        self.body.push(row);
    }
    pub fn get_headers(&self) -> &Vec<String> {
        &self.headers
    }
    pub fn get_body(&self) -> &Vec<Vec<String>> {
        &self.body
    }
    // Add a function to parse a csv ino the body, like parse_into_body
    pub fn parse_into_body(&mut self, file_path: &str) -> std::io::Result<i32> {
        #[cfg(debug_assertions)]
        {
            println!("parse_into_body called!");
            println!("file_path: {}", file_path);
        }
        let file_contents = read_to_string(file_path)?;
        #[cfg(debug_assertions)]
        {
            println!("file contents:\n{}", file_contents);
        }
        let mut current_element: String = String::from("");
        let mut current_vec: Vec<String> = Vec::new();
        let mut body: Vec<Vec<String>> = Vec::new();
        let mut headers: i32 = 0;
        let mut is_first_row: bool = true;
        for char in file_contents.chars() {
            // println!("{}", char);
            if is_first_row {
                if char == ',' {
                    headers += 1;
                } else if char == '\n' {
                    is_first_row = false;
                    headers += 1;
                } else {
                    continue;
                }
            } else {
                if char == ',' {
                    current_vec.push(current_element.clone());
                    current_element = String::from("");
                } else if char == '\n' {
                    current_vec.push(current_element.clone());
                    current_element = String::from("");
                    body.push(current_vec.clone());
                    current_vec = Vec::new();
                } else {
                    // Idk if this works
                    let mut buf = [0u8; 4];
                    current_element += char.encode_utf8(&mut buf);
                }
            }
        }
        self.body = body;
        Ok(headers)
    }
    pub fn remove_body(&mut self) {
        self.body = Vec::new()
    }
}
