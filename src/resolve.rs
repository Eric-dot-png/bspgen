use std::collections::HashMap;

use svd_rs::{ClusterInfo, Field, MaybeArray, Peripheral, PeripheralInfo, RegisterCluster, RegisterInfo};

/// A type to represent a peripheral table for merging seperatly 
/// defined peripherals into one peripheral.
type PeripheralTable<'a> = HashMap<String, (&'a Peripheral, Vec<&'a Peripheral>)>;

/// Merge a vector of peripherals into a smaller vector, where instances have been
/// collapsed.
pub fn merge<'a>(
    peris: &'a [Peripheral],
    debug: bool,
) -> PeripheralTable<'a> {
    let mut table = PeripheralTable::new();
    for peri in peris {
        merge_into(peri, &mut table, debug);
    }
    table
}
 
fn merge_into<'a>(
    peri: &'a Peripheral, 
    table: &mut PeripheralTable<'a>, 
    debug: bool
) -> () {
    let key = key_for(peri, table);
    if debug { println!("Key for peripheral \"{}\": {:?}", peri.name, key); }
    let key = match key {
        None => new_key_for(peri),
        Some(x) => x
    };
    if !table.contains_key(key) {
        table.insert(key.to_owned(), (peri, vec![peri]));
    }
    else {
        let (layout, instances) = table.get_mut(key).unwrap();
        if peri.same_as(layout) {
            instances.push(peri)
        } else {
            let key = &peri.name;
            if debug { 
                println!(" >> Layouts did not match. Falling back to unique \
                         peripheral key {}", key)
            }
            table.insert(key.to_owned(), (peri, vec![peri]));
        }
    }
}

/// Remove trailing digits or underscores from a name
fn trim_index_pattern(name: &str) -> &str {
    name.trim_matches(|c: char| c.is_ascii_digit() || c == '_')
}

/// Attempt to find a matching key for a peripheral in a table.
/// Checks if values exist for the following keys (in this order):
///     1. peripheral.header_struct_name
///     2. peripheral.group_name
///     3. peripheral.name without trailing digits and underscores
///
/// If none of the keys exist in the table, then None is returned.
fn key_for<'a> (
    peri: &'a PeripheralInfo, 
    table: &PeripheralTable
) -> Option<&'a str> {
    if let Some(x) = &peri.header_struct_name && table.contains_key(x) {
        Some(x)
    } else if let Some(x) = &peri.group_name && table.contains_key(x) {
        Some(x)
    } else if let x = trim_index_pattern(&peri.name) && table.contains_key(x) {
        Some(x)
    } else { None }
}

/// Get a new key for a peripheral. Attempts to get each value before 
/// defaulting to the peripheral's name without trailing digits:
///     1. peripheral.header_struct_name 
///     2. peripheral.group_name 
fn new_key_for<'a> (peri: &'a Peripheral) -> &'a str {
    let info = match peri {
        MaybeArray::Single(x) => x,
        MaybeArray::Array(x, _) => x
    };

    if let Some(x) = &info.header_struct_name { x }
    else if let Some(x) = &info.group_name { x } 
    else { trim_index_pattern(&info.name) }
}

/// Trait that compares the layouts and is true if they are equivalent.
/// This ignores names, descriptions, and other semantic values
trait SameLayout {
    fn same_as(&self, other: &Self) -> bool;
}

impl<T> SameLayout for Vec<T> 
where 
    T: SameLayout 
{
    fn same_as(&self, other: &Self) -> bool {
        self.len() == other.len() && 
        self.iter().zip(other).all(|(x,y)| x.same_as(y))
    }
}

impl<T> SameLayout for MaybeArray<MaybeArray<T>> 
where 
    T: SameLayout
{
    fn same_as(&self, other: &Self) -> bool {
        match (self, other) {
            (MaybeArray::Single(x), MaybeArray::Single(y)) => x.same_as(y),
            (MaybeArray::Array(x, dimx), MaybeArray::Array(y, dimy)) => {
                dimx == dimy && x.same_as(y)
            }   
            _ => false
        }
    }
}

impl SameLayout for Field {
    fn same_as(&self, other: &Self) -> bool {
        self.bit_range         == other.bit_range && 
        self.access            == other.access
    }
}

impl SameLayout for RegisterInfo {
    fn same_as(&self, other: &Self) -> bool {
        self.address_offset == other.address_offset && 
        self.properties     == other.properties && 
        self.datatype       == other.datatype && 
        match (&self.fields, &other.fields) {
            (Some(xs), Some(ys)) => xs.same_as(ys),
            (None, None) => true,
            _ => false
        }
    }
}

impl SameLayout for ClusterInfo {
    fn same_as(&self, other: &Self) -> bool {
        self.address_offset     == other.address_offset && 
        self.header_struct_name == other.header_struct_name && 
        self.children.same_as(&other.children)
    }
}

impl SameLayout for RegisterCluster {
    fn same_as(&self, other: &Self) -> bool {
        match (self, other) {
            (RegisterCluster::Register(x), RegisterCluster::Register(y)) => {
                x.same_as(y)
            },
            (RegisterCluster::Cluster(x), RegisterCluster::Cluster(y)) => {
                x.same_as(y)
            },
            _ => false
        }
    }
}

impl SameLayout for PeripheralInfo {
    fn same_as(&self, other: &Self) -> bool {
        self.default_register_properties == other.default_register_properties &&
        match (&self.registers, &other.registers) {
            (Some(xs), Some(ys)) => xs.same_as(ys),
            (None, None) => true,
            _ => false
        }
    }
}

