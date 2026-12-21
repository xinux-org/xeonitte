use serde::Serialize;

use crate::modules::disk::DiskLayout;

pub mod advanced_disks;
pub mod hibernation;
pub mod luks_password;
pub mod partition_page;
pub mod whole_disk;

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum PartitionMethod {
    Basic,
    Advanced,
}

#[derive(Debug, Clone)]
pub enum DiskPartitionMsg {
    Add(DiskLayout),
    Delete(DiskLayout),
}

// Basic (single disk) & Advanced mode (multi disk)
#[derive(Debug, Clone)]
pub enum PartitionSchema {
    FullDisk(FullDiskOptions),
    Custom(Vec<DiskLayout>),
}

#[derive(Serialize, Debug, Clone, Default)]
pub struct FullDiskOptions {
    // usb-JMicron_XXXXXX
    pub disk_id: String,
    // nvme0n1
    pub disk_name: String,
    pub encryption: bool,
    pub hibernation: bool,
    pub passphrase: Option<String>,
    pub disk_size: u64,
}

#[deprecated(
    note = "Custom parition handled in src/modules/disk/generate.rs and this will be removed"
)]
#[derive(Serialize, Debug, Clone)]
pub struct CustomPartition {
    pub format: Option<String>,
    pub mountpoint: Option<String>,
    pub device: String,
    pub size: u64,
    pub encrypt: bool,
    pub is_full: bool,
}
