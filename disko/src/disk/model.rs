use std::collections::HashMap;

use serde::Serialize;

#[derive(Serialize, Debug, Clone)]
pub struct CustomPartition {
    pub format: Option<String>,
    pub mountpoint: Option<String>,
    pub device: String,
    pub size: u64,
    pub encrypt: bool,
    pub is_full: bool,
}

#[derive(Serialize, Debug, Clone)]
pub struct FullDiskOptions {
    pub device: String,
    pub encryption: bool,
    pub hibernation: bool,
    pub passphrase: Option<String>,
    pub disk_size: u64,
}

#[derive(Serialize, Debug, Clone)]
pub struct CustomOptions {
    pub partitions: HashMap<String, CustomPartition>,
    pub encryption: bool,
    pub passphrase: Option<String>,
    pub disk_size: u64,
}

#[derive(Serialize, Debug, Clone)]
pub enum PartitionSchema {
    FullDisk(FullDiskOptions),
    Custom(CustomOptions),
}
