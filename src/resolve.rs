use std::{collections::HashMap, ops::{Deref, DerefMut}};
use svd_rs::{
    ClusterInfo, Device, Field, MaybeArray, Peripheral, PeripheralInfo, RegisterCluster, RegisterInfo, RegisterProperties, Usage
};

pub fn enums(device: &mut Device) {
    device.peripherals.iter_mut().for_each(|x| enums_helper(x))
}

fn enums_helper(peri: &mut Peripheral) {
    for register in peri.all_registers_mut() {
        let rname : String = register.name.clone();
        for field in register.fields_mut() {
            let justone : bool = field.enumerated_values.len() == 1;
            let fname : String = field.name.clone();
            for enumeration in field.deref_mut().enumerated_values.iter_mut() {
                if enumeration.name.is_none() {
                    let usage_str = match enumeration.usage {
                        _ if justone => "",
                        None => "MISC_", // probably won't happen
                        Some(Usage::Write) => "WRITE_",
                        Some(Usage::Read) => "READ_",
                        Some(Usage::ReadWrite) => ""
                    };
                    enumeration.name = Some(
                        format!("{}_{}_{}VALUES", rname, fname, usage_str)
                    )
                }
            }
        }
    }
}


/// A type to represent a peripheral table for merging seperatly 
/// defined peripherals into one peripheral.
pub type PeripheralTable<'a> = HashMap<String, (&'a Peripheral, Vec<&'a Peripheral>)>;

/// Merge a vector of peripherals into a smaller vector, where instances have 
/// been collapsed.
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


type SourceTable<'a> = HashMap<String, &'a Peripheral>;

/// Error type for when errors occur while propogating derivations.
#[derive(Debug)]
pub enum DerivationErr {
    /// A peripheral with derived_from (String) was not in the slice 
    /// of peripherals passed to derivations
    MissingDerived{missing_parent: String, child: String},
}

impl std::fmt::Display for DerivationErr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingDerived { missing_parent, child } => write!(
                f,
                "peripheral '{child}' derives from missing peripheral '{missing_parent}'"
            ),
        }
    }
}

impl std::error::Error for DerivationErr {}

/// Function to propogate derivations down peripherals.
///
/// Propogates derivations in the following order:
/// 1. Device defaults -> Peripheral unused defaults 
/// 2. "Base" peripherals' defaults -> "Derived" peripherals' defaults 
/// 3. Peripherals register defaults -> Peripherals' registers
pub fn peripheral_derivations(
    device: &mut Device,
) -> Result<(), DerivationErr> {
    for peri in device.peripherals.iter_mut() {
        derive_default_register_props(&device.default_register_properties, 
                                      &mut peri.default_register_properties);
    }

    let (bases, derived): (Vec<&mut Peripheral>, Vec<&mut Peripheral>) =
        device.peripherals.iter_mut().partition(|p| p.derived_from.is_none());

    let mut table = SourceTable::new();
    for base in bases {
        table.insert(base.name.to_owned(), base);
    }

    for child in derived {
        let Some(parent_name) = child.derived_from.clone() else { continue };
        derive_into(&table, &parent_name, child)?;
    }

    for peri in device.peripherals.iter_mut() {
        let info = peri.deref_mut();
        if let Some(registers) = &mut info.registers {
            derive_register_props_down(&info.default_register_properties, registers);
        }
    }
    Ok(())
}

fn derive_into<'a>(
    table: &SourceTable<'a>,
    parent_name: &str, 
    child: &'a mut Peripheral
) -> Result<(), DerivationErr> {
    let Some(parent) = table.get(parent_name) else {
        return Err(DerivationErr::MissingDerived{
            missing_parent: child.derived_from.clone().unwrap(),
            child: child.name.clone()
        })
    };
    let child_info : &mut PeripheralInfo = child.deref_mut();
    let parent_info : &PeripheralInfo = (*parent).deref();
    
    if child_info.group_name.is_none() {
        child_info.group_name = parent_info.group_name.clone();
    }
    if child_info.header_struct_name.is_none() {
        child_info.header_struct_name = parent_info.header_struct_name.clone();
    }

    if child_info.registers.is_none() {
        child_info.registers = parent_info.registers.clone();
    }

    derive_default_register_props(
        &parent.default_register_properties, 
        &mut child.default_register_properties
    );

    Ok( () )
}

fn derive_default_register_props(
    parent: &RegisterProperties,
    child: &mut RegisterProperties
) {
    if child.size.is_none() {
        child.size = parent.size
    }

    if child.access.is_none() {
        child.access = parent.access
    }

    if child.protection.is_none() {
        child.protection = parent.protection
    }   

    if child.reset_value.is_none() {
        child.reset_value = parent.reset_value
    }

    if child.reset_mask.is_none() {
        child.reset_mask = parent.reset_mask
    }
}

/// Apply default register properties to every register in `children`,
/// recursing into clusters (a cluster's own defaults override its parent's).
fn derive_register_props_down(
    parent: &RegisterProperties,
    children: &mut [RegisterCluster]
) {
    for child in children {
        match child {
            RegisterCluster::Register(reg) => {
                derive_default_register_props(parent, &mut reg.properties)
            }
            RegisterCluster::Cluster(cluster) => {
                let info = &mut **cluster;
                derive_default_register_props(parent, &mut info.default_register_properties);
                derive_register_props_down(&info.default_register_properties, &mut info.children);
            }
        }
    }
}

/// Merge a single peripheral into a peripheral table
fn merge_into<'a>(
    peri: &'a Peripheral, 
    table: &mut PeripheralTable<'a>, 
    debug: bool
) {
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
                println!(" >> Layouts did not match. Falling back to unique peripheral key {}", key);
                let reason = layout_diff(peri.deref(), layout.deref())
                    .unwrap_or_else(|| "an unreported layout property differs".into());
                println!(" >> First layout difference: {}", reason);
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
fn new_key_for (peri: &Peripheral) -> &str {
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
pub trait SameLayout {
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

/// Return the first difference between two peripheral layouts.
fn layout_diff(left: &PeripheralInfo, right: &PeripheralInfo) -> Option<String> {
    if left.default_register_properties != right.default_register_properties {
        return Some(
            format!("default register properties differ: {:#?} and {:#?}", 
                    left.default_register_properties, 
                    right.default_register_properties)
        );
    }
    match (&left.registers, &right.registers) {
        (Some(xs), Some(ys)) => {
            if xs.len() != ys.len() {
                return Some(format!("register/cluster count differs ({} vs {})", xs.len(), ys.len()));
            }
            for (index, (x, y)) in xs.iter().zip(ys).enumerate() {
                if let Some(reason) = cluster_diff(x, y) {
                    return Some(format!("item {}: {}", index, reason));
                }
            }
        }
        (None, None) => {}
        _ => return Some("one peripheral has registers and the other does not".into()),
    }
    None
}

/// Return the first difference between two registers or clusters.
fn cluster_diff(left: &RegisterCluster, right: &RegisterCluster) -> Option<String> {
    match (left, right) {
        (RegisterCluster::Register(x), RegisterCluster::Register(y)) => {
            let name = &x.name;
            let path = format!("register {}", name);
            if x.address_offset != y.address_offset {
                Some(format!("{} offset differs", path))
            } else if x.properties != y.properties {
                Some(format!("{} properties differ", path))
            } else if x.datatype != y.datatype {
                Some(format!("{} data type differs", path))
            } else {
                fields_diff(&x.fields, &y.fields).map(|d| format!("{} {}", path, d))
            }
        }
        (RegisterCluster::Cluster(x), RegisterCluster::Cluster(y)) => {
            let path = format!("cluster {}", x.name);
            if x.address_offset != y.address_offset {
                Some(format!("{} offset differs", path))
            } else if x.header_struct_name != y.header_struct_name {
                Some(format!("{} structure name differs", path))
            } else {
                if x.children.len() != y.children.len() {
                    return Some(format!("{} child count differs ({} vs {})", path, x.children.len(), y.children.len()));
                }
                x.children.iter().zip(&y.children).enumerate().find_map(|(i, (a, b))| {
                    cluster_diff(a, b).map(|d| format!("{} item {}: {}", path, i, d))
                })
            }
        }
        _ => Some("register/cluster kind differs".into()),
    }
}

/// Return the first difference between two field lists.
fn fields_diff(left: &Option<Vec<Field>>, right: &Option<Vec<Field>>) -> Option<String> {
    match (left, right) {
        (Some(xs), Some(ys)) => {
            if xs.len() != ys.len() { return Some(format!("field count differs ({} vs {})", xs.len(), ys.len())); }
            xs.iter().zip(ys).find_map(|(x, y)| {
                let (xf, xd) = match x { MaybeArray::Single(f) => (f, None), MaybeArray::Array(f, d) => (f, Some(d)) };
                let (yf, yd) = match y { MaybeArray::Single(f) => (f, None), MaybeArray::Array(f, d) => (f, Some(d)) };
                let name = &xf.name;
                if xd != yd {
                    Some(format!("field {} array shape differs", name))
                } else if xf.bit_range != yf.bit_range {
                    Some(format!("field {} bit range differs", name))
                } else if xf.access != yf.access {
                    Some(format!("field {} access differs", name))
                } else {
                    None
                }
            })
        }
        (None, None) => None,
        _ => Some("field list presence differs".into()),
    }
}
