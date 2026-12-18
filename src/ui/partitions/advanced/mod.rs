use relm4::gtk;

use crate::{
    modules::disk::{LinuxFs, PartitionSize},
    ui::list::list_model::{ListItemGeneric, WithIdAndTitle},
};

pub mod add_partition_dialog;
pub mod disk_group;
pub mod partition_row;

/// Linux filesystem formats for use with `Content::Filesystem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinuxFsUI {
    // order made intentional based on most used
    Ext4,
    Vfat,
    Btrfs,
    Swap,
    Xfs,
    F2fs,
    Exfat,
    Ntfs,
    Bcachefs,
}

impl LinuxFsUI {
    // vfat & swap matches separately in AddPartitionDialogInput::Apply so we skip
    pub fn to_linux_fs(&self) -> LinuxFs {
        match self {
            Self::Ext4 => LinuxFs::Ext4,
            Self::Btrfs => LinuxFs::Btrfs,
            Self::Xfs => LinuxFs::Xfs,
            Self::F2fs => LinuxFs::F2fs,
            Self::Bcachefs => LinuxFs::Bcachefs,
            Self::Exfat => LinuxFs::Exfat,
            Self::Ntfs => LinuxFs::Ntfs,
            Self::Vfat | Self::Swap => unreachable!(),
        }
    }
    pub fn is_multi_selection(&self) -> bool {
        use LinuxFsUI::*;

        match self {
            Ext4 | Xfs | F2fs | Bcachefs | Exfat | Ntfs | Vfat => true,
            Btrfs | Swap => false,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Ext4 => "ext4",
            Self::Xfs => "xfs",
            Self::F2fs => "f2fs",
            Self::Bcachefs => "bcachefs",
            Self::Exfat => "exfat",
            Self::Ntfs => "ntfs",
            Self::Vfat => "vfat",
            Self::Btrfs => "btrfs",
            Self::Swap => "swap",
        }
    }

    pub fn all_list() -> Vec<LinuxFsUI> {
        vec![
            Self::Ext4,
            Self::Btrfs,
            Self::Vfat,
            Self::Swap,
            Self::Xfs,
            Self::F2fs,
            Self::Bcachefs,
            Self::Exfat,
            Self::Ntfs,
        ]
    }

    pub fn to_list_item(
        self,
        group: Option<gtk::CheckButton>,
        locale: Option<String>,
    ) -> ListItemGeneric<Self> {
        let selected: bool = matches!(self, LinuxFsUI::Ext4);
        ListItemGeneric {
            item: self,
            group,
            locale,
            selected,
        }
    }
}

impl WithIdAndTitle for LinuxFsUI {
    fn title(&self) -> &'static str {
        self.as_str()
    }

    fn subtitle(&self) -> &'static str {
        ""
    }
}

pub fn to_disko_str_ui(size: &PartitionSize) -> String {
    let size = size.to_disko_str();
    let error = "Cannot get size with units into UI".to_string();
    if size.is_empty() {
        return error;
    }

    // Examples:
    // 1) 42M + B = 42 MB
    // 2) 100% = 100%
    size.chars()
        .last()
        .map(|l| match l {
            l if l == "%".chars().next().unwrap() => size.replace(l, &format!("Remaining {}", l)),
            _ => size.replace(l, &format!(" {}iB", l)),
        })
        .unwrap_or(error)
}

#[derive(Debug, Clone, Copy)]
pub enum SizeUnit {
    MiB,
    GiB,
    TiB,
}

#[derive(Debug)]
pub struct Size {
    unit: SizeUnit,
    size: u64,
}

impl SizeUnit {
    fn mib_factor(self) -> u64 {
        match self {
            Self::MiB => 1,
            Self::GiB => 1 << 10,
            Self::TiB => 1 << 20,
        }
    }
}

impl std::fmt::Display for SizeUnit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s: &str = match self {
            Self::MiB => "MiB",
            Self::GiB => "GiB",
            Self::TiB => "TiB",
        };
        write!(f, "{s}")
    }
}

impl std::fmt::Display for Size {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {}", self.size, self.unit)
    }
}

impl Size {
    fn to_mib(&self) -> u64 {
        self.size * self.unit.mib_factor()
    }
}
