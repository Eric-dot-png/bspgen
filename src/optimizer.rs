use std::{collections::HashSet, ops::DerefMut};

use svd_rs::{Device, DimElement, DimElementBuilder, EnumeratedValue, EnumeratedValues, Field, FieldInfo, FieldInfoBuilder, Name, Register, ValidateLevel};
use crate::resolve::SameLayout;
use regex::Regex;

fn same_layout_field_groups<'a>(fields: &'a mut [Field]) -> Vec<Vec<&'a mut Field>> {
    let mut groups: Vec<Vec<&'a mut Field>> = Vec::new();

     for field in fields {
        match (field.is_single(), groups.iter_mut().find(|g| g[0].same_as(field))) {
            (true, Some(group)) => group.push(field),
            _ => groups.push(vec![field]),
        }
    }

    groups
}

/// Optimize field layout by grouping together fields into field arrays.
/// For some reason, vendors don't seem to do this in their svd file.
/// We will do the following to perform this optimization:
///
/// - Group fields of the same register by their layout 
/// - If a group has the same normalized enumerations, do the following:
///     - Use base field's offset as base of the field array 
///     - Calculate the dim of the array (stride = diff between fields)
///     - Build a Field array from calculated values 
///     - Add the names of the fields in the group to the remove list 
/// - Remove the fields that are in the remove list at the end
pub fn fields(device: &mut Device) {
    for peripheral in device.peripherals.iter_mut() {
        for register in peripheral.all_registers_mut() {
            let number_fields = register.fields().len();
            let mut groups = same_layout_field_groups(register.fields_mut().into_slice());
            if groups.len() == number_fields {
                continue // We have nothing to do - Group of one means 
                         // we don't have normalize anything
            }
            
            let mut remove_set : HashSet<&str> = HashSet::new();
            let mut add : Vec<Field> = vec![];
            for group in groups.iter_mut() {
                // Collect up the enumerations 
                let enums : Vec<_> = group.iter_mut()
                    .map(|x| { x.deref_mut().enumerated_values.normalize() })
                    .collect();
                
                // Ensure that all of them are equal, otherwise skip 
                // removing and joining them
                if match enums.iter().next() {
                    None => false,
                    Some(first) => enums.iter().nth(2).iter().all(|x| x.same_as(&first))
                } {
                    continue
                }
                // get two samples from the list 
                let first = &group[0];
                let second = &group[1];

                // Build the dim element of the field array 
                let dim = DimElement::builder()
                    .dim(group.len() as u32)
                    .dim_increment(second.bit_offset() - first.bit_offset())
                    .build(ValidateLevel::Disabled).unwrap();
    
                // Build the field array
                let add_field = Field::Array(
                    FieldInfo::builder()
                    .name(first.name.normalize())
                    .description(first.description.normalize())
                    .bit_range(first.bit_range)
                    .access(first.access)
                    .modified_write_values(first.modified_write_values)
                    .write_constraint(first.write_constraint)
                    .read_action(first.read_action)
                    .enumerated_values(first.enumerated_values.normalize())
                    .derived_from(first.derived_from.clone())
                    .build(ValidateLevel::Disabled).unwrap(),
                    dim
                );
                
                // Mark the fields in the group to be removed 
                group.iter().for_each(|x| { remove_set.insert(&x.name); } );

                // Add the new field to the add vector
                add.push(add_field)
            }
            
            if let Some(fields) = &mut register.fields {
                fields.retain(|x: &Field| !remove_set.contains(x.name()));
                fields.append(&mut add)
            }


        }
    }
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
        let re = Regex::new(r"\d+").unwrap();
        re.replace_all(&self, "#").into_owned()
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
        self.name == other.name && self.values.same_as(&other.values)
    }
}
