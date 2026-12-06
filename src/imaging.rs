//! Real imaging: stream an image file to a block device and discover
//! candidate USB devices under `/sys/block`.

use crate::{TargetDevice, UsbBuilderError};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

const CHUNK: usize = 4 * 1024 * 1024;

/// Copy `src` to `dst` in chunks, reporting cumulative bytes via `cb`.
/// `dst` is opened for writing without truncation (block devices
/// reject truncate).
pub fn copy_with_progress(src: &Path, dst: &Path, mut cb: impl FnMut(u64)) -> io::Result<u64> {
    let mut input = File::open(src)?;
    let mut output = OpenOptions::new().write(true).open(dst)?;
    let mut buf = vec![0u8; CHUNK];
    let mut written = 0u64;
    loop {
        let n = input.read(&mut buf)?;
        if n == 0 {
            break;
        }
        output.write_all(&buf[..n])?;
        written += n as u64;
        cb(written);
    }
    output.flush()?;
    output.sync_all()?;
    Ok(written)
}

/// Flash `image` onto `device`; returns bytes written. Caller is
/// responsible for the `is_safe_target` check (done by `FlashJob::new`).
pub fn flash_image(
    image: &Path,
    device: &Path,
    cb: impl FnMut(u64),
) -> Result<u64, UsbBuilderError> {
    if !image.is_file() {
        return Err(UsbBuilderError::ImageNotFound(image.display().to_string()));
    }
    if !device.exists() {
        return Err(UsbBuilderError::DeviceNotFound(
            device.display().to_string(),
        ));
    }
    Ok(copy_with_progress(image, device, cb)?)
}

/// Devices currently mounted, from `/proc/mounts` sources.
fn mounted_devices() -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(text) = fs::read_to_string("/proc/mounts") {
        for line in text.lines() {
            if let Some(src) = line.split_whitespace().next() {
                if let Some(name) = src.strip_prefix("/dev/") {
                    // /dev/sda1 -> sda1; whole-disk mounts match sda too.
                    out.push(name.to_string());
                }
            }
        }
    }
    out
}

fn is_mounted(dev_name: &str, mounted: &[String]) -> bool {
    mounted.iter().any(|m| {
        m == dev_name
            || m.strip_prefix(dev_name)
                .map(|rest| {
                    rest.starts_with('p') || rest.chars().next().is_some_and(|c| c.is_ascii_digit())
                })
                .unwrap_or(false)
    })
}

/// Discover block devices under `/sys/block`. Reads `size`
/// (512-byte sectors); mounted devices are flagged via `/proc/mounts`.
pub fn discover_devices() -> io::Result<Vec<TargetDevice>> {
    let mounted = mounted_devices();
    let mut out = Vec::new();
    for entry in fs::read_dir("/sys/block")? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().to_string();
        // Skip partitions (sda1) and virtual devices.
        if name.contains(char::is_numeric) || name.starts_with("loop") {
            continue;
        }
        let dir = entry.path();
        let size_sectors: u64 = fs::read_to_string(dir.join("size"))
            .ok()
            .and_then(|s| s.trim().parse().ok())
            .unwrap_or(0);
        let kind = if name.starts_with("mmc") || name.starts_with("sd") {
            crate::DeviceKind::Sd
        } else {
            crate::DeviceKind::Usb
        };
        out.push(TargetDevice {
            path: PathBuf::from(format!("/dev/{name}")),
            name: name.clone(),
            kind,
            size_bytes: size_sectors * 512,
            mounted: is_mounted(&name, &mounted),
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_writes_all_bytes_with_progress_aaa() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path().join("img.bin");
        let dst = tmp.path().join("dev.bin");
        let data: Vec<u8> = (0..100_000u32).map(|i| (i % 251) as u8).collect();
        fs::write(&src, &data).unwrap();
        fs::write(&dst, vec![0u8; data.len()]).unwrap();
        let mut last = 0u64;
        let written = copy_with_progress(&src, &dst, |n| last = n).unwrap();
        assert_eq!(written, data.len() as u64);
        assert_eq!(last, data.len() as u64);
        assert_eq!(fs::read(&dst).unwrap(), data);
    }

    #[test]
    fn flash_image_missing_source_fails_aaa() {
        let tmp = tempfile::tempdir().unwrap();
        let dev = tmp.path().join("dev");
        fs::write(&dev, b"").unwrap();
        let r = flash_image(&tmp.path().join("nope"), &dev, |_| {});
        assert!(matches!(r, Err(UsbBuilderError::ImageNotFound(_))));
    }

    #[test]
    fn discover_devices_runs_on_sysfs_aaa() {
        // /sys/block always exists on Linux; result may be empty in CI.
        let devs = discover_devices().unwrap();
        for d in &devs {
            assert!(d.path.starts_with("/dev/"));
            assert!(d.size_bytes % 512 == 0 || d.size_bytes == 0);
        }
    }
}
