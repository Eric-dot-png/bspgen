// Cortex-M specifics.
//
// The first 16 vector table slots are fixed by the architecture. Which of
// them a core implements is kept as a bitset: bit n set means slot n exists.
//
// To support another Cortex-M core, add a constant below and a match arm in
// `lookup`.

use anyhow::Result;
use svd_rs::Cpu;

use super::{Architecture, CoreException};

const NUM_SLOTS: usize = 16;

/// (name, description) of each vector table slot. Slot 0 holds the initial
/// stack pointer and the empty entries are reserved; neither is an exception.
const SLOTS: [(&str, &str); NUM_SLOTS] = [
    ("", ""),
    ("Reset", "Reset"),
    ("NMI", "Non-maskable interrupt"),
    ("HardFault", "All classes of fault"),
    ("MemManage", "Memory management fault"),
    ("BusFault", "Bus fault"),
    ("UsageFault", "Usage fault"),
    ("SecureFault", "Security extension fault"),
    ("", ""),
    ("", ""),
    ("", ""),
    ("SVCall", "Supervisor call"),
    ("DebugMon", "Debug monitor"),
    ("", ""),
    ("PendSV", "Pendable service request"),
    ("SysTick", "System tick timer"),
];

const SECURE_FAULT_SLOT: usize = 7;

/// Bitset with the given slots set.
const fn bitset(slots: &[usize]) -> u16 {
    let mut bits = 0;
    let mut i = 0;
    while i < slots.len() {
        bits |= 1 << slots[i];
        i += 1;
    }
    bits
}

/// ARMv7-M Mainline
const M7: u16 = bitset(&[1, 2, 3, 4, 5, 6, 11, 12, 14, 15]);

/// ARMv8-M Mainline. SecureFault is added when the security extension is present.
const M33: u16 = bitset(&[1, 2, 3, 4, 5, 6, 11, 12, 14, 15]);

pub struct CortexM {
    slots: u16,
}

impl Architecture for CortexM {
    fn core_exceptions(&self) -> Result<Vec<CoreException>> {
        let mut exceptions = Vec::new();
        for (slot, (name, description)) in SLOTS.iter().enumerate() {
            if self.slots & (1 << slot) != 0 {
                exceptions.push(
                    CoreException::builder()
                        .name(name.to_string())
                        .description(description.to_string())
                        .value(slot as i32 - NUM_SLOTS as i32)
                        .build()?,
                );
            }
        }
        Ok(exceptions)
    }
}

/// The Cortex-M core described by `cpu`. `None` if it is not a supported one.
pub fn lookup(cpu: &Cpu) -> Option<CortexM> {
    let slots = match cpu.name.trim().to_ascii_uppercase().as_str() {
        "CM7" => M7,
        "CM33" => M33 | security_extension_slots(cpu),
        _ => return None,
    };
    Some(CortexM { slots })
}

/// SecureFault exists only if the svd reports SAU regions.
fn security_extension_slots(cpu: &Cpu) -> u16 {
    match cpu.sau_num_regions {
        Some(regions) if regions > 0 => bitset(&[SECURE_FAULT_SLOT]),
        _ => 0,
    }
}
