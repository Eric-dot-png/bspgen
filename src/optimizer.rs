use std::{collections::HashSet, sync::LazyLock};

use svd_rs::{BitRange, DimElement, EnumeratedValue, EnumeratedValues, Field, FieldInfo, Name, Peripheral, ValidateLevel};
use crate::resolve::SameLayout;
use regex::Regex;

/// Which optimizations to apply when rendering.
pub struct OptimizationSettings {
    pub merge_register_fields: bool
}

/// Optimize field layout by grouping together fields into field arrays.
/// For some reason, vendors don't seem to do this in their svd file.
pub fn optimize_peripheral(peripheral: &mut Peripheral, debug: bool) {
    let pname = peripheral.name.clone();
    for register in peripheral.all_registers_mut() {
        if debug {
            println!("OFields: peripheral \"{}\", reg {}", pname, register.name);
        }
        let (add, remove) = register_field_optimization(&register.name, register.fields.as_deref().unwrap_or(&[]), debug);
        if add.is_empty() { continue; }

        if let Some(fields) = &mut register.fields {
            fields.retain(|f| !remove.contains(f.name()));
            fields.extend(add);
        }
    }
}

/// Function to get the data needed to perform an optimization on a register's 
/// fields. Takes a field slice and returns an (add list, remove set) tuple. 
///
/// Add list is a vector of fields to add to a register to optimize 
/// Remove list is a set of field names to to have removed from the register
///
/// The general idea is as follows:
/// 1. Group fields of the same register by their layout 
/// 2. If a group has the same normalized enumerations, do the following:
///     a. Use base field's offset as base of the field array 
///     b. Calculate the dim of the array (stride = diff between fields)
///     c. Build a Field array from calculated values 
///     d. Add the names of the fields in the group to the remove list 
///
/// The caller should then apply these optimizations to the register.
fn register_field_optimization(reg_name: &str, fields: &[Field], debug: bool) -> (Vec<Field>, HashSet<String>) {
    let mut add    = vec![];
    let mut remove = HashSet::new();
    for group in same_layout_field_groups(fields) {
        // we need 2+ values in order to merge. A single merged field should 
        // be a normal field, not an array
        let [f0, _, ..] = group.as_slice() else {
            if debug {
                println!(" >> Field \"{}\" in {}: {}", 
                    group[0].name, reg_name, explain_ungrouped(group[0], fields));
            }
            continue 
        };
        let frest        = &group[1..];

        // ensure that the group has 'similar' enumerations
        let f0_enums = f0.enumerated_values.normalize();
        if !frest.iter().all(|f| f.enumerated_values.normalize().same_as(&f0_enums)) {
            if debug {
                println!("Could not optimize {:?}, normalized enums didn't match.", 
                    fields.iter().map(|f| f.name()).collect::<Vec<_>>());
                println!(" >> Here are the enums: {:#?}", 
                    group.iter().map(|f| f.enumerated_values.normalize()).collect::<Vec<_>>())
            }

            continue;
        }
        
        // ensure that the sorted offsets between each field are 
        let mut offsets : Vec<_> = group.iter().map(|f| f.bit_offset()).collect();
        offsets.sort();
        let (maybe_incr, _) = offsets.windows(2).fold((None, false), |acc, next| {
            let (curr, set) = acc;
            let [o1, o2] = next else { panic!("Not possible!") };
            let diff = o2.checked_sub(*o1);
            match (set, diff, diff == curr) {
                (_, None, _) => {
                    panic!("{} register: {} - {} resulted in overflow/wrap", reg_name, o1, o2) 
                }
                (false, _, _) => (diff, true),
                (true, _, true) => acc,
                (true, _, false) => (None, true),
            }
        });
        
        // get the smallest bit offset - that is the start 
        let start_offset = group.iter().map(|x| x.bit_offset()).min().unwrap();

        if let Some(incr) = maybe_incr && incr >= f0.bit_width() {
            // List of names of the merged fields 
            let merge_desc = format!(
                "{}\nBspgen: Merged from fields: {}",
                f0.description.clone().unwrap_or("".to_string()),
                group.iter().map(|x| x.name.clone()).collect::<Vec<_>>().join(", ")
            ).to_string();

            // Build the dim element for the array
            let dim = DimElement::builder()
                .dim(group.len() as u32)
                .dim_increment(incr)
                .build(ValidateLevel::Disabled).unwrap();
    
            // build the bit range 
            let range = BitRange::from_offset_width(start_offset, f0.bit_width());

             // Build the field array
            let field_array = Field::Array(
                FieldInfo::builder()
                .name(f0.name.clone()) // @TODO should 'normalize', and in a way where unintentional
                                       // numbers are not removed are not removed from names 
                .description(Some(merge_desc))
                .bit_range(range)
                .access(f0.access)
                .modified_write_values(f0.modified_write_values)
                .write_constraint(f0.write_constraint)
                .read_action(f0.read_action)
                .enumerated_values(f0.enumerated_values.clone())
                .derived_from(f0.derived_from.clone())
                .build(ValidateLevel::Disabled).unwrap(),
                dim
            );

            add.push(field_array);
            
            // Add the merged fields into the remove list
            remove.extend(group.iter().map(|f| f.name.clone()));
        }
    }

    (add, remove)
}

/// Explain why a field ended up alone in its group, i.e. wasn't merged into a 
/// field array. Used for diagnostics only.
///
/// Candidates are the other single fields in the register whose normalized 
/// name matches. With no candidates, nothing could have been merged with this 
/// field. Otherwise the first candidate's differences are reported, in the 
/// same terms that `same_layout_field_groups` compares (bit range and access).
fn explain_ungrouped(field: &Field, fields: &[Field]) -> String {
    if !field.is_single() {
        return "already a field array".into();
    }

    let norm = field.name.normalize();
    let Some(other) = fields.iter().find(|f| {
        f.is_single() && f.name != field.name && f.name.normalize() == norm
    }) else {
        return format!("no other field in the register normalizes to \"{}\"", norm);
    };

    let mut diffs = vec![];
    if field.bit_range.width != other.bit_range.width {
        diffs.push(format!("width {} vs {}", field.bit_range.width, other.bit_range.width));
    }
    if field.access != other.access {
        diffs.push(format!("access {:?} vs {:?}", field.access, other.access));
    }

    if diffs.is_empty() {
        format!("layout matches \"{}\" but it was not merged (see enum diagnostics)", other.name)
    } else {
        format!("layout differs from \"{}\": {}", other.name, diffs.join(", "))
    }
}

/// Function to group the fields based on their layout. Groups returned by 
/// this function are non-empty.
fn same_layout_field_groups(fields: &[Field]) -> Vec<Vec<&Field>> {
    let mut groups: Vec<Vec<&Field>> = Vec::new();

    for field in fields {
        let maybe_group = groups.iter_mut().find(|g| {
            g[0].bit_range.width == field.bit_range.width && 
            g[0].access == field.access &&
            g[0].name.normalize() == field.name.normalize() && 
            g[0].is_single()
        });

        match (field.is_single(), maybe_group) {
            (true, Some(group)) => group.push(field),
            _ => groups.push(vec![field]),
        }
    }

    groups
}

trait NormalizeName {
    fn normalize(&self) -> Self;
    fn normalize_mut(&mut self) -> ();
}

impl<T> NormalizeName for Vec<T> 
where T: NormalizeName {
    fn normalize(&self) -> Self { 
        self.iter().map(|x| x.normalize()).collect()
    }

    fn normalize_mut(&mut self) {
        self.iter_mut().for_each(|x| x.normalize_mut());
    }
}

impl<T> NormalizeName for Option<T> 
where T: NormalizeName {
    fn normalize(&self) -> Self {
        self.as_ref().map(|x| x.normalize())
    }
    fn normalize_mut(&mut self) {
       self.iter_mut().for_each(|x| x.normalize_mut())
    }
}

impl NormalizeName for String {
    fn normalize(&self) -> Self {
        static RE : LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d+").unwrap());
        RE.replace_all(&self, "%s").into_owned()
    }

    fn normalize_mut(&mut self) {
        *self = self.normalize()
    }
}

impl NormalizeName for EnumeratedValue {
    fn normalize(&self) -> Self {
        let mut ret = self.clone();
        ret.normalize_mut();
        ret
    }

    fn normalize_mut(&mut self) {
        self.name.normalize_mut()
    }

}

impl NormalizeName for EnumeratedValues {
    fn normalize(&self) -> Self {
        let mut ret = self.clone();
        ret.normalize_mut();
        ret
    }

    fn normalize_mut(&mut self) -> () {
        self.name.normalize_mut();
        self.values.normalize_mut();
    }
}

impl NormalizeName for Field {
    fn normalize(&self) -> Self {
        let mut ret = self.clone();
        ret.normalize_mut();
        ret
    }

    fn normalize_mut(&mut self) {
        self.name.normalize_mut();
        self.enumerated_values.normalize_mut()
    }
}

impl SameLayout for EnumeratedValue {
    fn same_as(&self, other: &Self) -> bool {
        self.name == other.name && self.value == other.value
    }
}

impl SameLayout for EnumeratedValues {
    fn same_as(&self, other: &Self) -> bool {
        self.name == other.name && self.values.same_as(&other.values) &&
            self.usage == other.usage
    }
}
