// A fixed exception defined by the cpu architecture rather than by the svd.
// Modeled on svd_rs::Interrupt so both can be treated alike by templates.

use serde::{Deserialize, Serialize};
use svd_rs::BuildError;

/// Fixed exception at the start of a vector table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoreException {
    /// Exception name, e.g. "HardFault"
    pub name: String,

    /// What the exception is for
    pub description: String,

    /// Interrupt number. The first device interrupt is 0, so core exceptions
    /// are negative.
    pub value: i32,
}

/// Builder for [`CoreException`]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CoreExceptionBuilder {
    name: Option<String>,
    description: Option<String>,
    value: Option<i32>,
}

impl From<CoreException> for CoreExceptionBuilder {
    fn from(e: CoreException) -> Self {
        Self {
            name: Some(e.name),
            description: Some(e.description),
            value: Some(e.value),
        }
    }
}

impl CoreExceptionBuilder {
    pub fn name(mut self, value: String) -> Self {
        self.name = Some(value);
        self
    }

    pub fn description(mut self, value: String) -> Self {
        self.description = Some(value);
        self
    }

    pub fn value(mut self, value: i32) -> Self {
        self.value = Some(value);
        self
    }

    /// Builds the exception. Every field must have been set.
    pub fn build(self) -> Result<CoreException, BuildError> {
        let missing = |field: &str| BuildError::Uninitialized(field.to_string());
        Ok(CoreException {
            name: self.name.ok_or_else(|| missing("name"))?,
            description: self.description.ok_or_else(|| missing("description"))?,
            value: self.value.ok_or_else(|| missing("value"))?,
        })
    }
}

impl CoreException {
    pub fn builder() -> CoreExceptionBuilder {
        CoreExceptionBuilder::default()
    }
}
