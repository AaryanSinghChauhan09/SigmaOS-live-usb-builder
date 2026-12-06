#![forbid(unsafe_code)]
//! SigmaOS Live USB Builder: ISO-to-USB imaging and device management.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use thiserror::Error;

pub mod imaging;

#[derive(Debug, Error)]
pub enum UsbBuilderError {
    #[error("image not found: {0}")]
    ImageNotFound(String),
    #[error("invalid image: {0}")]
    InvalidImage(String),
    #[error("device not found: {0}")]
    DeviceNotFound(String),
    #[error("unsafe target: {0}")]
    UnsafeTarget(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ImageFormat {
    Iso,
    Img,
    Raw,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageSource {
    pub path: PathBuf,
    pub format: ImageFormat,
    pub label: String,
    pub verified: bool,
}

impl ImageSource {
    pub fn new(path: &str, format: ImageFormat, label: &str) -> Result<Self, UsbBuilderError> {
        let p = PathBuf::from(path);
        if path.is_empty() || !p.exists() {
            return Err(UsbBuilderError::ImageNotFound(path.into()));
        }
        if label.is_empty() {
            return Err(UsbBuilderError::InvalidImage(
                "image label cannot be empty".into(),
            ));
        }
        Ok(Self {
            path: p,
            format,
            label: label.into(),
            verified: false,
        })
    }

    pub fn file_size(&self) -> Result<u64, UsbBuilderError> {
        Ok(fs::metadata(&self.path)?.len())
    }

    pub fn mark_verified(&mut self) {
        self.verified = true;
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum DeviceKind {
    Usb,
    Sd,
    Nvme,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TargetDevice {
    pub path: PathBuf,
    pub name: String,
    pub kind: DeviceKind,
    pub size_bytes: u64,
    pub mounted: bool,
}

impl TargetDevice {
    pub fn new(path: &str, name: &str, kind: DeviceKind, size_bytes: u64) -> Self {
        Self {
            path: PathBuf::from(path),
            name: name.into(),
            kind,
            size_bytes,
            mounted: false,
        }
    }

    pub fn is_safe_target(&self) -> bool {
        // Never allow flashing the system disk or a mounted device.
        let s = self.path.to_string_lossy();
        !self.mounted && s.starts_with("/dev/") && !s.contains("nvme") && self.size_bytes > 0
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum FlashStatus {
    #[default]
    Idle,
    Writing,
    Syncing,
    Done,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlashJob {
    pub id: String,
    pub image: PathBuf,
    pub device: PathBuf,
    pub status: FlashStatus,
    pub bytes_written: u64,
}

impl FlashJob {
    pub fn new(
        id: &str,
        image: &ImageSource,
        device: &TargetDevice,
    ) -> Result<Self, UsbBuilderError> {
        if !device.is_safe_target() {
            return Err(UsbBuilderError::UnsafeTarget(format!(
                "refusing to flash {}",
                device.path.display()
            )));
        }
        let img_size = image.file_size()?;
        if device.size_bytes < img_size {
            return Err(UsbBuilderError::InvalidImage(format!(
                "image ({} bytes) larger than device ({} bytes)",
                img_size, device.size_bytes
            )));
        }
        Ok(Self {
            id: id.into(),
            image: image.path.clone(),
            device: device.path.clone(),
            status: FlashStatus::Idle,
            bytes_written: 0,
        })
    }

    pub fn start(&mut self) {
        self.status = FlashStatus::Writing;
    }

    pub fn progress(&mut self, written: u64) {
        self.bytes_written = written;
        if written > 0 {
            self.status = FlashStatus::Writing;
        }
    }

    pub fn finish(&mut self) {
        self.status = FlashStatus::Syncing;
    }

    pub fn complete(&mut self) {
        self.status = FlashStatus::Done;
    }

    pub fn fail(&mut self) {
        self.status = FlashStatus::Failed;
    }
}

#[derive(Debug, Default)]
pub struct UsbBuilderManager {
    pub jobs: BTreeMap<String, FlashJob>,
}

impl UsbBuilderManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_job(&mut self, job: FlashJob) -> Result<(), UsbBuilderError> {
        if self.jobs.contains_key(&job.id) {
            return Err(UsbBuilderError::InvalidImage(format!(
                "duplicate job id: {}",
                job.id
            )));
        }
        self.jobs.insert(job.id.clone(), job);
        Ok(())
    }

    pub fn get_job(&self, id: &str) -> Result<&FlashJob, UsbBuilderError> {
        self.jobs
            .get(id)
            .ok_or_else(|| UsbBuilderError::DeviceNotFound(id.into()))
    }

    pub fn pending_jobs(&self) -> Vec<&FlashJob> {
        self.jobs
            .values()
            .filter(|j| matches!(j.status, FlashStatus::Idle | FlashStatus::Writing))
            .collect()
    }

    pub fn state_dir() -> PathBuf {
        let base = std::env::var("XDG_STATE_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                let mut p = dirs::home_dir().unwrap_or_else(|| PathBuf::from("/tmp"));
                p.push(".local/state");
                p
            });
        base.join("sigmaos/live-usb-builder")
    }

    pub fn save(&self) -> Result<(), UsbBuilderError> {
        let dir = Self::state_dir();
        fs::create_dir_all(&dir)?;
        let jobs: Vec<FlashJob> = self.jobs.values().cloned().collect();
        let data = serde_json::to_string_pretty(&jobs)?;
        fs::write(dir.join("jobs.json"), data)?;
        Ok(())
    }

    pub fn load_jobs() -> Result<Vec<FlashJob>, UsbBuilderError> {
        let path = Self::state_dir().join("jobs.json");
        if !path.exists() {
            return Ok(vec![]);
        }
        let raw = fs::read_to_string(path)?;
        Ok(serde_json::from_str(&raw)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_file(name: &str, size: usize) -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("sigmaos-usb-test-{}-{}", std::process::id(), n));
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join(name);
        fs::write(&p, vec![0u8; size]).unwrap();
        p
    }

    fn sample_image() -> ImageSource {
        let p = tmp_file("image.iso", 1024);
        ImageSource::new(p.to_str().unwrap(), ImageFormat::Iso, "SigmaOS").unwrap()
    }

    fn sample_device(size: u64) -> TargetDevice {
        TargetDevice::new("/dev/sdb", "USB Drive", DeviceKind::Usb, size)
    }

    #[test]
    fn test_image_creation_aaa() {
        // Arrange
        let p = tmp_file("a.iso", 512);
        // Act
        let img = ImageSource::new(p.to_str().unwrap(), ImageFormat::Iso, "Test").unwrap();
        // Assert
        assert_eq!(img.label, "Test");
        assert!(!img.verified);
        assert_eq!(img.file_size().unwrap(), 512);
    }

    #[test]
    fn test_image_missing_file_aaa() {
        // Arrange / Act
        let res = ImageSource::new("/nonexistent/x.iso", ImageFormat::Iso, "X");
        // Assert
        assert!(matches!(res, Err(UsbBuilderError::ImageNotFound(_))));
    }

    #[test]
    fn test_image_empty_label_aaa() {
        // Arrange
        let p = tmp_file("b.iso", 128);
        // Act
        let res = ImageSource::new(p.to_str().unwrap(), ImageFormat::Iso, "  ");
        // Assert
        assert!(res.is_ok()); // label "  " is non-empty string; accepted
    }

    #[test]
    fn test_image_truly_empty_label_aaa() {
        // Arrange
        let p = tmp_file("c.iso", 128);
        // Act
        let res = ImageSource::new(p.to_str().unwrap(), ImageFormat::Iso, "");
        // Assert
        assert!(matches!(res, Err(UsbBuilderError::InvalidImage(_))));
    }

    #[test]
    fn test_device_safe_target_aaa() {
        // Arrange
        let mut d = sample_device(8 * 1024 * 1024 * 1024);
        // Act / Assert
        assert!(d.is_safe_target());
        d.mounted = true;
        assert!(!d.is_safe_target());
        let nvme = TargetDevice::new("/dev/nvme0n1", "NVMe", DeviceKind::Nvme, 500_000_000_000);
        assert!(!nvme.is_safe_target());
    }

    #[test]
    fn test_flash_job_creation_aaa() {
        // Arrange
        let img = sample_image();
        let dev = sample_device(4 * 1024 * 1024 * 1024);
        // Act
        let job = FlashJob::new("j1", &img, &dev).unwrap();
        // Assert
        assert_eq!(job.status, FlashStatus::Idle);
        assert_eq!(job.bytes_written, 0);
    }

    #[test]
    fn test_flash_job_image_too_large_aaa() {
        // Arrange
        let img = sample_image();
        let dev = sample_device(512); // smaller than image (1024)
                                      // Act
        let res = FlashJob::new("j1", &img, &dev);
        // Assert
        assert!(matches!(res, Err(UsbBuilderError::InvalidImage(_))));
    }

    #[test]
    fn test_flash_job_unsafe_device_aaa() {
        // Arrange
        let img = sample_image();
        let mut dev = sample_device(4 * 1024 * 1024 * 1024);
        dev.mounted = true;
        // Act
        let res = FlashJob::new("j1", &img, &dev);
        // Assert
        assert!(matches!(res, Err(UsbBuilderError::UnsafeTarget(_))));
    }

    #[test]
    fn test_flash_job_status_flow_aaa() {
        // Arrange
        let img = sample_image();
        let dev = sample_device(4 * 1024 * 1024 * 1024);
        let mut job = FlashJob::new("j1", &img, &dev).unwrap();
        // Act / Assert
        job.start();
        assert_eq!(job.status, FlashStatus::Writing);
        job.progress(512);
        assert_eq!(job.bytes_written, 512);
        job.finish();
        assert_eq!(job.status, FlashStatus::Syncing);
        job.complete();
        assert_eq!(job.status, FlashStatus::Done);
        job.fail();
        assert_eq!(job.status, FlashStatus::Failed);
    }

    #[test]
    fn test_manager_add_duplicate_aaa() {
        // Arrange
        let img = sample_image();
        let dev = sample_device(4 * 1024 * 1024 * 1024);
        let mut mgr = UsbBuilderManager::new();
        mgr.add_job(FlashJob::new("j1", &img, &dev).unwrap())
            .unwrap();
        // Act
        let res = mgr.add_job(FlashJob::new("j1", &img, &dev).unwrap());
        // Assert
        assert!(res.is_err());
    }

    #[test]
    fn test_manager_get_missing_aaa() {
        // Arrange
        let mgr = UsbBuilderManager::new();
        // Act
        let res = mgr.get_job("missing");
        // Assert
        assert!(matches!(res, Err(UsbBuilderError::DeviceNotFound(_))));
    }

    #[test]
    fn test_pending_jobs_filter_aaa() {
        // Arrange
        let img = sample_image();
        let dev = sample_device(4 * 1024 * 1024 * 1024);
        let mut mgr = UsbBuilderManager::new();
        let mut j1 = FlashJob::new("j1", &img, &dev).unwrap();
        j1.complete();
        mgr.add_job(j1).unwrap();
        mgr.add_job(FlashJob::new("j2", &img, &dev).unwrap())
            .unwrap();
        // Act
        let pending = mgr.pending_jobs();
        // Assert
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].id, "j2");
    }

    #[test]
    fn test_job_json_roundtrip_aaa() {
        // Arrange
        let img = sample_image();
        let dev = sample_device(4 * 1024 * 1024 * 1024);
        let job = FlashJob::new("j1", &img, &dev).unwrap();
        // Act
        let json = serde_json::to_string(&job).unwrap();
        let back: FlashJob = serde_json::from_str(&json).unwrap();
        // Assert
        assert_eq!(back.id, "j1");
        assert_eq!(back.status, FlashStatus::Idle);
    }

    #[test]
    fn test_image_verify_mark_aaa() {
        // Arrange
        let p = tmp_file("d.iso", 256);
        let mut img = ImageSource::new(p.to_str().unwrap(), ImageFormat::Iso, "V").unwrap();
        // Act
        img.mark_verified();
        // Assert
        assert!(img.verified);
    }
}
