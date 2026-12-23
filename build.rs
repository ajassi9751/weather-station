#[cfg(not(feature = "rust_only"))]
use cc::Build;

#[cfg(not(feature = "rust_only"))]
use std::fs::{read_dir, read_to_string, write};

#[cfg(not(feature = "rust_only"))]
use std::process::exit;

// Only compiles if c code is allowed
#[cfg(not(feature = "rust_only"))]
fn main() {
    // Without this, cargo doesn't notice changes to the c code and keeps using the old compiled version
    println!("cargo:rerun-if-changed=c");
    println!("cargo:rerun-if-changed=build.rs");
    // Handle setting c macros based on features
    #[cfg(feature = "no_pi")]
    {
        write_if_changed("c/test.h",
            "// Make TEST 1 to enable main functions in code, this wont allow rust to compile though\n// Make it 0 to get rid of main functions in code so rust can compile\n#ifndef TESTH\n#define TESTH\n#define TEST 0\n#endif\n"
        ).expect("Couldn't write to c/test.h");
        write_if_changed(
            "c/pi.h",
            "// Allows compiling c code that relies on wiringPi if USE_PI is set to 1\n#ifndef PI\n#define PI\n#define USE_PI 0\n#endif\n",
        ).expect("Couldn't write to c/pi.h");
    }
    #[cfg(not(feature = "no_pi"))]
    {
        write_if_changed("c/test.h",
            "// Make TEST 1 to enable main functions in code, this wont allow rust to compile though\n// Make it 0 to get rid of main functions in code so rust can compile\n#ifndef TESTH\n#define TESTH\n#define TEST 0\n#endif\n"
        ).expect("Couldn't write to c/test.h");
        write_if_changed(
            "c/pi.h",
            "// Allows compiling c code that relies on wiringPi if USE_PI is set to 1\n#ifndef PI\n#define PI\n#define USE_PI 1\n#endif\n",
        ).expect("Couldn't write to c/pi.h");
    }
    let mut filenames: Vec<String> = Vec::new();
    get_file_paths(&mut filenames, "c/");
    let mut builder = Build::new();
    // Only links to wiringPi if we are allowed to use a pi
    #[cfg(not(feature = "no_pi"))]
    {
        builder.flag("-lwiringPi");
    }
    for src in filenames {
        builder.file(src);
    }
    builder.compile("weather_station_c");
    // Only links to wiringPi if we are allowed to use a pi
    #[cfg(not(feature = "no_pi"))]
    {
        println!("cargo:rustc-link-lib=wiringPi");
    }
}

// If c compilation is disabled, use this main
#[cfg(feature = "rust_only")]
fn main() {}

// Leaves the file alone if it is already right, or cargo would think that the c code changed every time
#[cfg(not(feature = "rust_only"))]
fn write_if_changed(path: &str, contents: &str) -> std::io::Result<()> {
    if read_to_string(path).is_ok_and(|old| old == contents) {
        return Ok(());
    }
    write(path, contents)
}

#[cfg(not(feature = "rust_only"))]
fn get_file_paths(filenames: &mut Vec<String>, path: &str) {
    match read_dir(path) {
        Ok(entries) => {
            for entry in entries {
                match entry {
                    Ok(v) => {
                        if v.file_type().expect("Error getting file type").is_dir() {
                            get_file_paths(filenames, v.path().display().to_string().as_str());
                        } else {
                            let filename =
                                v.file_name().into_string().expect("Issue reading filename");
                            // Don't compile header files
                            if filename.ends_with(".c") {
                                // Double check this
                                filenames.push(format!("{}/{}", path, filename));
                            }
                        }
                    }
                    Err(e) => {
                        eprintln!("Illegal file/directory access error: {}", e);
                        exit(1);
                    }
                }
            }
        }
        Err(e) => {
            eprintln!("Illegal file/directory access error: {}", e);
            exit(1);
        }
    }
}
