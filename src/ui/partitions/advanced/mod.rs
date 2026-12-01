use gettextrs::gettext;
use relm4::gtk;

use crate::{
    modules::disk::LinuxFs,
    ui::list::list_model::{ListItemGeneric, WithIdAndTitle},
};

pub mod add_partition_dialog;
pub mod disk_group;
pub mod partition_row;

/// Linux filesystem formats for use with `Content::Filesystem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinuxFsUI {
    Ext4,
    Xfs,
    F2fs,
    Bcachefs,
    Exfat,
    Ntfs,
    Vfat,
    Btrfs,
    Swap,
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
            Self::Vfat => LinuxFs::Ext4,
            Self::Swap => LinuxFs::Ext4,
        }
    }
    pub fn to_content_ui(&self) -> ContentUI {
        use LinuxFsUI::*;

        match self {
            Ext4 | Xfs | F2fs | Bcachefs | Exfat | Ntfs | Vfat => ContentUI::Filesystem,
            Btrfs => ContentUI::Btrfs,
            Swap => ContentUI::Swap,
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
            Self::Xfs,
            Self::F2fs,
            Self::Bcachefs,
            Self::Exfat,
            Self::Ntfs,
            Self::Vfat,
            Self::Swap,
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
    fn title(&self) -> String {
        self.as_str().to_string()
    }

    fn subtitle(&self) -> String {
        self.as_str().to_string()
    }
}

#[derive(Debug, Clone)]
pub enum ContentUI {
    Filesystem,
    Btrfs,
    Swap,
}

impl WithIdAndTitle for ContentUI {
    fn title(&self) -> String {
        match self {
            ContentUI::Filesystem => gettext("Basic filesystem"),
            ContentUI::Btrfs => gettext("Btrfs"),
            ContentUI::Swap => gettext("Swapfile"),
        }
    }

    fn subtitle(&self) -> String {
        match self {
            ContentUI::Filesystem => gettext("ext4, exfat, btrfs and others with single volume"),
            ContentUI::Btrfs => gettext("subvolume support"),
            ContentUI::Swap => gettext("swap space taken from disk"),
        }
    }
}

impl ContentUI {
    pub fn as_str(&self) -> &str {
        match self {
            ContentUI::Filesystem => "fs",
            ContentUI::Btrfs => "btrfs",
            ContentUI::Swap => "swap",
        }
    }
    pub fn from(str: &str) -> ContentUI {
        match str {
            "fs" => ContentUI::Filesystem,
            "btrfs" => ContentUI::Btrfs,
            "swap" => ContentUI::Swap,
            _ => ContentUI::Filesystem,
        }
    }
}

impl ContentUI {
    pub fn all_list() -> Vec<ContentUI> {
        vec![Self::Filesystem, Self::Btrfs, Self::Swap]
    }

    pub fn to_list_item(
        self,
        group: Option<gtk::CheckButton>,
        locale: Option<String>,
    ) -> ListItemGeneric<Self> {
        let selected: bool = matches!(self, ContentUI::Filesystem);
        ListItemGeneric {
            item: self,
            group,
            locale,
            selected,
        }
    }
    pub fn foo(&self) {}
}
