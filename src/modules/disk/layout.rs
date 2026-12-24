use std::collections::{BTreeMap, HashSet};

use super::{
    fs::Content,
    size::{PartitionSize, Size, SizeUnit},
};
use crate::modules::{
    disk::{LUKS_PASSWORD_FILE, LuksContent},
    nix::{NixExpr, NixModule, ToNix},
};

// ── Error ─────────────────────────────────────────────────────────────────────

#[derive(Debug, thiserror::Error)]
pub enum LayoutError {
    /// New partition exceeds available space.
    #[error("insufficient space: requested {requested} bytes, {available} bytes available")]
    InsufficientSpace { requested: u64, available: u64 },
    /// A fill-remaining (`Percent(100)`) partition already occupies the tail.
    #[error("a fill-remaining (100%) partition already exists")]
    FillPartitionExists,
    /// No partition with the given label was found.
    #[error("partition {0:?} not found")]
    PartitionNotFound(String),
    /// One or more required mountpoints are not provided by any partition.
    #[error("missing required mountpoints: {}", .0.join(", "))]
    MissingMountpoints(Vec<String>),
    /// A partition label is used more than once (forall disks).
    #[error("partition label {0:?} is already in use")]
    DuplicateLabel(String),
    /// A mountpoint is used more than once (forall disks).
    #[error("mountpoint {0:?} is already in use")]
    DuplicateMountpoint(String),
}

/// Mountpoints every layout must provide unless overridden via
/// [`DiskLayout::required_partitions`].
pub const DEFAULT_REQUIRED_MOUNTPOINTS: &[&str] = &["/", "/boot"];

// ── SizeOp ───────────────────────────────────────────────────────────────────

/// An append-only record of how partitions affect used space.
/// `Fill`/`Unfill` are sentinels for `Percent(100)` — "use all remaining".
#[derive(Debug, Clone)]
pub enum SizeOp {
    Add(u64),
    Sub(u64),
    /// A fill-remaining partition was added: used = total.
    Fill,
    /// The fill-remaining partition was removed: used reverts to concrete sum.
    Unfill,
}

impl SizeOp {
    /// Evaluate a log, returning total used bytes.
    pub fn eval(ops: &[Self], total: u64) -> u64 {
        let mut used = 0u64;
        let mut filled = false;
        for op in ops {
            match op {
                SizeOp::Add(n) => used = used.saturating_add(*n),
                SizeOp::Sub(n) => used = used.saturating_sub(*n),
                SizeOp::Fill => filled = true,
                SizeOp::Unfill => filled = false,
            }
        }
        if filled { total } else { used }
    }
}

// ── PartitionDef ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct PartitionDef {
    pub label: Option<String>,
    pub size: PartitionSize,
    pub type_code: Option<String>,
    /// `None` is BIOS-boot compatibility slot (no filesystem content).
    pub content: Option<Content>,
}

// ── DiskLayout ───────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct DiskLayout {
    /// stable by-id device path, e.g. `/dev/disk/by-id/ata-Samsung_860_EVO_xxx`.
    pub device: String,
    /// Physical capacity in bytes. `0` = unconstrained (no size validation).
    /// maybe u64 overflowed...
    pub total_bytes: u64,
    partitions: Vec<PartitionDef>,
    ops: Vec<SizeOp>,
    required: Vec<String>,
}

impl DiskLayout {
    pub fn new(device: impl Into<String>, total_bytes: u64) -> Self {
        DiskLayout {
            device: device.into(),
            total_bytes,
            partitions: vec![],
            ops: vec![],
            required: DEFAULT_REQUIRED_MOUNTPOINTS
                .iter()
                .map(|m| m.to_string())
                .collect(),
        }
    }

    // Replace the required mountpoints (default: [`DEFAULT_REQUIRED_MOUNTPOINTS`]).
    // Pass `&[]` to disable the check e.g `&["/"]
    pub fn required_partitions(mut self, mountpoints: &[&str]) -> Self {
        self.required = mountpoints.iter().map(|m| m.to_string()).collect();
        self
    }

    // Disable the required-mountpoint check entirely
    pub fn no_required_partitions(self) -> Self {
        self.required_partitions(&[])
    }

    pub fn required_mountpoints(&self) -> &[String] {
        &self.required
    }

    // Every mountpoint provided by this layout's partitions.
    pub fn mountpoints(&self) -> impl Iterator<Item = &str> {
        self.partitions
            .iter()
            .filter_map(|p| p.content.as_ref())
            .flat_map(Content::mountpoints)
    }

    pub fn missing_mountpoints(&self) -> Vec<String> {
        missing(self.required.iter(), self.mountpoints())
    }

    // Checks label/mountpoint uniqueness
    pub fn validate(&self) -> Result<(), LayoutError> {
        check_unique(self.partitions.iter())?;
        into_result(self.missing_mountpoints())
    }

    // ── Space accounting ─────────────────────────────────────────────────────

    pub fn total_space<U: SizeUnit>(&self) -> Size<U> {
        Size::new(self.total_bytes / U::BYTES)
    }

    pub fn used_space<U: SizeUnit>(&self) -> Size<U> {
        Size::new(SizeOp::eval(&self.ops, self.total_bytes) / U::BYTES)
    }

    pub fn free_space<U: SizeUnit>(&self) -> Size<U> {
        let free = self
            .total_bytes
            .saturating_sub(SizeOp::eval(&self.ops, self.total_bytes));
        Size::new(free / U::BYTES)
    }

    pub fn partitions(&self) -> &[PartitionDef] {
        &self.partitions
    }

    pub fn add_partition(&self, def: PartitionDef) -> Result<Self, LayoutError> {
        check_unique(self.partitions.iter().chain(std::iter::once(&def)))?;

        if self.has_fill() {
            return Err(LayoutError::FillPartitionExists);
        }

        let is_fill = matches!(def.size, PartitionSize::Percent(100));

        let op = if is_fill {
            SizeOp::Fill
        } else {
            let requested = def.size.to_bytes(self.total_bytes);
            let available = self
                .total_bytes
                .saturating_sub(SizeOp::eval(&self.ops, self.total_bytes));
            if self.total_bytes > 0 && requested > available {
                return Err(LayoutError::InsufficientSpace {
                    requested,
                    available,
                });
            }
            SizeOp::Add(requested)
        };

        let mut next = self.clone();
        next.ops.push(op);
        next.partitions.push(def);
        Ok(next)
    }

    pub fn remove_partition(&self, label: &str) -> Result<Self, LayoutError> {
        let pos = self
            .partitions
            .iter()
            .position(|p| p.label.as_deref() == Some(label))
            .ok_or_else(|| LayoutError::PartitionNotFound(label.to_string()))?;

        let def = &self.partitions[pos];
        let op = if matches!(def.size, PartitionSize::Percent(100)) {
            SizeOp::Unfill
        } else {
            SizeOp::Sub(def.size.to_bytes(self.total_bytes))
        };

        let mut next = self.clone();
        next.ops.push(op);
        next.partitions.remove(pos);
        Ok(next)
    }

    // Returned Disklayout with luksed partition does not affect to
    // partition factory in UI so store Disklayout separately
    pub fn wrap_to_luks_partition(&self, def: PartitionDef) -> Result<Self, LayoutError> {
        let mut def = def.clone();
        let label = def.label.clone().unwrap();

        let mut disk = self.remove_partition(&label)?;

        let luks_label = format!("luks-{}", label);
        let luks = Content::Luks(
            LuksContent::new(
                luks_label,
                Some(LUKS_PASSWORD_FILE.into()),
                def.content.unwrap(),
            )
            .allow_discards(),
        );

        def.content = Some(luks);

        disk = disk.add_partition(def)?;
        Ok(disk)
    }

    // UI stores one of these Filesystem, Btrfs, Swap.
    // Remove luksed def then add back plaint content
    pub fn unwrap_luks_partition(&self, def: PartitionDef) -> Result<Self, LayoutError> {
        let label = def.label.clone().unwrap();
        let mut disk = self.remove_partition(&label)?;

        disk = disk.add_partition(def)?;
        Ok(disk)
    }

    // ── Nix generation ───────────────────────────────────────────────────────

    pub fn to_nix_module(&self) -> NixModule {
        let has_luks = self
            .partitions
            .iter()
            .any(|p| p.content.as_ref().is_some_and(Content::has_luks));

        let mut module = NixModule::new().set("disko.devices", self.to_nix());

        module
    }

    fn to_nix(&self) -> NixExpr {
        let partitions: BTreeMap<String, NixExpr> = self
            .partitions
            .iter()
            .map(|p| {
                let label = p.label.clone().unwrap_or_else(|| "part".into());
                (label, p.to_nix())
            })
            .collect();

        let gpt = NixExpr::Attrs(BTreeMap::from([
            ("type".into(), "gpt".into()),
            ("partitions".into(), NixExpr::Attrs(partitions)),
        ]));

        let disk = NixExpr::Attrs(BTreeMap::from([
            ("type".into(), "disk".into()),
            ("device".into(), NixExpr::Str(self.device.clone())),
            ("content".into(), gpt),
        ]));

        let disk_name = self.device.rsplit('/').next().unwrap_or("main").to_string();

        NixExpr::Attrs(BTreeMap::from([(
            "disk".into(),
            NixExpr::Attrs(BTreeMap::from([(disk_name, disk)])),
        )]))
    }

    // ── helpers

    fn has_fill(&self) -> bool {
        for op in self.ops.iter().rev() {
            match op {
                SizeOp::Fill => return true,
                SizeOp::Unfill => return false,
                _ => {}
            }
        }
        false
    }
}

// Validate several disks as one system: labels and mountpoints must be unique across
// all disks, and each layout's requirements may be satisfied by any disk
// (e.g. `/` on sda, `/boot` on sdb).
pub fn validate_layouts(layouts: &[DiskLayout]) -> Result<(), LayoutError> {
    check_unique(layouts.iter().flat_map(DiskLayout::partitions))?;

    let required = layouts
        .iter()
        .flat_map(|l| l.required.clone())
        .collect::<HashSet<_>>();

    into_result(missing(
        required.iter(),
        layouts.iter().flat_map(DiskLayout::mountpoints),
    ))
}

// Fails on the first label or mountpoint that appears twice.
fn check_unique<'a>(partitions: impl Iterator<Item = &'a PartitionDef>) -> Result<(), LayoutError> {
    let mut labels: HashSet<&str> = HashSet::new();
    let mut mounts: HashSet<&str> = HashSet::new();

    for p in partitions {
        if let Some(label) = p.label.as_deref() {
            labels
                .insert(label)
                .then_some(())
                .ok_or_else(|| LayoutError::DuplicateLabel(label.into()))?;
        }

        p.content
            .iter()
            .flat_map(Content::mountpoints)
            .try_fold(&mut mounts, |seen, mount| {
                seen.insert(mount)
                    .then_some(seen)
                    .ok_or_else(|| LayoutError::DuplicateMountpoint(mount.to_string()))
            })?;
    }

    Ok(())
}

fn missing<'a>(
    required: impl Iterator<Item = &'a String>,
    present: impl Iterator<Item = &'a str>,
) -> Vec<String> {
    let present: Vec<&str> = present.collect();
    required
        .filter(|m| !present.contains(&m.as_str()))
        .cloned()
        .collect()
}

fn into_result(missing: Vec<String>) -> Result<(), LayoutError> {
    missing
        .is_empty()
        .ok_or(LayoutError::MissingMountpoints(missing))
}

// Merge multiple layouts (one per physical disk) into a single `NixModule`.
// Used by the advanced/custom partition path.
pub fn layouts_to_nix_module(layouts: &[DiskLayout]) -> NixModule {
    let has_luks = layouts
        .iter()
        .flat_map(|l| l.partitions())
        .any(|p| p.content.as_ref().is_some_and(Content::has_luks));

    let disks: BTreeMap<String, NixExpr> = layouts
        .iter()
        .map(|l| {
            let name = l.device.rsplit('/').next().unwrap_or("main").to_string();
            let partitions: BTreeMap<String, NixExpr> = l
                .partitions()
                .iter()
                .map(|p| (p.label.clone().unwrap_or_else(|| "part".into()), p.to_nix()))
                .collect();
            let gpt = NixExpr::Attrs(BTreeMap::from([
                ("type".into(), "gpt".into()),
                ("partitions".into(), NixExpr::Attrs(partitions)),
            ]));
            let disk = NixExpr::Attrs(BTreeMap::from([
                ("type".into(), "disk".into()),
                ("device".into(), NixExpr::Str(l.device.clone())),
                ("content".into(), gpt),
            ]));
            (name, disk)
        })
        .collect();

    let devices = NixExpr::Attrs(BTreeMap::from([("disk".into(), NixExpr::Attrs(disks))]));

    let mut module = NixModule::new().set("disko.devices", devices);
    module
}

impl ToNix for PartitionDef {
    fn to_nix(&self) -> NixExpr {
        let type_code = self.type_code.clone().or_else(|| {
            self.content
                .as_ref()?
                .default_type_code()
                .map(|s| s.to_string())
        });

        let mut m = BTreeMap::new();
        if let Some(code) = type_code {
            m.insert("type".into(), NixExpr::Str(code));
        }
        m.insert("size".into(), NixExpr::Str(self.size.to_disko_str()));
        if let Some(label) = &self.label {
            m.insert("label".into(), NixExpr::Str(label.clone()));
        }
        if let Some(content) = &self.content {
            m.insert("content".into(), content.to_nix());
        }
        NixExpr::Attrs(m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modules::disk::{
        fs::{Fs, LinuxFs},
        size::{GiB, MiB},
    };

    const GB: u64 = 1024 * 1024 * 1024;

    fn simple_part(label: &str, gib: u64) -> PartitionDef {
        custom_simple_part(label, "/", gib)
    }

    fn custom_simple_part(label: &str, mount: &str, gib: u64) -> PartitionDef {
        PartitionDef {
            type_code: None,
            label: Some(label.into()),
            size: PartitionSize::Gib(Size::new(gib)),
            content: Some(Content::Filesystem(Fs::linux(LinuxFs::Ext4, mount))),
        }
    }

    #[test]
    fn add_fits() {
        let layout = DiskLayout::new("/dev/sda", 100 * GB);
        let layout = layout.add_partition(simple_part("root", 50)).unwrap();
        assert_eq!(layout.free_space::<GiB>().value, 50);
        assert_eq!(layout.used_space::<GiB>().value, 50);
    }

    #[test]
    fn add_too_large() {
        let layout = DiskLayout::new("/dev/sda", 10 * GB);
        let err = layout.add_partition(simple_part("root", 20)).unwrap_err();
        assert!(matches!(err, LayoutError::InsufficientSpace { .. }));
    }

    #[test]
    fn add_after_fill_rejected() {
        let layout = DiskLayout::new("/dev/sda", 100 * GB);
        let layout = layout
            .add_partition(PartitionDef {
                label: Some("root".into()),
                size: PartitionSize::remaining(),
                type_code: None,
                content: None,
            })
            .unwrap();
        let err = layout.add_partition(simple_part("extra", 1)).unwrap_err();
        assert!(matches!(err, LayoutError::FillPartitionExists));
    }

    #[test]
    fn remove_restores_space() {
        let layout = DiskLayout::new("/dev/sda", 100 * GB);
        let layout = layout.add_partition(simple_part("root", 40)).unwrap();
        let layout = layout.remove_partition("root").unwrap();
        assert_eq!(layout.free_space::<GiB>().value, 100);
    }

    #[test]
    fn remove_fill_restores_space() {
        let layout = DiskLayout::new("/dev/sda", 100 * GB)
            .add_partition(simple_part("data", 10))
            .unwrap()
            .add_partition(PartitionDef {
                label: Some("root".into()),
                size: PartitionSize::remaining(),
                type_code: None,
                content: None,
            })
            .unwrap();
        assert_eq!(layout.free_space::<MiB>().value, 0);

        let layout = layout.remove_partition("root").unwrap();
        assert_eq!(layout.free_space::<GiB>().value, 90);
    }

    #[test]
    fn remove_not_found() {
        let layout = DiskLayout::new("/dev/sda", 100 * GB);
        assert!(matches!(
            layout.remove_partition("ghost"),
            Err(LayoutError::PartitionNotFound(_))
        ));
    }

    fn esp_part() -> PartitionDef {
        PartitionDef {
            label: Some("ESP".into()),
            size: PartitionSize::Gib(Size::new(1)),
            type_code: None,
            content: Some(Content::Filesystem(Fs::efi("/boot"))),
        }
    }

    #[test]
    fn default_requires_root_and_boot() {
        let layout = DiskLayout::new("/dev/sda", 100 * GB);
        assert_eq!(layout.required_mountpoints(), ["/", "/boot"]);
        match layout.validate() {
            Err(LayoutError::MissingMountpoints(m)) => assert_eq!(m, ["/", "/boot"]),
            other => panic!("unexpected: {other:?}"),
        }

        let layout = layout.add_partition(simple_part("root", 10)).unwrap();
        assert_eq!(layout.missing_mountpoints(), ["/boot"]);

        let layout = layout.add_partition(esp_part()).unwrap();
        assert!(layout.validate().is_ok());
    }

    #[test]
    fn required_partitions_override() {
        let layout = DiskLayout::new("/dev/sda", 100 * GB)
            .required_partitions(&["/"])
            .add_partition(simple_part("root", 10))
            .unwrap();
        assert!(layout.validate().is_ok());

        let layout = layout.required_partitions(&["/", "/home"]);
        assert_eq!(layout.missing_mountpoints(), ["/home"]);
    }

    #[test]
    fn no_required_partitions_disables_check() {
        let layout = DiskLayout::new("/dev/sda", 100 * GB).no_required_partitions();
        assert!(layout.required_mountpoints().is_empty());
        assert!(layout.validate().is_ok());
    }

    #[test]
    fn unique_mountpoint_inside_luks() {
        let luks_root = PartitionDef {
            label: Some("luks".into()),
            size: PartitionSize::remaining(),
            type_code: None,
            content: Some(Content::Luks(crate::modules::disk::LuksContent::new(
                "crypted",
                None,
                Content::Filesystem(Fs::linux(LinuxFs::Ext4, "/")),
            ))),
        };
        let layout = DiskLayout::new("/dev/sda", 100 * GB)
            .add_partition(esp_part())
            .unwrap()
            .add_partition(luks_root)
            .unwrap();
        assert!(layout.validate().is_ok());
    }

    #[test]
    fn validate_across_disks() {
        let sda = DiskLayout::new("/dev/sda", 100 * GB)
            .add_partition(simple_part("root", 10))
            .unwrap();
        let sdb = DiskLayout::new("/dev/sdb", 100 * GB)
            .add_partition(esp_part())
            .unwrap();
        assert!(sda.validate().is_err());
        assert!(validate_layouts(&[sda.clone(), sdb]).is_ok());
        assert!(matches!(
            validate_layouts(&[sda]),
            Err(LayoutError::MissingMountpoints(_))
        ));
    }

    fn mounted(label: &str, mount: &str) -> PartitionDef {
        PartitionDef {
            label: Some(label.into()),
            size: PartitionSize::Gib(Size::new(1)),
            type_code: None,
            content: Some(Content::Filesystem(Fs::linux(LinuxFs::Ext4, mount))),
        }
    }

    #[test]
    fn duplicate_label_on_same_disk_rejected() {
        let layout = DiskLayout::new("/dev/sda", 100 * GB)
            .add_partition(mounted("root", "/"))
            .unwrap();
        assert!(matches!(
            layout.add_partition(mounted("root", "/home")),
            Err(LayoutError::DuplicateLabel(l)) if l == "root"
        ));
    }

    #[test]
    fn duplicate_mountpoint_on_same_disk_rejected() {
        let layout = DiskLayout::new("/dev/sda", 100 * GB)
            .add_partition(mounted("root", "/"))
            .unwrap();
        assert!(matches!(
            layout.add_partition(mounted("other", "/")),
            Err(LayoutError::DuplicateMountpoint(m)) if m == "/"
        ));
    }

    #[test]
    fn duplicate_mountpoint_inside_luks_rejected() {
        let layout = DiskLayout::new("/dev/sda", 100 * GB)
            .add_partition(mounted("root", "/"))
            .unwrap();
        let luks = PartitionDef {
            label: Some("luks".into()),
            size: PartitionSize::Gib(Size::new(1)),
            type_code: None,
            content: Some(Content::Luks(crate::modules::disk::LuksContent::new(
                "crypted",
                None,
                Content::Filesystem(Fs::linux(LinuxFs::Ext4, "/")),
            ))),
        };
        assert!(matches!(
            layout.add_partition(luks),
            Err(LayoutError::DuplicateMountpoint(_))
        ));
    }

    #[test]
    fn duplicate_label_across_disks_rejected() {
        let sda = DiskLayout::new("/dev/sda", 100 * GB)
            .add_partition(esp_part())
            .unwrap()
            .add_partition(mounted("root", "/"))
            .unwrap();
        let sdb = DiskLayout::new("/dev/sdb", 100 * GB)
            .add_partition(mounted("root", "/media"))
            .unwrap();
        assert!(matches!(
            validate_layouts(&[sda, sdb]),
            Err(LayoutError::DuplicateLabel(l)) if l == "root"
        ));
    }

    #[test]
    fn duplicate_mountpoint_across_disks_rejected() {
        let sda = DiskLayout::new("/dev/sda", 100 * GB)
            .add_partition(esp_part())
            .unwrap()
            .add_partition(mounted("root", "/"))
            .unwrap();
        let sdb = DiskLayout::new("/dev/sdb", 100 * GB)
            .add_partition(mounted("esp2", "/boot"))
            .unwrap();
        assert!(matches!(
            validate_layouts(&[sda, sdb]),
            Err(LayoutError::DuplicateMountpoint(m)) if m == "/boot"
        ));
    }

    #[test]
    fn unique_across_disks_ok() {
        let sda = DiskLayout::new("/dev/sda", 100 * GB)
            .add_partition(esp_part())
            .unwrap()
            .add_partition(mounted("root", "/"))
            .unwrap();
        let sdb = DiskLayout::new("/dev/sdb", 100 * GB)
            .add_partition(mounted("media", "/media"))
            .unwrap();
        assert!(validate_layouts(&[sda, sdb]).is_ok());
    }

    #[test]
    fn total_used_free_consistent() {
        let total = 100 * GB;
        let layout = DiskLayout::new("/dev/sda", total)
            .add_partition(custom_simple_part("a", "/", 30))
            .unwrap()
            .add_partition(custom_simple_part("b", "/nix", 20))
            .unwrap();

        let used = layout.used_space::<GiB>().value * GB;
        let free = layout.free_space::<GiB>().value * GB;
        assert_eq!(used + free, total);
    }

    #[test]
    fn wrap_to_luks_partition() {
        let mut layout = DiskLayout::new("/dev/sda", 100 * GB);

        let def = mounted("root", "/");

        layout = layout.add_partition(def.clone()).unwrap();
        layout = layout.wrap_to_luks_partition(def).unwrap();

        let has_luks = layout
            .partitions
            .iter()
            .any(|p| p.content.as_ref().is_some_and(Content::has_luks));

        assert!(has_luks);
    }

    #[test]
    fn unwrap_luks_partition() {
        let mut layout = DiskLayout::new("/dev/sda", 100 * GB);

        let def = mounted("root", "/");

        layout = layout.add_partition(def.clone()).unwrap();
        layout = layout.wrap_to_luks_partition(def.clone()).unwrap();

        layout = layout.unwrap_luks_partition(def).unwrap();

        let has_luks = layout
            .partitions
            .iter()
            .any(|p| p.content.as_ref().is_some_and(Content::has_luks));

        assert!(!has_luks);
    }
}
