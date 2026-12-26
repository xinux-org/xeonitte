use serde::{Deserialize, Serialize};

use super::{
    fs::Content,
    size::{PartitionSize, Size, SizeUnit},
};
use crate::modules::nix::{NixExpr, NixModule, ToNix};
use std::{
    collections::{BTreeMap, HashSet},
    fmt::{Display, Formatter},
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
    DuplicateLabel(Label),
    /// A mountpoint is used more than once (forall disks).
    #[error("mountpoint {0:?} is already in use")]
    DuplicateMountpoint(String),
    #[error("Partition label must not start with number: {0:?}")]
    LabelStartsWithNumber(String),
    #[error("Partition label must not include non ascii character: {0:?}")]
    LabelNonAscii(String),
    #[error("Partition label must not be empty")]
    LabelEmpty,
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

// ── Label for PartitionDef ───────────────────────────────────────────────────
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash, Ord, PartialOrd)]
pub struct Label(String);

impl Label {
    fn new(label: String) -> Result<Self, LayoutError> {
        if label.trim().is_empty() {
            return Err(LayoutError::LabelEmpty);
        } else if label.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            return Err(LayoutError::LabelStartsWithNumber(label.to_string()));
        } else if !label.chars().all(|l| l.is_ascii_alphabetic()) {
            return Err(LayoutError::LabelNonAscii(label.to_string()));
        }
        Ok(Label(label))
    }
}

impl TryFrom<String> for Label {
    type Error = LayoutError;

    fn try_from(s: String) -> Result<Self, Self::Error> {
        Self::new(s)
    }
}

impl TryFrom<&str> for Label {
    type Error = LayoutError;

    fn try_from(s: &str) -> Result<Self, Self::Error> {
        Self::new(s.to_string())
    }
}

impl From<Label> for String {
    fn from(l: Label) -> Self {
        l.0
    }
}

impl Display for Label {
    fn fmt(&self, f: &mut Formatter) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

// ── PartitionDef ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub struct PartitionDef {
    pub label: Option<Label>,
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

    pub fn remove_partition(&self, label: Label) -> Result<Self, LayoutError> {
        let pos = self
            .partitions
            .iter()
            .position(|p| p.label.as_ref() == Some(&label))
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
                let label = p
                    .label
                    .clone()
                    .unwrap_or_else(|| Label::try_from("part").unwrap());
                (label.to_string(), p.to_nix())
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
    let mut labels: HashSet<Label> = HashSet::new();
    let mut mounts: HashSet<&str> = HashSet::new();

    for p in partitions {
        if let Some(label) = p.label.clone() {
            labels
                .insert(label.clone())
                .then_some(())
                .ok_or_else(|| LayoutError::DuplicateLabel(label))?;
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
                .map(|p| (p.label.clone().unwrap().to_string(), p.to_nix()))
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
            m.insert("label".into(), NixExpr::Str(label.to_string()));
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

    fn simple_part(label: Option<Label>, gib: u64) -> PartitionDef {
        custom_simple_part(label, "/", gib)
    }

    fn custom_simple_part(label: Option<Label>, mount: &str, gib: u64) -> PartitionDef {
        PartitionDef {
            type_code: None,
            label,
            size: PartitionSize::Gib(Size::new(gib)),
            content: Some(Content::Filesystem(Fs::linux(LinuxFs::Ext4, mount))),
        }
    }

    #[test]
    fn add_fits() {
        let layout = DiskLayout::new("/dev/sda", 100 * GB);
        let label = Label::try_from("root").ok();

        let layout = layout.add_partition(simple_part(label, 50)).unwrap();

        assert_eq!(layout.free_space::<GiB>().value, 50);
        assert_eq!(layout.used_space::<GiB>().value, 50);
    }

    #[test]
    fn add_too_large() {
        let layout = DiskLayout::new("/dev/sda", 10 * GB);
        let label = Label::try_from("root").ok();

        let err = layout.add_partition(simple_part(label, 20)).unwrap_err();
        assert!(matches!(err, LayoutError::InsufficientSpace { .. }));
    }

    #[test]
    fn add_after_fill_rejected() {
        let label_root = Label::try_from("root").ok();
        let label_extra = Label::try_from("extra").ok();

        let layout = DiskLayout::new("/dev/sda", 100 * GB);

        let layout = layout
            .add_partition(PartitionDef {
                label: label_root.clone(),
                size: PartitionSize::remaining(),
                type_code: None,
                content: None,
            })
            .unwrap();

        let err = layout
            .add_partition(simple_part(label_extra, 1))
            .unwrap_err();
        assert!(matches!(err, LayoutError::FillPartitionExists));
    }

    #[test]
    fn remove_restores_space() {
        let layout = DiskLayout::new("/dev/sda", 100 * GB);
        let label = Label::try_from("root").ok();

        let layout = layout
            .add_partition(simple_part(label.clone(), 40))
            .unwrap();
        let layout = layout.remove_partition(label.unwrap()).unwrap();
        assert_eq!(layout.free_space::<GiB>().value, 100);
    }

    #[test]
    fn remove_fill_restores_space() {
        let label_root = Label::try_from("root").ok();
        let label_data = Label::try_from("data").ok();

        let layout = DiskLayout::new("/dev/sda", 100 * GB)
            .add_partition(simple_part(label_data, 10))
            .unwrap()
            .add_partition(PartitionDef {
                label: label_root.clone(),
                size: PartitionSize::remaining(),
                type_code: None,
                content: None,
            })
            .unwrap();
        assert_eq!(layout.free_space::<MiB>().value, 0);

        let layout = layout.remove_partition(label_root.unwrap()).unwrap();
        assert_eq!(layout.free_space::<GiB>().value, 90);
    }

    #[test]
    fn remove_not_found() {
        let layout = DiskLayout::new("/dev/sda", 100 * GB);
        let label = Label::try_from("ghost").unwrap();
        assert!(matches!(
            layout.remove_partition(label),
            Err(LayoutError::PartitionNotFound(_))
        ));
    }

    fn esp_part() -> PartitionDef {
        let label = Label::try_from("ESP").ok();
        PartitionDef {
            label,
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

        let label = Label::try_from("root").ok();
        let layout = layout.add_partition(simple_part(label, 10)).unwrap();
        assert_eq!(layout.missing_mountpoints(), ["/boot"]);

        let layout = layout.add_partition(esp_part()).unwrap();
        assert!(layout.validate().is_ok());
    }

    #[test]
    fn required_partitions_override() {
        let label = Label::try_from("root").ok();
        let layout = DiskLayout::new("/dev/sda", 100 * GB)
            .required_partitions(&["/"])
            .add_partition(simple_part(label, 10))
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
        let label = Label::try_from("luks").ok();
        let luks_root = PartitionDef {
            label,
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
        let label = Label::try_from("root").ok();
        let sda = DiskLayout::new("/dev/sda", 100 * GB)
            .add_partition(simple_part(label, 10))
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

    fn mounted(label: Option<Label>, mount: &str) -> PartitionDef {
        PartitionDef {
            label,
            size: PartitionSize::Gib(Size::new(1)),
            type_code: None,
            content: Some(Content::Filesystem(Fs::linux(LinuxFs::Ext4, mount))),
        }
    }

    #[test]
    fn duplicate_label_on_same_disk_rejected() {
        let label = Label::try_from("root").ok();
        let layout = DiskLayout::new("/dev/sda", 100 * GB)
            .add_partition(mounted(label.clone(), "/"))
            .unwrap();

        assert!(matches!(
            layout.add_partition(mounted(label.clone(), "/home")),
            Err(LayoutError::DuplicateLabel(l)) if l == label.unwrap()
        ));
    }

    #[test]
    fn duplicate_mountpoint_on_same_disk_rejected() {
        let label_root = Label::try_from("root").ok();
        let label_other = Label::try_from("other").ok();

        let layout = DiskLayout::new("/dev/sda", 100 * GB)
            .add_partition(mounted(label_root, "/"))
            .unwrap();
        assert!(matches!(
            layout.add_partition(mounted(label_other, "/")),
            Err(LayoutError::DuplicateMountpoint(m)) if m == "/"
        ));
    }

    #[test]
    fn duplicate_mountpoint_inside_luks_rejected() {
        let label_root = Label::try_from("root").ok();
        let label_luks = Label::try_from("luks").ok();

        let layout = DiskLayout::new("/dev/sda", 100 * GB)
            .add_partition(mounted(label_root, "/"))
            .unwrap();

        let luks = PartitionDef {
            label: label_luks,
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
        let label = Label::try_from("root").ok();
        let sda = DiskLayout::new("/dev/sda", 100 * GB)
            .add_partition(esp_part())
            .unwrap()
            .add_partition(mounted(label.clone(), "/"))
            .unwrap();
        let sdb = DiskLayout::new("/dev/sdb", 100 * GB)
            .add_partition(mounted(label.clone(), "/media"))
            .unwrap();
        assert!(matches!(
            validate_layouts(&[sda, sdb]),
            Err(LayoutError::DuplicateLabel(l)) if l == label.unwrap()
        ));
    }

    #[test]
    fn duplicate_mountpoint_across_disks_rejected() {
        let label_root = Label::try_from("root").ok();
        let label_esp2 = Label::try_from("esp2").ok();

        let sda = DiskLayout::new("/dev/sda", 100 * GB)
            .add_partition(esp_part())
            .unwrap()
            .add_partition(mounted(label_root, "/"))
            .unwrap();
        let sdb = DiskLayout::new("/dev/sdb", 100 * GB)
            .add_partition(mounted(label_esp2, "/boot"))
            .unwrap();
        assert!(matches!(
            validate_layouts(&[sda, sdb]),
            Err(LayoutError::DuplicateMountpoint(m)) if m == "/boot"
        ));
    }

    #[test]
    fn unique_across_disks_ok() {
        let label_root = Label::try_from("root").ok();
        let label_media = Label::try_from("media").ok();

        let sda = DiskLayout::new("/dev/sda", 100 * GB)
            .add_partition(esp_part())
            .unwrap()
            .add_partition(mounted(label_root, "/"))
            .unwrap();
        let sdb = DiskLayout::new("/dev/sdb", 100 * GB)
            .add_partition(mounted(label_media, "/media"))
            .unwrap();
        assert!(validate_layouts(&[sda, sdb]).is_ok());
    }

    #[test]
    fn total_used_free_consistent() {
        let total = 100 * GB;
        let label_a = Label::try_from("a").ok();
        let label_b = Label::try_from("b").ok();

        let layout = DiskLayout::new("/dev/sda", total)
            .add_partition(custom_simple_part(label_a, "/", 30))
            .unwrap()
            .add_partition(custom_simple_part(label_b, "/nix", 20))
            .unwrap();

        let used = layout.used_space::<GiB>().value * GB;
        let free = layout.free_space::<GiB>().value * GB;
        assert_eq!(used + free, total);
    }

    #[test]
    fn label_starts_with_number() {
        let label = Label::try_from("1abd");

        assert!(matches!(
            label,
            Err(LayoutError::LabelStartsWithNumber(l)) if l == "1abd"
        ));
    }

    #[test]
    fn label_non_ascii() {
        let label_1 = Label::try_from("şaxmat");
        let label_2 = Label::try_from("saşka");
        let label_3 = Label::try_from("++$$");
        let label_4 = Label::try_from("a label");

        assert!(matches!(
            label_1,
            Err(LayoutError::LabelNonAscii(l)) if l == "şaxmat"
        ));
        assert!(matches!(
            label_2,
            Err(LayoutError::LabelNonAscii(l)) if l == "saşka"
        ));
        assert!(matches!(
            label_3,
            Err(LayoutError::LabelNonAscii(l)) if l == "++$$"
        ));
        assert!(matches!(
            label_4,
            Err(LayoutError::LabelNonAscii(l)) if l == "a label"
        ));
    }

    #[test]
    fn label_empty() {
        let label_1 = Label::try_from("");
        let label_2 = Label::try_from("  ");

        assert!(matches!(label_1, Err(LayoutError::LabelEmpty)));
        assert!(matches!(label_2, Err(LayoutError::LabelEmpty)));
    }
}
