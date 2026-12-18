use gettextrs::gettext;
use log::trace;
use relm4::{MessageBroker, SharedState, adw::prelude::*, prelude::*};
use serde::Serialize;
use size::Size;
use std::convert::identity;

use crate::{
    get_disk_brand_name,
    modules::disk::{Disk, DiskLayout, LayoutError, validate_layouts},
    ui::{
        partitions::{
            advanced::{
                disk_group::{self, AdvancedDiskGroup},
                partition_row::Partition,
            },
            basic::whole_disk::WholeDisk,
            hibernation::Hibernation,
            luks_password::{LuksPasswordComponent, LuksPasswordMsg},
        },
        templates::base::BaseComponent,
        window::AppMsg,
    },
    utils::SizeType,
};

// mountpoints used as String instead of enum. What will be if we
// had adding custom partition option? No final choice yet
pub static MOUNTPOINT_LIST: SharedState<Vec<String>> = SharedState::new();
pub const DEFAULT_MOUNTPOINTS: &[&str] = &[
    "/", "/boot", "/home", "/opt", "/var", "/nix", "/srv", "/media",
];

pub static PARTITION_BROKER: MessageBroker<PartitionMsg> = MessageBroker::new();

pub struct PartitionModel {
    basic_disk_factory: FactoryVecDeque<WholeDisk>,
    advanced_disk_factory: FactoryVecDeque<AdvancedDiskGroup>,
    method: PartitionMethod,
    diskgroupbtn: gtk::CheckButton,
    schema: PartitionSchema,
    encryption_enabled: bool,
    luks_password: Controller<LuksPasswordComponent>,
    hibernation: Controller<Hibernation>,
    disks_list: Vec<Disk>,
}

#[derive(Debug)]
pub enum PartitionMsg {
    SetMethod(PartitionMethod),
    SetFullDisk(String, String, u64),
    SetEncryption,
    SetHibernation(bool),
    SetPassphrase,
    SetPassphraseConfirm,
    CheckSelected,
    Refresh,
    // Advanced page only
    AdvancedDisk(AdvancedDiskMsg),
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub enum PartitionMethod {
    Basic,
    Advanced,
}

#[derive(Debug, Clone)]
pub enum AdvancedDiskMsg {
    Add(DiskLayout),
    Delete(DiskLayout),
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

// Basic (single disk) & Advanced mode (multi disk)
#[derive(Debug, Clone)]
pub enum PartitionSchema {
    FullDisk(FullDiskOptions),
    Custom(Vec<DiskLayout>),
}

#[derive(Serialize, Debug, Clone)]
pub struct CustomPartition {
    pub format: Option<String>,
    pub mountpoint: Option<String>,
    pub device: String,
    pub size: u64,
    pub encrypt: bool,
    pub is_full: bool,
}

#[relm4::component(pub)]
impl SimpleComponent for PartitionModel {
    type Input = PartitionMsg;
    type Output = AppMsg;
    type Init = ();

    view! {
        gtk::ScrolledWindow {
            #[template]
            BaseComponent {
                #[template_child]
                root_box {
                    set_margin_start: 30,
                    set_margin_end: 30,
                    set_margin_top: 20,
                    set_margin_bottom: 20,
                    #[name(liststack)]
                    match model.method {
                        PartitionMethod::Basic => gtk::Box {
                            set_orientation: gtk::Orientation::Vertical,
                            set_spacing: 20,
                            gtk::Label {
                                #[watch]
                                set_label: &gettext("Select a disk"),
                                add_css_class: "title-1"
                            },
                            gtk::Label {
                                #[watch]
                                set_label: &gettext("Disk will be formatted and all data will be lost"),
                                add_css_class: "dim-label",
                                add_css_class: "title-3"
                            },
                            #[local_ref]
                            basic_disk_box -> gtk::ListBox {
                                add_css_class: "boxed-list",
                                set_hexpand: true,
                                set_selection_mode: gtk::SelectionMode::None,
                            },
                            gtk::Box {
                                set_orientation: gtk::Orientation::Horizontal,
                                set_spacing: 20,
                                set_halign: gtk::Align::Center,

                                gtk::Button {
                                    add_css_class: "pill",
                                    #[watch]
                                    set_label: &gettext("Advanced"),
                                    set_halign: gtk::Align::Center,
                                    connect_clicked[sender] => move |_| {
                                        sender.input(PartitionMsg::SetMethod(PartitionMethod::Advanced));
                                    },
                                },
                                gtk::Button {
                                    set_valign: gtk::Align::Center,
                                    add_css_class: "pill",
                                    connect_clicked[sender] => move |_| {
                                        sender.input(PartitionMsg::Refresh);
                                    },
                                    adw::ButtonContent {
                                        set_icon_name: "view-refresh-symbolic",
                                        #[watch]
                                        set_label: &gettext("Refresh")
                                    }
                                }
                            }
                        },
                        PartitionMethod::Advanced => gtk::Box {
                            set_orientation: gtk::Orientation::Vertical,
                            set_spacing: 20,
                            gtk::Label {
                                #[watch]
                                set_label: &gettext("Select partitions"),
                                add_css_class: "title-1"
                            },

                            // TODO. Maybe write code calling validate_layouts only one time?
                            gtk::Button {
                                #[watch]
                                set_css_classes: if let PartitionSchema::Custom(disks) = &model.schema && !disks.is_empty() {
                                    match validate_layouts(disks) {
                                        Ok(()) => &["pill", "success"],
                                        Err(_why) => &["pill", "error"]
                                    }
                                } else {&["pill", "error"]},
                                set_can_target: false,
                                gtk::Label {
                                    #[watch]
                                    set_markup: &if let PartitionSchema::Custom(disks) = &model.schema && !disks.is_empty() {
                                        match validate_layouts(disks) {
                                            Ok(()) => {
                                                // All requrements passed
                                                sender.output(AppMsg::SetCanGoForward(true));
                                                sender
                                                    .output(AppMsg::SetPartitionConfig(model.schema.clone()));

                                                gettext("Ready to install!")
                                            },
                                            Err(LayoutError::MissingMountpoints(mnts)) => {
                                                gettext("Missing %d partitions").replace("%d", &mnts.join(" "))
                                            },
                                            Err(why) => why.to_string()
                                        }
                                    } else {gettext("No disk configured yet")},
                                }
                            },

                            #[local_ref]
                            partitionbox -> gtk::Box {
                                set_hexpand: true,
                                set_orientation: gtk::Orientation::Vertical,
                                set_spacing: 20,
                            },

                            gtk::Box {
                                set_orientation: gtk::Orientation::Horizontal,
                                set_spacing: 20,
                                set_halign: gtk::Align::Center,
                                set_margin_top: 12,

                                gtk::Button {
                                    add_css_class: "pill",
                                    #[watch]
                                    set_label: &gettext("Basic"),
                                    set_halign: gtk::Align::Center,
                                    connect_clicked[sender] => move |_| {
                                        sender.input(PartitionMsg::SetMethod(PartitionMethod::Basic));
                                    }
                                },
                                gtk::Button {
                                    set_valign: gtk::Align::Center,
                                    add_css_class: "pill",
                                    connect_clicked[sender] => move |_| {
                                        sender.input(PartitionMsg::Refresh);
                                    },
                                    adw::ButtonContent {
                                        set_icon_name: "view-refresh-symbolic",
                                        #[watch]
                                        set_label: &gettext("Refresh")
                                    }
                                }
                            }
                        }
                    },

                    // Encryption settings group
                    #[local_ref]
                    luksbox -> adw::PreferencesGroup {
                        #[watch]
                        set_visible: model.encryption_enabled,
                    },

                    #[local_ref]
                    hibernationbox -> adw::PreferencesGroup {
                        set_visible: false
                    },
                },
            },
        },
    }

    fn init(
        _parent_window: Self::Init,
        root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        let luks_model = LuksPasswordComponent::builder()
            .launch(())
            .forward(sender.input_sender(), identity);

        let hibernation_model = Hibernation::builder()
            .launch(())
            .forward(sender.input_sender(), identity);

        let basic_disk_factory: FactoryVecDeque<WholeDisk> =
            FactoryVecDeque::builder().launch_default().detach();

        let advanced_disk_factory = FactoryVecDeque::builder()
            .launch(gtk::Box::new(gtk::Orientation::Vertical, 20))
            .forward(sender.input_sender(), |m| match m {
                disk_group::AdvancedDiskGroupOut::AddDisk(d) => {
                    PartitionMsg::AdvancedDisk(AdvancedDiskMsg::Add(d))
                }
                disk_group::AdvancedDiskGroupOut::DeleteDisk(d) => {
                    PartitionMsg::AdvancedDisk(AdvancedDiskMsg::Delete(d))
                }
            });

        let model = PartitionModel {
            disks_list: vec![],
            basic_disk_factory,
            advanced_disk_factory,
            method: PartitionMethod::Basic,
            diskgroupbtn: gtk::CheckButton::new(),
            schema: PartitionSchema::FullDisk(FullDiskOptions::default()),
            luks_password: luks_model,
            hibernation: hibernation_model,
            encryption_enabled: true,
        };

        // Setup default mountpoint at start. When refreshed, again
        // setup DEFAULT_MOINTPOINTS to drop used mointpoints list
        *MOUNTPOINT_LIST.write() = DEFAULT_MOUNTPOINTS.iter().map(|&s| s.to_owned()).collect();

        sender.input(PartitionMsg::Refresh);

        let basic_disk_box = model.basic_disk_factory.widget();
        let partitionbox = model.advanced_disk_factory.widget();
        let luksbox = model.luks_password.widget();
        let hibernationbox = model.hibernation.widget();

        let widgets = view_output!();
        widgets.liststack.set_vhomogeneous(false);

        ComponentParts { model, widgets }
    }

    fn update(&mut self, msg: Self::Input, sender: ComponentSender<Self>) {
        match msg {
            PartitionMsg::Refresh => {
                let disks: Vec<Disk> = Disk::list();
                // debug!("Got disks: {:#?}", disks);

                // This needed for only initial UI layout.
                self.disks_list = disks;

                self.refresh_partition_method();

                self.encryption_enabled = self.method == PartitionMethod::Basic;

                sender.output_sender().emit(AppMsg::SetCanGoForward(false));
            }
            PartitionMsg::SetMethod(method) => {
                self.schema = match method {
                    PartitionMethod::Basic => PartitionSchema::FullDisk(FullDiskOptions::default()),
                    PartitionMethod::Advanced => PartitionSchema::Custom(vec![]),
                };
                self.method = method;

                // TODO: needs refactor PartitionMsg::SetMethod in another branch
                self.luks_password.emit(LuksPasswordMsg::SetAdvanced(
                    self.method == PartitionMethod::Advanced,
                ));
                self.encryption_enabled = false;

                self.diskgroupbtn.set_active(true);

                let _ = sender.output(AppMsg::SetCanGoForward(false));
                sender.input(PartitionMsg::Refresh);
            }
            PartitionMsg::SetFullDisk(disk_name, disk_id, size) => {
                trace!("SetFullDisk: {}", disk_name);
                self.schema = PartitionSchema::FullDisk(FullDiskOptions {
                    disk_id,
                    disk_name,
                    disk_size: size,
                    hibernation: self.hibernation.model().enabled,
                    encryption: self.luks_password.model().encryption_enabled,
                    passphrase: (self.luks_password.model().encryption_enabled
                        && !self.luks_password.model().passphrase.is_empty())
                    .then_some(self.luks_password.model().passphrase.clone()),
                });
                sender.input(PartitionMsg::CheckSelected);
                trace!("Schema: {:?}", self.schema);
            }
            PartitionMsg::SetEncryption => {
                match &mut self.schema {
                    PartitionSchema::FullDisk(opts) => {
                        opts.encryption = self.luks_password.model().encryption_enabled;
                        opts.passphrase = (self.luks_password.model().encryption_enabled
                            && !self.luks_password.model().passphrase.is_empty())
                        .then_some(self.luks_password.model().passphrase.clone());
                    }
                    PartitionSchema::Custom(_) => {}
                }
                sender.input(PartitionMsg::CheckSelected);
            }
            PartitionMsg::SetPassphrase => {
                trace!("SetPassphrase");
                match &mut self.schema {
                    PartitionSchema::FullDisk(opts) => {
                        opts.passphrase = (self.luks_password.model().encryption_enabled
                            && !self.luks_password.model().passphrase.is_empty())
                        .then_some(self.luks_password.model().passphrase.clone());
                    }
                    PartitionSchema::Custom(_) => {}
                }
                sender.input(PartitionMsg::CheckSelected);
            }
            PartitionMsg::SetPassphraseConfirm => {
                trace!("SetPassphraseConfirm");
                sender.input(PartitionMsg::CheckSelected);
            }
            PartitionMsg::SetHibernation(x) => {
                println!("HIBERNATION: {x}");
            }
            // TODO. Find better way to use this signal based on self.method
            PartitionMsg::CheckSelected => {
                trace!("PartitionMsg::CheckSelected: {:?}", self.schema);

                // Check password validity if encryption is enabled
                let password_valid = !self.luks_password.model().encryption_enabled
                    || (!self.luks_password.model().passphrase.is_empty()
                        && self.luks_password.model().passphrase
                            == self.luks_password.model().passphrase_confirm);

                match &self.schema {
                    PartitionSchema::FullDisk(_) => {
                        let _ = sender.output(AppMsg::SetCanGoForward(password_valid));
                        if password_valid {
                            let _ = sender.output(AppMsg::SetPartitionConfig(self.schema.clone()));
                        }
                    }
                    PartitionSchema::Custom(_disks) => {}
                }
            }
            PartitionMsg::AdvancedDisk(msg) => self.advanced_disk_msg(msg),
        }
    }
}

impl PartitionModel {
    fn advanced_disk_msg(&mut self, msg: AdvancedDiskMsg) {
        match msg {
            AdvancedDiskMsg::Add(disk_layout) => {
                if let PartitionSchema::Custom(disks) = &self.schema.clone() {
                    // At start and every refresh, disk schemas will be empty.
                    // When partition added, it gives whole disk_layout from factory
                    // Replace old disks when new partition added
                    let mut disks_new = disks.clone();
                    disks_new.retain(|d| d.device.ne(&disk_layout.device));
                    disks_new.push(disk_layout);

                    self.schema = PartitionSchema::Custom(disks_new);
                }
                // debug!("Current schema: {:#?}", self.schema);
            }
            AdvancedDiskMsg::Delete(disk_layout) => {
                if let PartitionSchema::Custom(disks) = &self.schema {
                    let mut disks_new = disks.clone();
                    disks_new.retain(|d| d.device.ne(&disk_layout.device));

                    // Every partition delete action we have to update new disk layout.
                    // if no mountpoints left on disk then do not add it againu
                    if !disk_layout.mountpoints().collect::<Vec<&str>>().is_empty() {
                        disks_new.push(disk_layout);
                    }

                    // Update schema list
                    // debug!("PartitionMsg::DeleteDisk: {:#?}", disks_new);
                    self.schema = PartitionSchema::Custom(disks_new);
                }
            }
        }
    }
    fn refresh_partition_method(&mut self) {
        match self.method {
            PartitionMethod::Basic => {
                let mut basic_partition_factory_guard = self.basic_disk_factory.guard();
                basic_partition_factory_guard.clear();

                for disk in &self.disks_list {
                    basic_partition_factory_guard.push_back(WholeDisk {
                        name: disk.name.to_string(),
                        id_path: disk.id_path(),
                        brand_name: get_disk_brand_name(&disk.name),
                        size: disk.size,
                        group: self.diskgroupbtn.clone(),
                    });
                }
                basic_partition_factory_guard.drop();
            }
            PartitionMethod::Advanced => {
                *MOUNTPOINT_LIST.write() =
                    DEFAULT_MOUNTPOINTS.iter().map(|&s| s.to_owned()).collect();

                let mut advansed_partition_groups_guard = self.advanced_disk_factory.guard();
                advansed_partition_groups_guard.clear();

                for disk in &self.disks_list {
                    let part_factoryvec: FactoryVecDeque<Partition> =
                        FactoryVecDeque::builder().launch_default().detach();

                    advansed_partition_groups_guard.push_back(AdvancedDiskGroup {
                        name: disk.name.to_string(),
                        brand_name: get_disk_brand_name(&disk.name),
                        partitions: part_factoryvec,
                        creating_partition: false,
                        new_partition_size: Size::default(),
                        size_type: SizeType::MB,
                        disk_layout: DiskLayout::new(disk.id_path(), disk.size),
                        add_partition_dialog: None,
                    });
                }
                advansed_partition_groups_guard.drop();
            }
        }
    }
}
