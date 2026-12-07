use std::collections::{HashMap, HashSet};
use serde::Deserialize;
use svd_rs::Peripheral;

#[derive(Debug, Default, Deserialize)]
pub struct NamingConfig {
    /// Prefixes to remove from peripherals
    #[serde(default)]
    pub remove_prefixes: Vec<String>,
    
    /// Suffixes to remove from peripherals
    #[serde(default)]
    pub remove_suffixes: Vec<String>,

    /// Map peripheral names to others
    #[serde(default)]
    pub name_mapping: HashMap<String, String>,

    /// Peripherals to ignore / filter out from code generation
    #[serde(default)]
    pub ignore_list: HashSet<String>,

    /// Regex patterns matching peripherals to ignore
    #[serde(default)]
    pub pattern_ignore_list: Vec<String>,
}

impl NamingConfig {
    pub fn load(path: &std::path::Path) -> anyhow::Result<NamingConfig> {
          let yaml = std::fs::read_to_string(path)?;
          let config: NamingConfig = yaml_serde::from_str(&yaml)?;
          Ok(config)
    }
}

pub fn filter_ignored(
    config: &NamingConfig, 
    peris: &mut Vec<Peripheral>,
) -> anyhow::Result<()> {
    let patterns = config
        .pattern_ignore_list
        .iter()
        .map(|pattern| {
            regex::Regex::new(pattern)
                .map_err(|err| anyhow::anyhow!("invalid ignore pattern {pattern:?}: {err}"))
        })
        .collect::<anyhow::Result<Vec<_>>>()?;

    peris.retain(|peri| {
        !config.ignore_list.contains(&peri.name)
            && !patterns.iter().any(|pattern| pattern.is_match(&peri.name))
    });
    Ok(())
}

/// A function to resolve naming conventions specified by naming config
pub fn apply(config: &NamingConfig, peris: &mut [Peripheral]) {
    for peri in peris {
        peri.name = renamed(config, &peri.name);
        if let Some(parent) = &peri.derived_from {
            peri.derived_from = Some(renamed(config, parent));
        }
    }
}

fn renamed(config: &NamingConfig, original: &str) -> String {
    if let Some(mapped) = config.name_mapping.get(original) {
        return mapped.clone();
    }

    let mut name = original;
    if let Some(prefix) = config
        .remove_prefixes
        .iter()
        .find(|prefix| name.starts_with(prefix.as_str()))
    {
        name = &name[prefix.len()..];
    }
    if let Some(suffix) = config
        .remove_suffixes
        .iter()
        .find(|suffix| name.ends_with(suffix.as_str()))
    {
        name = &name[..name.len() - suffix.len()];
    }

    name.to_owned()
}
