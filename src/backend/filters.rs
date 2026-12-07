// File containing all filters used by the backend
//
// Oneline - Removes all newlines from the text string
// Hex     - formats a u32 into a hexedecimal number
// Enums   - Pulls the unique enumerations from a peripheral

use svd_rs::{Peripheral, EnumeratedValues};

pub fn hex(int: u32) -> String {
    format!("0x{:X}", int)
}   

pub fn oneline(text: &str) -> String {
    text.trim().replace("\r", "").replace("\n", " ")
}

pub fn _enums(_peri: & Peripheral) -> Vec<EnumeratedValues> {
    vec![]
}
