// File containing the per-architecture knowledge the backend needs.
//
// Each cpu family lives in its own file under arch/ and answers `lookup` for
// the cpus it knows. To add a family, create its file and add one line to
// `lookup` below.
//
// core_exceptions   - Fixed, architecture-defined entries at the start of the vector table
// device_interrupts - Chip-specific interrupts declared by the svd

use std::collections::BTreeMap;

use anyhow::Result;
use svd_rs::{Cpu, Device, Interrupt};

use super::Error;

mod core_exception;
mod cortex_m;

pub use core_exception::CoreException;

/// What the backend needs to know about a cpu architecture.
pub trait Architecture {
    /// The fixed exceptions of this core, ordered by value.
    fn core_exceptions(&self) -> Result<Vec<CoreException>>;
}

/// Finds the architecture of `cpu`, from the first family that knows it.
fn lookup(cpu: &Cpu) -> Result<Box<dyn Architecture>> {
    if let Some(core) = cortex_m::lookup(cpu) {
        return Ok(Box::new(core));
    }
    Err(Error::UnsupportedCpu { name: cpu.name.clone() }.into())
}

/// The fixed exceptions of `cpu`.
pub fn core_exceptions(cpu: &Cpu) -> Result<Vec<CoreException>> {
    lookup(cpu)?.core_exceptions()
}

/// The chip-specific interrupts of `device`, ordered by value.
///
/// The svd has no device-wide interrupt list. Each peripheral declares the
/// ones it raises, and peripherals can share a line, so duplicates are
/// merged by value, keeping the first declaration.
pub fn device_interrupts(device: &Device) -> Result<Vec<&Interrupt>> {
    let cpu = device.cpu.as_ref().ok_or(Error::NoReqData {
        obj_name: "device",
        field_name: "cpu",
    })?;
    lookup(cpu)?;

    let mut by_value: BTreeMap<u32, &Interrupt> = BTreeMap::new();
    for peripheral in &device.peripherals {
        for interrupt in &peripheral.interrupt {
            by_value.entry(interrupt.value).or_insert(interrupt);
        }
    }
    Ok(by_value.into_values().collect())
}
