mod cli;
mod backend;
mod resolve;
mod naming;
mod optimizer;

use svd_rs::Device;
use std::path::PathBuf;
use std::io::Read;

use backend::Backend;
use optimizer::OptimizationSettings;
use crate::cli::{OptimizationLevel};
use crate::naming::NamingConfig;

fn parse_xml(path: PathBuf) -> anyhow::Result<Device> {
    // open the file and read the raw xml into a string 
    let xml = &mut String::new();
    std::fs::File::open(path)?.read_to_string(xml)?;
    
    // Certain vendors do not use the standardized language for cmsis svd files
    // so we need to pre-process and fix the data
    const REPLACEMENTS : [(&str, &str); 1] = [ ("writeonce", "writeOnce") ];
    for (old,new) in REPLACEMENTS {
        *xml = xml.replace(old,new);
    }

    // forward to the svd parser.
    svd_parser::parse(xml)
}

fn settings_for(opt: OptimizationLevel) -> OptimizationSettings {
    OptimizationSettings {
        merge_register_fields: opt >= OptimizationLevel::One
    }
}

fn main() -> anyhow::Result<()> {
    let args = cli::parse_args();

    let mut device : Device = parse_xml(args.svd)?;
    if args.debug {
        println!("Parsed device xml/svd file");
    }


    let naming = args.name_config.map(|v| NamingConfig::load(&v)).transpose()?;

    // Resolve inheritance before filtering so ignored peripherals can still
    // serve as parents for peripherals that remain in the output.
    resolve::peripheral_derivations(&mut device)?;
    if let Some(name_config) = naming { 
        naming::filter_ignored(&name_config, &mut device.peripherals)?;
        naming::apply(&name_config, &mut device.peripherals);
    }
    resolve::enums(&mut device);
    if args.debug {
        println!("Device naming, derivation, and enums resolved.")
    }

    let templates = cli::resolve_template_dir(&args.templates)?;
    let opt_settings = settings_for(args.opt);
    let backend = Backend::new(
        &device, 
        &templates, 
        &args.output, 
        &args.ext,
        &opt_settings,
        args.static_dir.as_ref().unwrap_or(&args.output),
    )?;
    if args.debug {
        println!("Backend created successfully");
    }

    if !args.peripherals_only {
        let copied = backend.copy_static_files()?;
        if args.debug {
            println!("Copied {} static file(s)", copied);
        }
    }

    if !args.peripherals_only {
        let rendered = backend.render_general()?;
        if !rendered && args.debug {
            println!("Warning: general info template not rendered")
        }
    }
    
    if !args.peripherals_only {
        let rendered = backend.render_cpu()?;
        if !rendered && args.debug {
            println!("Warning: cpu info template not rendered")
        }
    }

    if !args.peripherals_only {
        let rendered = backend.render_interrupts()?;
        if !rendered && args.debug {
            println!("Warning: interrupts template not rendered")
        }
    }

    let rendered_extra = backend.render_peripherals(args.debug && args.verbose, 
                                                    args.peripherals_only)?;
    if args.debug {
        if !rendered_extra {
            println!("Warning: did not render top-level peripherals file")
        }
        println!("Rendered peripherals");
    }

    Ok(())
}
