use gettextrs::gettext;
use log::trace;
use relm4::{MessageBroker, SharedState, adw::prelude::*, prelude::*};
use std::convert::identity;

use crate::{
    modules::disk::{Disk, DiskLayout, LayoutError, validate_layouts},
    ui::{
        partitions::{
            DiskPartitionMsg, FullDiskOptions, PartitionMethod, PartitionSchema,
            advanced_disks::{AdvancedPartitingModel, AdvancedPartitingMsg},
            hibernation::Hibernation,
            luks_password::{LuksPasswordComponent, LuksPasswordMsg},
            whole_disk::{BasicPartitingModel, BasicPartitingMsg},
        },
        templates::base::BaseComponent,
        window::{APP_BROKER, AppMsg},
    },
};

// mountpoints used as String instead of enum. What will be if we
// had adding custom partition option? No final choice yet
pub static MOUNTPOINT_LIST: SharedState<Vec<String>> = SharedState::new();
pub const DEFAULT_MOUNTPOINTS: &[&str] = &[
    "/", "/boot", "/home", "/opt", "/var", "/nix", "/srv", "/media",
];

pub static PARTITION_BROKER: MessageBroker<PartitionMsg> = MessageBroker::new();

pub struct PartitionModel {
    basic_disks: Controller<BasicPartitingModel>,
    advanced_disks: Controller<AdvancedPartitingModel>,

    method: PartitionMethod,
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
    AdvancedDisk(DiskPartitionMsg),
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
                        PartitionMethod::Basic => model.basic_disks.widget().clone(),
                        PartitionMethod::Advanced => model.advanced_disks.widget().clone(),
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

        let basic_disks = BasicPartitingModel::builder().launch(()).forward(
            sender.input_sender(),
            |msg| match msg {
                PartitionMsg::SetMethod(partition_method) => {
                    PartitionMsg::SetMethod(partition_method)
                }
                PartitionMsg::Refresh => PartitionMsg::Refresh,
                _ => unreachable!(),
            },
        );

        let advanced_disks = AdvancedPartitingModel::builder().launch(()).detach();

        let model = PartitionModel {
            basic_disks,
            advanced_disks,
            disks_list: vec![],
            method: PartitionMethod::Basic,
            schema: PartitionSchema::FullDisk(FullDiskOptions::default()),
            luks_password: luks_model,
            hibernation: hibernation_model,
            encryption_enabled: true,
        };

        // Setup default mountpoint at start. When refreshed, again
        // setup DEFAULT_MOINTPOINTS to drop used mointpoints list
        *MOUNTPOINT_LIST.write() = DEFAULT_MOUNTPOINTS.iter().map(|&s| s.to_owned()).collect();

        sender.input(PartitionMsg::Refresh);

        // let partitionbox = model.advanced_disk_factory.widget();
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

                self.refresh_partition_method(self.disks_list.clone());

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
    pub fn method(&self) -> &PartitionMethod {
        &self.method
    }

    pub fn schema(&self) -> &PartitionSchema {
        &self.schema
    }

    fn validate_layouts(&self, l: &[DiskLayout]) {
        if l.is_empty() {
            APP_BROKER.send(AppMsg::SetInFoBanner(gettext("No disk configured yet")));
            return;
        }

        APP_BROKER.send(AppMsg::SetCanGoForward(
            validate_layouts(l).is_ok() && !l.is_empty(),
        ));

        match validate_layouts(l) {
            Ok(()) => {
                // All requrements passed
                APP_BROKER.send(AppMsg::SetPartitionConfig(self.schema().clone()));
                APP_BROKER.send(AppMsg::SetInFoBanner(gettext("Ready to install!")));
            }
            Err(LayoutError::MissingMountpoints(mnts)) => {
                APP_BROKER.send(AppMsg::SetInFoBanner(
                    gettext("Missing %d partitions").replace("%d", &mnts.join(" ")),
                ));
            }
            Err(why) => {
                APP_BROKER.send(AppMsg::SetInFoBanner(gettext(why.to_string())));
            }
        };
    }

    fn advanced_disk_msg(&mut self, msg: DiskPartitionMsg) {
        if let PartitionSchema::Custom(disks) = &self.schema {
            // At start and every refresh, disk schemas will be empty.
            // When partition added, it gives whole disk_layout from factory
            // Replace old disks when new partition added
            let mut disks_new = disks.clone();

            match msg {
                DiskPartitionMsg::Add(disk_layout) => {
                    disks_new.retain(|d| d.device.ne(&disk_layout.device));
                    disks_new.push(disk_layout);
                }
                DiskPartitionMsg::Delete(disk_layout) => {
                    disks_new.retain(|d| d.device.ne(&disk_layout.device));

                    // Every partition delete action we have to update new disk layout.
                    // if no mountpoints left on disk then do not add it again
                    if !disk_layout.mountpoints().collect::<Vec<&str>>().is_empty() {
                        disks_new.push(disk_layout);
                    }
                }
            }

            // Validatadion for UI. Shows Info adw::Banner in main window.rs
            self.validate_layouts(&disks_new);

            // Update schema list
            self.schema = PartitionSchema::Custom(disks_new);
        }
    }

    fn refresh_partition_method(&mut self, disk_list: Vec<Disk>) {
        match self.method {
            PartitionMethod::Basic => self.basic_disks.emit(BasicPartitingMsg::Refresh(disk_list)),
            PartitionMethod::Advanced => self
                .advanced_disks
                .emit(AdvancedPartitingMsg::Refresh(disk_list)),
        }
    }
}
