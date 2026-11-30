#![forbid(unsafe_code)]
//! sigmaos-live-usb-builder — flash live USB images for SigmaOS.
use sigmaos_live_usb_builder::*;
use std::process::exit;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("verify") => {
            // Verify an image exists and report size.
            let path = args.get(1).cloned().unwrap_or_default();
            let p = std::path::Path::new(&path);
            match std::fs::metadata(p) {
                Ok(m) => println!("{}: {} bytes", path, m.len()),
                Err(e) => {
                    eprintln!("error: {e}");
                    exit(1);
                }
            }
        }
        Some("list") => match UsbBuilderManager::load_jobs() {
            Ok(jobs) => {
                for j in jobs {
                    println!(
                        "{} [{}] {} -> {}",
                        j.id,
                        format!("{:?}", j.status),
                        j.image.display(),
                        j.device.display()
                    );
                }
            }
            Err(e) => eprintln!("error: {e}"),
        },
        _ => {
            println!("Usage: sigmaos-live-usb-builder <command>");
            println!("  verify <image-path>");
            println!("  list");
        }
    }
}
