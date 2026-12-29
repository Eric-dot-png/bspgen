use clap::{Parser, ValueEnum};
use std::path::{Path, PathBuf};

#[derive(Copy, Clone, Debug, PartialOrd, PartialEq, Eq, ValueEnum)]
pub enum OptimizationLevel {
    #[value(name="0")]
    Zero,

    #[value(name="1")]
    One,
}

/// BSP source code generator 
#[derive(Parser,Debug)]
#[command(version, about="Generate a bsp from a set of templates", long_about=None)]
pub struct Args {
    /// Input SVD file to generate from 
    pub svd: PathBuf,

    /// File extension
    #[arg(short, long, default_value="h")]
    pub ext: String,

    /// Code generation template: the name of a built-in template (e.g. cpp)
    /// or a path to a template directory. An existing directory takes
    /// precedence over a built-in of the same name.
    #[arg(short, long, default_value="cpp")]
    pub templates: PathBuf,

    /// Optimizer level
    #[arg(short='O', value_enum, default_value_t=OptimizationLevel::Zero)]
    pub opt: OptimizationLevel,

    /// Output directory
    #[arg(short, long, default_value=".")]
    pub output: PathBuf,

    /// Directory where static template files are copied (defaults to the output directory)
    #[arg(long)]
    pub static_dir: Option<PathBuf>,
    
    /// Configuration for peripheral naming 
    #[arg(short, long)]
    pub name_config: Option<PathBuf>,

    /// Flag to tell the generator to only generate peripheral files.
    /// Note that this WILL NOT generate the 'peripherals.<ext>' file.
    #[arg(short,long)]
    pub peripherals_only: bool,

    #[arg(short, long)]
    pub debug: bool, 

    #[arg(short, long)]
    pub verbose: bool,
}

pub fn parse_args() -> Args {
    Args::parse()
}

/// Directories that may hold the built-in templates, in search order.
fn builtin_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(dir) = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|p| p.to_path_buf())) {
        roots.push(dir.join("templates"));
    }
    roots.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("templates"));
    roots
}

/// Names of the built-in templates that can be selected with `-t <name>`.
fn builtin_names() -> Vec<String> {
    let mut names: Vec<String> = builtin_roots()
        .iter()
        .filter_map(|root| std::fs::read_dir(root).ok())
        .flatten()
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names.dedup();
    names
}

/// Resolve the `--templates` argument to a template directory.
///
/// An existing directory is used as-is so users can supply their own
/// templates. Otherwise a bare name is looked up among the built-in templates.
pub fn resolve_template_dir(arg: &Path) -> anyhow::Result<PathBuf> {
    if arg.is_dir() {
        return Ok(arg.to_path_buf());
    }

    if arg.components().count() == 1 && 
        let Some(found) = builtin_roots().into_iter()
                                         .map(|root| root.join(arg))
                                         .find(|p| p.is_dir()) {
        return Ok(found);
    }

    anyhow::bail!(
        "template '{}' is not a directory or a built-in template (built-in: {})",
        arg.display(),
        builtin_names().join(", ")
    )
}
