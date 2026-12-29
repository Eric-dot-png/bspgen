use svd_rs::{Device, Peripheral};
use minijinja::{context, path_loader, Environment, ErrorKind, Template};
use minijinja::syntax::SyntaxConfig;
use minijinja::{Value,value::Serde};
use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use anyhow::{Context, Result};

mod arch;
mod filters;

use crate::resolve::merge;
use crate::optimizer::{self, OptimizationSettings};

pub struct Backend<'a> {
    /// device to operate on 
    pub device: &'a Device,

    /// minijinja enviornment 
    pub env: Environment<'a>,

    /// directory where the templates are located
    pub template_dir: &'a PathBuf,

    /// Output directory 
    pub output_dir: &'a PathBuf, 

    /// Directory where static template files are copied.
    pub static_dir: &'a Path,

    /// Output file extension
    pub ext: &'a str,

    /// Optimizations applied to the merged peripherals
    pub opt: &'a OptimizationSettings,
}

#[derive(Debug, Clone)]
pub enum Error {
    NoReqTemplate{
        name: &'static str, 
        dir: PathBuf
    },
    DirectoryDNE{
        name: &'static str, 
        path: PathBuf
    },
    NoReqData{
        obj_name: &'static str,
        field_name: &'static str
    },
    OutputInTemplates{
        output: PathBuf,
        templates: PathBuf
    },
    StaticDirInTemplates {
        static_dir: PathBuf,
        templates: PathBuf,
    },
    UnsupportedCpu{
        name: String
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoReqTemplate{ name, dir } => {
                write!(f, "required template \"{}\" missing from template directory \"{}\"", name,  dir.display())
            }
            Self::DirectoryDNE { name, path } => {
                write!(f, "{} directory \"{}\" does not exist, or is not a directory", name, path.display())
            },
            Self::NoReqData { obj_name, field_name } => {
                write!(f, "In parsed svd file, the field {} in {} is required but not found ", obj_name, field_name)
            },
            Self::OutputInTemplates { output, templates } => {
                write!(f, "output directory \"{}\" must not be inside template directory \"{}\"", output.display(), templates.display())
            },
            Self::StaticDirInTemplates { static_dir, templates } => {
                write!(f, "static directory \"{}\" must not be inside template directory \"{}\"", static_dir.display(), templates.display())
            }
            Self::UnsupportedCpu { name } => {
                write!(f, "Cpu of type {} is not supported.", name)
            }
        }
    }
}

impl std::error::Error for Error { }

impl<'a> Backend<'a> {
    /// Creates a new Backend 
    pub fn new(
        device: &'a Device, 
        template_dir: &'a PathBuf,
        output_dir: &'a PathBuf,
        ext: &'a str,
        opt: &'a OptimizationSettings,
        static_dir: &'a Path,
    ) -> Result<Self> {
        if !template_dir.try_exists()? || !template_dir.is_dir() {
            Err(Error::DirectoryDNE{
                name: "Template", 
                path: template_dir.to_path_buf()
            }.into())
        }
        else if !output_dir.try_exists()? || !output_dir.is_dir() {
            Err(Error::DirectoryDNE{
                name: "Output", 
                path: output_dir.to_path_buf()
            }.into())
        }
        else if output_dir.canonicalize()?.starts_with(template_dir.canonicalize()?) {
            // the static file copy would otherwise walk its own output
            Err(Error::OutputInTemplates{
                output: output_dir.to_path_buf(),
                templates: template_dir.to_path_buf()
            }.into())
        }
        else if resolved_path(static_dir)?.starts_with(template_dir.canonicalize()?) {
            Err(Error::StaticDirInTemplates {
                static_dir: static_dir.to_path_buf(),
                templates: template_dir.to_path_buf(),
            }.into())
        }
        else {
            let mut env = Environment::new();

            env.set_syntax(
                SyntaxConfig::builder()
                    .trim_blocks(true)
                    .lstrip_blocks(true)
                    .build()?
            );

            env.add_filter("oneline", filters::oneline);
            env.add_filter("hex", filters::hex);
            env.add_filter("read_enumeration", filters::read_enumeration);
            env.add_filter("write_enumeration", filters::write_enumeration);
            env.add_filter("bit_offset", filters::bit_offset);
            env.add_filter("bit_width", filters::bit_width);
            env.set_loader(path_loader(template_dir));
            Ok( Backend{device, env, template_dir, output_dir, static_dir, ext, opt} )
        }
    }

    /// Looks up a template. `None` if the template directory does not have it.
    fn get_template(
        &self, 
        name: &'static str
    ) -> Result<Option<Template<'_,'_>>> {
        match self.env.get_template(name) {
            Ok(template) => Ok(Some(template)),
            Err(e) if e.kind() == ErrorKind::TemplateNotFound => Ok(None),
            // the template exists, but cannot be loaded or compiled
            Err(e) => Err(e.into()),
        }
    }

    fn required_template(&self, name: &'static str) -> Result<Template<'_,'_>> {
        self.get_template(name)?.ok_or_else(|| {
            Error::NoReqTemplate {
                name,
                dir: self.template_dir.to_path_buf()
            }.into()
        })
    }

    /// Copies every non-`.j2` file under the template directory into the
    /// static directory, preserving relative paths. Returns the number of
    /// files copied.
    pub fn copy_static_files(&self) -> anyhow::Result<usize> {
        fn walk(dir: &Path, root: &Path, out: &Path, n: &mut usize) -> Result<()> {
            for entry in std::fs::read_dir(dir)? {
                let path = entry?.path();
                if path.is_dir() {
                    walk(&path, root, out, n)?;
                } else if path.extension().and_then(|e| e.to_str()) != Some("j2") {
                    let dest = out.join(path.strip_prefix(root)?);
                    if let Some(parent) = dest.parent() {
                        std::fs::create_dir_all(parent)?;
                    }
                    std::fs::copy(&path, &dest)?;
                    *n += 1;
                }
            }
            Ok(())
        }

        let mut n = 0;
        std::fs::create_dir_all(self.static_dir)?;
        walk(self.template_dir, self.template_dir, self.static_dir, &mut n)?;
        Ok(n)
    }

    pub fn render_general(&self) -> anyhow::Result<bool> {
        const TEMPLATE : &str = "general.j2";
        let Some(template) = self.get_template(TEMPLATE)? else {
            return Ok(false);
        };
        let out = template.render(context! {
            license            => &self.device.license_text,
            vendor             => &self.device.vendor,
            vendor_id          => &self.device.vendor_id,
            name               => &self.device.name,
            series             => &self.device.series, 
            version            => &self.device.version,
            description        => &self.device.description,
            svd_schema_version => &self.device.schema_version,
        })?;

        let path = self.output_dir.join(format!("general.{}", self.ext));
        std::fs::write(path, out.as_bytes())?;
        Ok(true)
    }

    pub fn render_cpu(&self) -> anyhow::Result<bool> {
        const TEMPLATE : &str = "cpu.j2";
        let Some(template) = self.get_template(TEMPLATE)? else {
            return Ok(false)
        };
        let cpu = self.device.cpu.as_ref().ok_or(Error::NoReqData{
            obj_name: "device",
            field_name: "cpu"
        })?;

        let exceptions = arch::core_exceptions(cpu)?;

        let out = template.render(context! {
            license        => &self.device.license_text,
            device_name    => &self.device.name,
            core_exceptions => Value::from(Serde(&exceptions)),
            name           => &cpu.name,
            rev            => &cpu.revision,
            endian         => cpu.endian.as_str(),
            mpu            => &cpu.mpu_present,
            fpu            => &cpu.fpu_present,
            vtor_present   => &cpu.vtor_present,
            num_nvic_bits  => &cpu.nvic_priority_bits,
            num_interrupts => &cpu.device_num_interrupts
        })?;

        let path = self.output_dir.join(format!("cpu.{}", self.ext));
        std::fs::write(path, out.as_bytes())?;
        Ok(true)
    }

    /// Renders the optional `interrupts.j2` with the core exceptions of the
    /// cpu and the interrupts declared by the svd.
    pub fn render_interrupts(&self) -> anyhow::Result<bool> {
        const TEMPLATE : &str = "interrupts.j2";
        let Some(template) = self.get_template(TEMPLATE)? else {
            return Ok(false)
        };
        let cpu = self.device.cpu.as_ref().ok_or(Error::NoReqData{
            obj_name: "device",
            field_name: "cpu"
        })?;

        let out = template.render(context! {
            license         => &self.device.license_text,
            device_name     => &self.device.name,
            extension       => self.ext,
            core_exceptions => Value::from(Serde(arch::core_exceptions(cpu)?)),
            interrupts      => Value::from(Serde(arch::device_interrupts(self.device)?)),
        })?;

        let path = self.output_dir.join(format!("interrupts.{}", self.ext));
        std::fs::write(path, out.as_bytes())?;
        Ok(true)
    }

    /// Renders `peripheral.j2` once per group of peripherals that share a
    /// layout, into `<file_stem>.<ext>`, and then the optional
    /// `peripherals.j2` once, with all of them.
    pub fn render_peripherals(
        &self, 
        debug: bool, 
        omit_peripherals: bool
    ) -> anyhow::Result<bool> {
        const TEMPLATE : &str = "peripheral.j2";
        const INDEX_TEMPLATE : &str = "peripherals.j2";
        let template = self.required_template(TEMPLATE)?;

        // Merge instances by layout, then optimize each unique layout once.
        // The specs are cloned so the optimizer can mutate them; instances
        // stay borrowed from the device.
        let merged_peripherals: HashMap<String, (Peripheral, Vec<&Peripheral>)> =
            merge(&self.device.peripherals, debug)
                .into_iter()
                .map(|(name, (spec, instances))| {
                    let mut spec = spec.clone();
                    if self.opt.merge_register_fields {
                        optimizer::optimize_peripheral(&mut spec, debug);
                    }
                    (name, (spec, instances))
                })
                .collect();

        for (peripheral_name, (spec, instances)) in &merged_peripherals {

            let out = template.render(context! {
                license         => &self.device.license_text,
                device_name     => &self.device.name,
                peripheral_name => peripheral_name,
                spec            => Value::from(Serde(spec)),
                instances       => Value::from(Serde(instances)),
                extension       => self.ext,
                bsplib_include  => bsplib_include_path(self.output_dir, self.static_dir)?
            }).with_context(|| format!(
                "failed to render {} for peripheral \"{}\"", TEMPLATE, peripheral_name
            ))?;
            let path_str = format!("{}.{}", peripheral_name.to_lowercase(), self.ext);
            let path = self.output_dir.join(path_str);
            std::fs::write(&path, out.as_bytes()).with_context(|| format!(
                "failed to write \"{}\" for peripheral \"{}\"", path.display(), peripheral_name
            ))?;
        }

        if !omit_peripherals && let Some(index) = self.get_template(INDEX_TEMPLATE)? {
            let out = index.render(context! {
                license     => &self.device.license_text,
                device_name => &self.device.name,
                peripherals => Value::from(Serde(&merged_peripherals)),
                extension   => self.ext,
            }).with_context(|| format!("failed to render {}", INDEX_TEMPLATE))?;
            let path = self.output_dir.join(format!("peripherals.{}", self.ext));
            std::fs::write(path, out.as_bytes())?;
            return Ok(true)
        }
        Ok(false)
    }
}

/// Resolve a path lexically and canonicalize the longest existing prefix.
fn resolved_path(path: &Path) -> Result<PathBuf> {
    let cwd = std::env::current_dir()?;
    let absolute = if path.is_absolute() { path.to_path_buf() } else { cwd.join(path) };
    let mut normalized = PathBuf::new();
    for component in absolute.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                if normalized.file_name().is_some() {
                    normalized.pop();
                } else if !normalized.has_root() {
                    normalized.push(component.as_os_str());
                }
            }
            _ => normalized.push(component.as_os_str()),
        }
    }

    let mut existing = normalized.clone();
    let mut suffix = Vec::new();
    while !existing.exists() {
        if let Some(name) = existing.file_name() {
            suffix.push(name.to_os_string());
            existing.pop();
        } else {
            break;
        }
    }
    let mut resolved = existing.canonicalize()?;
    for component in suffix.iter().rev() {
        resolved.push(component);
    }
    Ok(resolved)
}

/// Return the include prefix from generated peripheral files to `static_dir/bsplib`.
/// Both paths are interpreted from the current working directory; the static
/// directory need not exist before static files are copied.
fn bsplib_include_path(output_dir: &Path, static_dir: &Path) -> Result<String> {
    let from = resolved_path(output_dir)?;
    let to = resolved_path(static_dir)?;
    let from_parts: Vec<OsString> = from.components().map(|c| c.as_os_str().to_os_string()).collect();
    let to_parts: Vec<OsString> = to.components().map(|c| c.as_os_str().to_os_string()).collect();
    let common = from_parts.iter().zip(&to_parts).take_while(|(a, b)| a == b).count();

    let mut relative = PathBuf::new();
    for _ in common..from_parts.len() {
        relative.push("..");
    }
    for part in &to_parts[common..] {
        relative.push(part);
    }
    relative.push("bsplib");

    let include = relative.to_string_lossy().replace('\\', "/");
    Ok(format!("{}/", include))
}

   
