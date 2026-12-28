use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use disko::disk::{
    BtrfsContent, BtrfsSubvolume, Content, DiscardPolicy, DiskLayout, Fs, GiB, LUKS_PASSWORD_FILE,
    LayoutError, LinuxFs, LuksContent, PartitionDef, PartitionSize, Size as DiskSize, Size,
    SwapContent, layouts_to_nix_module,
};

const SDA: &str = "/dev/disk/by-id/ata-Samsung_990_EVO_500GB_MAIN";
const SDB: &str = "/dev/disk/by-id/ata-WDC_WD10EZEX_1TB_DATA";

const G500: u64 = 500 * 1024 * 1024 * 1024;
const G40: u64 = 40 * 1024 * 1024 * 1024;

pub fn run(out_dir: &str) {
    fs::create_dir_all(out_dir).expect("failed to create output directory");

    // canonical (unencrypted)
    write(out_dir, "canonical-no-swap", canonical_no_swap());
    write(out_dir, "canonical-with-swap", canonical_with_swap());

    // LUKS encrypted
    write(out_dir, "luks-no-swap", patch_password_file(luks_no_swap()));
    write(
        out_dir,
        "luks-with-swap",
        patch_password_file(luks_with_swap()),
    );

    // alternative root filesystems
    write(out_dir, "xfs-root", xfs_root());
    write(out_dir, "f2fs-root", f2fs_root());
    write(out_dir, "bcachefs-root", bcachefs_root());

    // btrfs
    write(out_dir, "btrfs-subvolumes", btrfs_subvolumes());
    write(out_dir, "btrfs-no-subvols", btrfs_no_subvols());
    write(out_dir, "luks-btrfs", patch_password_file(luks_btrfs()));

    // swap variants
    write(out_dir, "swap-random-enc", swap_random_enc());
    write(out_dir, "swap-discard-once", swap_discard_once());
    write(out_dir, "swap-discard-pages", swap_discard_pages());
    write(out_dir, "swap-priority", swap_priority());

    // multi-disk
    write(out_dir, "multi-disk-plain", multi_disk_plain());
    write(
        out_dir,
        "multi-disk-luks-root",
        patch_password_file(multi_disk_luks_root()),
    );
}

/// Build Xeonitte's canonical full-disk layout: BIOS-boot (1M) + ESP/vfat (2G, /boot)
/// + optional swap + root/ext4 (remaining). Set `encrypted` to wrap swap and root in LUKS.
pub fn build_full_disk_layout(
    device: impl Into<String>,
    total_bytes: u64,
    swap: Option<DiskSize<GiB>>,
    encrypted: bool,
) -> Result<DiskLayout, LayoutError> {
    let mut layout = DiskLayout::new(device, total_bytes)
        .add_partition(boot_slot())?
        .add_partition(esp_slot())?;
    if let Some(size) = swap {
        layout = layout.add_partition(swap_slot(size, encrypted))?;
    }
    let layout = layout.add_partition(root_slot(encrypted))?;
    layout.validate()?;
    Ok(layout)
}

fn boot_slot() -> PartitionDef {
    PartitionDef {
        label: Some("BOOT".into()),
        size: PartitionSize::Mib(DiskSize::new(1)),
        type_code: Some("EF02".into()),
        content: None,
    }
}

fn esp_slot() -> PartitionDef {
    PartitionDef {
        label: Some("ESP".into()),
        size: PartitionSize::Gib(DiskSize::new(2)),
        type_code: Some("EF00".into()),
        content: Some(Content::Filesystem(Fs::efi("/boot"))),
    }
}

fn swap_slot(size: DiskSize<GiB>, encrypted: bool) -> PartitionDef {
    let swap = Content::Swap(SwapContent {
        resume_device: true,
        ..Default::default()
    });
    let (label, content) = if encrypted {
        (
            "SWAP",
            Content::Luks(
                LuksContent::new("cryptswap", Some(LUKS_PASSWORD_FILE.into()), swap)
                    .allow_discards(),
            ),
        )
    } else {
        ("swap", swap)
    };
    PartitionDef {
        label: Some(label.into()),
        size: PartitionSize::Gib(size),
        type_code: None,
        content: Some(content),
    }
}

fn root_slot(encrypted: bool) -> PartitionDef {
    let root = Content::Filesystem(Fs::linux(LinuxFs::Ext4, "/"));
    let (label, content) = if encrypted {
        (
            "luks",
            Content::Luks(
                LuksContent::new("crypted", Some(LUKS_PASSWORD_FILE.into()), root).allow_discards(),
            ),
        )
    } else {
        ("root", root)
    };
    PartitionDef {
        label: Some(label.into()),
        size: PartitionSize::remaining(),
        type_code: None,
        content: Some(content),
    }
}

fn write(out_dir: &str, name: &str, nix: String) {
    let path = Path::new(out_dir).join(format!("{name}.nix"));
    fs::write(&path, &nix).unwrap_or_else(|e| println!("failed to write {name}.nix: {e}"));
    println!("wrote {}", path.display());
}

fn patch_password_file(nix: String) -> String {
    nix.replace(LUKS_PASSWORD_FILE, "/tmp/secret.key")
}

// shared partition helpers

fn efi() -> PartitionDef {
    PartitionDef {
        label: Some("ESP".into()),
        size: PartitionSize::Gib(Size::new(2)),
        type_code: Some("EF00".into()),
        content: Some(Content::Filesystem(Fs::efi("/boot"))),
    }
}

fn root(fs: LinuxFs) -> PartitionDef {
    PartitionDef {
        label: Some("root".into()),
        size: PartitionSize::remaining(),
        type_code: None,
        content: Some(Content::Filesystem(Fs::linux(fs, "/"))),
    }
}

fn swap(gib: u64) -> PartitionDef {
    PartitionDef {
        label: Some("swap".into()),
        size: PartitionSize::Gib(Size::new(gib)),
        type_code: None,
        content: Some(Content::Swap(SwapContent {
            resume_device: true,
            ..Default::default()
        })),
    }
}

fn luks_root(fs: LinuxFs) -> PartitionDef {
    PartitionDef {
        label: Some("luks".into()),
        size: PartitionSize::remaining(),
        type_code: None,
        content: Some(Content::Luks(
            LuksContent::new(
                "crypted",
                Some(LUKS_PASSWORD_FILE.into()),
                Content::Filesystem(Fs::linux(fs, "/")),
            )
            .allow_discards(),
        )),
    }
}

fn luks_swap(gib: u64) -> PartitionDef {
    PartitionDef {
        label: Some("cryptswap".into()),
        size: PartitionSize::Gib(Size::new(gib)),
        type_code: None,
        content: Some(Content::Luks(
            LuksContent::new(
                "cryptswap",
                Some(LUKS_PASSWORD_FILE.into()),
                Content::Swap(SwapContent {
                    resume_device: true,
                    ..Default::default()
                }),
            )
            .allow_discards(),
        )),
    }
}

// (unencrypted) — routed through production entry point so fixtures match generate.rs

fn canonical_no_swap() -> String {
    build_full_disk_layout(SDA, G40, None, false)
        .expect("canonical no-swap fixture must fit")
        .to_nix_module()
        .render()
}

fn canonical_with_swap() -> String {
    build_full_disk_layout(SDA, G500, Some(Size::new(8)), false)
        .expect("canonical with-swap fixture must fit")
        .to_nix_module()
        .render()
}

// LUKS encrypted — routed through production entry point

fn luks_no_swap() -> String {
    build_full_disk_layout(SDA, G40, None, true)
        .expect("luks no-swap fixture must fit")
        .to_nix_module()
        .render()
}

fn luks_with_swap() -> String {
    build_full_disk_layout(SDA, G500, Some(Size::new(8)), true)
        .expect("luks with-swap fixture must fit")
        .to_nix_module()
        .render()
}

// alternative root filesystems

fn xfs_root() -> String {
    DiskLayout::new(SDA, G500)
        .add_partition(efi())
        .and_then(|d| d.add_partition(swap(8)))
        .and_then(|d| d.add_partition(root(LinuxFs::Xfs)))
        .unwrap()
        .to_nix_module()
        .render()
}

fn f2fs_root() -> String {
    DiskLayout::new(SDA, G500)
        .add_partition(efi())
        .and_then(|d| d.add_partition(swap(4)))
        .and_then(|d| d.add_partition(root(LinuxFs::F2fs)))
        .unwrap()
        .to_nix_module()
        .render()
}

fn bcachefs_root() -> String {
    DiskLayout::new(SDA, G500)
        .add_partition(efi())
        .and_then(|d| d.add_partition(swap(4)))
        .and_then(|d| d.add_partition(root(LinuxFs::Bcachefs)))
        .unwrap()
        .to_nix_module()
        .render()
}

// btrfs

fn btrfs_subvols_content() -> Content {
    Content::Btrfs(BtrfsContent {
        extra_args: vec!["-f".into()],
        mountpoint: None,
        mount_options: vec![],
        subvolumes: BTreeMap::from([
            (
                "@".into(),
                BtrfsSubvolume {
                    mountpoint: Some("/".into()),
                    mount_options: vec!["noatime".into(), "compress=zstd".into()],
                },
            ),
            (
                "@home".into(),
                BtrfsSubvolume {
                    mountpoint: Some("/home".into()),
                    mount_options: vec!["noatime".into()],
                },
            ),
            (
                "@nix".into(),
                BtrfsSubvolume {
                    mountpoint: Some("/nix".into()),
                    mount_options: vec!["noatime".into()],
                },
            ),
            (
                "@var".into(),
                BtrfsSubvolume {
                    mountpoint: Some("/var".into()),
                    mount_options: vec!["noatime".into()],
                },
            ),
            (
                "@snapshots".into(),
                BtrfsSubvolume {
                    mountpoint: Some("/.snapshots".into()),
                    mount_options: vec![],
                },
            ),
        ]),
    })
}

fn btrfs_subvolumes() -> String {
    DiskLayout::new(SDA, G500)
        .add_partition(efi())
        .and_then(|d| d.add_partition(swap(8)))
        .and_then(|d| {
            d.add_partition(PartitionDef {
                label: Some("btrfs".into()),
                size: PartitionSize::remaining(),
                type_code: None,
                content: Some(btrfs_subvols_content()),
            })
        })
        .unwrap()
        .to_nix_module()
        .render()
}

fn btrfs_no_subvols() -> String {
    DiskLayout::new(SDA, G40)
        .add_partition(efi())
        .and_then(|d| {
            d.add_partition(PartitionDef {
                label: Some("btrfs".into()),
                size: PartitionSize::remaining(),
                type_code: None,
                content: Some(Content::Btrfs(BtrfsContent {
                    extra_args: vec![],
                    mountpoint: Some("/".into()),
                    mount_options: vec!["noatime".into()],
                    subvolumes: BTreeMap::new(),
                })),
            })
        })
        .unwrap()
        .to_nix_module()
        .render()
}

fn luks_btrfs() -> String {
    DiskLayout::new(SDA, G500)
        .add_partition(efi())
        .and_then(|d| {
            d.add_partition(PartitionDef {
                label: Some("luks-btrfs".into()),
                size: PartitionSize::remaining(),
                type_code: None,
                content: Some(Content::Luks(
                    LuksContent::new(
                        "cryptbtrfs",
                        Some(LUKS_PASSWORD_FILE.into()),
                        btrfs_subvols_content(),
                    )
                    .allow_discards(),
                )),
            })
        })
        .unwrap()
        .to_nix_module()
        .render()
}

// ── swap variants ─────

fn swap_random_enc() -> String {
    DiskLayout::new(SDA, G500)
        .add_partition(efi())
        .and_then(|d| {
            d.add_partition(PartitionDef {
                label: Some("swap".into()),
                size: PartitionSize::Gib(Size::new(4)),
                type_code: None,
                content: Some(Content::Swap(SwapContent {
                    random_encryption: true,
                    ..Default::default()
                })),
            })
        })
        .and_then(|d| d.add_partition(root(LinuxFs::Ext4)))
        .unwrap()
        .to_nix_module()
        .render()
}

fn swap_discard_once() -> String {
    DiskLayout::new(SDA, G500)
        .add_partition(efi())
        .and_then(|d| {
            d.add_partition(PartitionDef {
                label: Some("swap".into()),
                size: PartitionSize::Gib(Size::new(8)),
                type_code: None,
                content: Some(Content::Swap(SwapContent {
                    discard_policy: Some(DiscardPolicy::Once),
                    resume_device: true,
                    ..Default::default()
                })),
            })
        })
        .and_then(|d| d.add_partition(root(LinuxFs::Ext4)))
        .unwrap()
        .to_nix_module()
        .render()
}

fn swap_discard_pages() -> String {
    DiskLayout::new(SDA, G500)
        .add_partition(efi())
        .and_then(|d| {
            d.add_partition(PartitionDef {
                label: Some("swap".into()),
                size: PartitionSize::Gib(Size::new(8)),
                type_code: None,
                content: Some(Content::Swap(SwapContent {
                    discard_policy: Some(DiscardPolicy::Pages),
                    ..Default::default()
                })),
            })
        })
        .and_then(|d| d.add_partition(root(LinuxFs::Ext4)))
        .unwrap()
        .to_nix_module()
        .render()
}

fn swap_priority() -> String {
    DiskLayout::new(SDA, G500)
        .add_partition(efi())
        .and_then(|d| {
            d.add_partition(PartitionDef {
                label: Some("swap".into()),
                size: PartitionSize::Gib(Size::new(4)),
                type_code: None,
                content: Some(Content::Swap(SwapContent {
                    priority: Some(10),
                    resume_device: true,
                    ..Default::default()
                })),
            })
        })
        .and_then(|d| d.add_partition(root(LinuxFs::Ext4)))
        .unwrap()
        .to_nix_module()
        .render()
}

// multi-disk

fn multi_disk_plain() -> String {
    let sda = DiskLayout::new(SDA, G500)
        .add_partition(efi())
        .and_then(|d| d.add_partition(swap(8)))
        .and_then(|d| {
            d.add_partition(PartitionDef {
                label: Some("root".into()),
                size: PartitionSize::Gib(Size::new(80)),
                type_code: None,
                content: Some(Content::Filesystem(Fs::linux(LinuxFs::Ext4, "/"))),
            })
        })
        .unwrap();

    let sdb = DiskLayout::new(SDB, G500)
        .add_partition(PartitionDef {
            label: Some("home".into()),
            size: PartitionSize::remaining(),
            type_code: None,
            content: Some(Content::Filesystem(Fs::linux(LinuxFs::Ext4, "/home"))),
        })
        .unwrap();

    layouts_to_nix_module(&[sda, sdb]).render()
}

fn multi_disk_luks_root() -> String {
    let sda = DiskLayout::new(SDA, G500)
        .add_partition(efi())
        .and_then(|d| d.add_partition(luks_swap(8)))
        .and_then(|d| d.add_partition(luks_root(LinuxFs::Ext4)))
        .unwrap();

    let sdb = DiskLayout::new(SDB, G500)
        .add_partition(PartitionDef {
            label: Some("home".into()),
            size: PartitionSize::remaining(),
            type_code: None,
            content: Some(Content::Filesystem(Fs::linux(LinuxFs::Xfs, "/home"))),
        })
        .unwrap();

    layouts_to_nix_module(&[sda, sdb]).render()
}
