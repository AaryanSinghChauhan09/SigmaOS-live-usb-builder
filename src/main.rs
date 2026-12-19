// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]
//! sigmaos-live-usb-builder — flash live USB images for SigmaOS.
use sigmaos_live_usb_builder::imaging;
use sigmaos_live_usb_builder::*;
use std::path::PathBuf;
use std::process::exit;

fn usage() -> ! {
    eprintln!("usage: sigmaos-live-usb-builder <command>");
    eprintln!("commands:");
    eprintln!("  devices                     list candidate block devices");
    eprintln!("  verify <image-path>         show image size");
    eprintln!("  flash <image> <device>      write image to device (e.g. /dev/sdb)");
    eprintln!("  list                        list recorded flash jobs");
    exit(2);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("devices") => match imaging::discover_devices() {
            Ok(devs) => {
                for d in devs {
                    println!(
                        "{}\t{}\t{} bytes\t{}",
                        d.path.display(),
                        d.name,
                        d.size_bytes,
                        if d.mounted { "mounted" } else { "" }
                    );
                }
            }
            Err(e) => {
                eprintln!("error: {e}");
                exit(1);
            }
        },
        Some("verify") => {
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
        Some("flash") => {
            let (image, device) = match (args.get(1), args.get(2)) {
                (Some(i), Some(d)) => (PathBuf::from(i), PathBuf::from(d)),
                _ => usage(),
            };
            // Resolve the device from /sys/block so mounted/size checks apply.
            let devs = match imaging::discover_devices() {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("error: cannot enumerate devices: {e}");
                    exit(1);
                }
            };
            let target = match devs.iter().find(|d| d.path == device) {
                Some(t) => t.clone(),
                None => {
                    eprintln!(
                        "error: {} not found — run 'devices' to list targets",
                        device.display()
                    );
                    exit(1);
                }
            };
            let src = ImageSource::new(&image.to_string_lossy(), ImageFormat::Raw, "cli")
                .unwrap_or_else(|e| {
                    eprintln!("error: {e}");
                    exit(1);
                });
            let id = format!("job-{}", std::process::id());
            let job = match FlashJob::new(&id, &src, &target) {
                Ok(j) => j,
                Err(e) => {
                    eprintln!("error: {e}");
                    exit(1);
                }
            };
            println!(
                "flashing {} -> {} ({} bytes)",
                image.display(),
                device.display(),
                src.file_size().unwrap_or(0)
            );
            let result = imaging::flash_image(&image, &device, |written| {
                eprint!("\r  {} MiB written", written / (1024 * 1024));
            });
            eprintln!();
            let mut mgr = UsbBuilderManager::new();
            let mut job = job;
            match result {
                Ok(n) => {
                    job.complete();
                    println!("done: {n} bytes written and synced");
                }
                Err(ref e) => {
                    job.fail();
                    eprintln!("error: flash failed: {e}");
                }
            }
            job.bytes_written = match &result {
                Ok(n) => *n,
                Err(_) => job.bytes_written,
            };
            let _ = mgr.add_job(job);
            let _ = mgr.save();
            if result.is_err() {
                exit(1);
            }
        }
        Some("list") => match UsbBuilderManager::load_jobs() {
            Ok(jobs) => {
                for j in jobs {
                    println!(
                        "{} [{:?}] {} -> {}",
                        j.id,
                        j.status,
                        j.image.display(),
                        j.device.display()
                    );
                }
            }
            Err(e) => {
                eprintln!("error: {e}");
                exit(1);
            }
        },
        _ => usage(),
    }
}
