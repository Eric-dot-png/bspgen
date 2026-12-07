// File containing all filters used by the backend
//
// oneline          - Removes all newlines from the text string
// hex              - Formats a u32 into a hexedecimal number
// read_enumeration - Pulls the read enumerated value from a field 
// write_enumeration - Pulls the write enumerated value from a field 

use minijinja::{Value, Error, ErrorKind};

pub fn hex(int: u32) -> String {
    format!("0x{:X}", int)
}   

pub fn oneline(text: &str) -> String {
    text.trim().replace("\r", "").replace("\n", " ")
}

/// Finds the enumeratedValues block applicable to `usage`. A block with no
/// usage or "read-write" applies to both directions.
fn enumeration_for(field: &Value, usage: &str) -> Value {
    let Ok(iter) = field.get_attr("enumeratedValues").and_then(|v| v.try_iter()) else {
        return Value::UNDEFINED;
    };
    let evs: Vec<Value> = iter.collect();

    // Mirrors Field::get_enumerated_values: only 1 or 2 blocks are valid.
    if !(1..=2).contains(&evs.len()) {
        return Value::UNDEFINED;
    }

    let usage_of = |ev: &Value| {
        ev.get_attr("usage")
            .ok()
            .and_then(|u| u.as_str().map(str::to_owned))
    };
    
    evs.iter()
        .find(|ev| usage_of(ev).as_deref() == Some(usage))
        .or_else(|| {
            evs.iter()
                .find(|ev| matches!(usage_of(ev).as_deref(), None | Some("read-write")))
        })
        .cloned()
        .unwrap_or(Value::UNDEFINED)
        .get_attr("values")
        .unwrap_or(Value::UNDEFINED)
}

pub fn read_enumeration(field: Value) -> Value {
    enumeration_for(&field, "read")
}

pub fn write_enumeration(field: Value) -> Value {
    enumeration_for(&field, "write")
}

fn parse_range(range_str: &str) -> Option<(u32, u32)> {
    let (msb, lsb) = range_str
         .trim()
         .strip_prefix('[')?
         .strip_suffix(']')?
         .split_once(':')?;
    
    Some((msb.trim().parse().ok()?, lsb.trim().parse().ok()?))
}

fn attr(v: &Value, key: &str) -> Option<Value> {
    v.get_attr(key).ok().filter(|a| !a.is_undefined())
}

fn attr_u32(v: &Value, key: &str) -> Option<u32> {
    attr(v, key).and_then(|a| u32::try_from(a).ok())
}

fn bit_span(field: &Value) -> Option<(u32, u32)> {
    if let (Some(o), Some(w)) = (attr_u32(field, "bitOffset"), attr_u32(field, "bitWidth")) {
        Some((o,w))
    } else if let (Some(msb), Some(lsb)) = (attr_u32(field, "msb"), attr_u32(field, "lsb")) {
        Some((lsb, (msb - lsb) + 1))
    } else if let Some(r) = attr(field, "bitRange") {
        let (msb, lsb) = parse_range(r.as_str()?)?;
        Some((lsb, (msb - lsb) + 1))
    } else {
        None
    }
}

fn span_or_error(field: &Value) -> Result<(u32, u32), Error> {
    bit_span(field).ok_or_else(|| {
        Error::new(ErrorKind::InvalidOperation, 
            format!("field has no valid bit range. field is: {:#?}", field)
        )
    })
}

pub fn bit_offset(field: Value) -> Result<u32, Error> { 
    span_or_error(&field).map(|s| s.0) 
}

pub fn bit_width(field: Value) -> Result<u32, Error> { 
    span_or_error(&field).map(|s| s.1) 
}
