use crate::is_disk_busy;
use crate::modules::disk::{self, PartitionSize};
use crate::ui::list::list_model::ListItemMsgGeneric;
use crate::ui::partitions::DiskPartitionMsg;
use crate::ui::partitions::advanced_disks::add_partition_dialog::{
    AddPartitionDialogInit, AddPartitionDialogOutput,
};
use crate::ui::partitions::advanced_disks::utils::{LinuxFsUI, to_disko_str_ui};
use crate::ui::partitions::luks_password::IS_ENCRYTION_ENABLED;
use crate::ui::partitions::partition_page::{MOUNTPOINT_LIST, PARTITION_BROKER, PartitionMsg};
use crate::{
    modules::disk::{DiskLayout, MiB, PartitionDef},
    ui::{
        list::list_model::ListItemMsg,
        partitions::advanced_disks::{
            add_partition_dialog::{AddPartitionDialogInput, AddPartitionDialogModel},
            partition_row::{Partition, PartitionOut},
        },
    },
};
use gettextrs::gettext;
use relm4::{adw::prelude::*, factory::*, *};

#[derive(Debug)]
pub struct AdvancedDiskGroup {
    // Create layout if user adds partition. Othervise no usecase of disk without partitions factory
    pub disk_layout: DiskLayout,
    pub name: String,
    pub brand_name: Option<String>,
    pub partitions: FactoryVecDeque<Partition>,
    pub creating_partition: bool,
    // We create dialog model for each disk.
    pub add_partition_dialog: Option<Controller<AddPartitionDialogModel>>,
}

#[derive(Debug)]
pub enum AdvancedDiskGroupMsg {
    AddPartitionDialog,
    FileSystemSelect(LinuxFsUI),
    FileSystemDeSelect,
    NoOperation,
    MountpointSelect(String),
    MountpointDeSelect(String),
    DeletePartition(String),
    AddPartition(PartitionDef),
    LuksPartition(String, PartitionDef),
}

#[relm4::factory(pub)]
impl FactoryComponent for AdvancedDiskGroup {
    type Init = AdvancedDiskGroup;
    type Input = AdvancedDiskGroupMsg;
    type Output = DiskPartitionMsg;
    type ParentWidget = gtk::Box;
    type CommandOutput = ();

    view! {
        root = adw::PreferencesGroup {
            gtk::Box {
                set_hexpand: true,
                set_orientation: gtk::Orientation::Horizontal,
                set_spacing: 8,
                gtk::Box {
                    set_hexpand: true,
                    set_orientation: gtk::Orientation::Vertical,
                    set_spacing: 6,
                    adw::PreferencesGroup {
                        #[watch]
                        set_visible: !self.partitions.is_empty(),
                        set_hexpand: true,
                        set_sensitive: !is_disk_busy(&self.name),
                        #[local_ref]
                        partition_box -> adw::ExpanderRow {
                            set_title: &self.brand_name.as_ref().map_or_else(|| self.name.clone(), String::to_owned),
                            #[watch]
                            set_subtitle: &self.disk_total_and_free_space_verbose(),
                            // add partition "+" button
                            add_suffix = &gtk::Button {
                                add_css_class: "flat",
                                set_icon_name: "value-increase",
                                #[watch]
                                set_sensitive: !is_disk_busy(&self.name) && self.disk_layout.free_space::<disk::MiB>().to_bytes() > 0,
                                connect_clicked[sender] => move |_| {
                                    sender.input(AdvancedDiskGroupMsg::AddPartitionDialog);
                                }
                            },
                        }
                    },
                    gtk::ListBox {
                        #[watch]
                        set_visible: self.partitions.is_empty(),
                        set_sensitive: !is_disk_busy(&self.name),
                        add_css_class: "boxed-list",
                        adw::ActionRow {
                            set_title: &self.brand_name.as_ref().map_or_else(|| self.name.clone(), String::to_owned),
                            #[watch]
                            set_subtitle: &self.disk_total_and_free_space_verbose(),
                            set_selectable: false,
                            set_activatable: false,
                            // add partition "+" button
                            add_suffix = &gtk::Button {
                                add_css_class: "flat",
                                set_icon_name: "value-increase",
                                #[watch]
                                set_sensitive: !is_disk_busy(&self.name) && self.disk_layout.free_space::<disk::MiB>().to_bytes() > 0,
                                connect_clicked[sender] => move |_| {
                                    sender.input(AdvancedDiskGroupMsg::AddPartitionDialog);
                                }
                            },
                        },
                    },
                },
            },
        }
    }

    fn init_model(disk: Self::Init, _index: &DynamicIndex, sender: FactorySender<Self>) -> Self {
        let partitions = FactoryVecDeque::builder()
            .launch(adw::ExpanderRow::default())
            .forward(sender.input_sender(), |output| match output {
                PartitionOut::Delete(label) => AdvancedDiskGroupMsg::DeletePartition(label),
                PartitionOut::LuksPartition(l, p) => AdvancedDiskGroupMsg::LuksPartition(l, p),
            });

        Self {
            name: disk.name,
            brand_name: disk.brand_name,
            creating_partition: disk.creating_partition,
            partitions,
            disk_layout: disk.disk_layout,
            add_partition_dialog: None,
        }
    }

    fn init_widgets(
        &mut self,
        _index: &DynamicIndex,
        root: Self::Root,
        _returned_widget: &<Self::ParentWidget as FactoryView>::ReturnedWidget,
        sender: FactorySender<Self>,
    ) -> Self::Widgets {
        let partition_box = self.partitions.widget();
        let widgets = view_output!();
        widgets
    }

    fn update_with_view(
        &mut self,
        widgets: &mut Self::Widgets,
        message: Self::Input,
        sender: FactorySender<Self>,
    ) {
        match message {
            AdvancedDiskGroupMsg::AddPartitionDialog => {
                self.add_partition_dialog = Some(Self::init_dialog(self, &sender));

                if let Some(d) = &self.add_partition_dialog {
                    d.widget().present(Some(&widgets.root));
                }
            }
            AdvancedDiskGroupMsg::FileSystemSelect(id) => {
                if let Some(d) = &self.add_partition_dialog {
                    d.emit(AddPartitionDialogInput::SelectLinuxFs(id))
                }
            }
            AdvancedDiskGroupMsg::FileSystemDeSelect => {
                if let Some(d) = &self.add_partition_dialog {
                    d.emit(AddPartitionDialogInput::DeSelectLinuxFs);
                }
            }
            AdvancedDiskGroupMsg::MountpointSelect(id) => {
                if let Some(d) = &self.add_partition_dialog {
                    d.emit(AddPartitionDialogInput::MountpointSelect(id))
                }
            }
            AdvancedDiskGroupMsg::MountpointDeSelect(id) => {
                if let Some(d) = &self.add_partition_dialog {
                    d.emit(AddPartitionDialogInput::MountpointDeSelect(id))
                }
            }
            AdvancedDiskGroupMsg::NoOperation => {}
            AdvancedDiskGroupMsg::AddPartition(partition_def) => {
                self.partitions.guard().push_back(Partition {
                    is_swap: false,
                    is_boot: false,
                    is_full: false,
                    partition_disko: partition_def.clone(),
                    is_ecryption_enabled: *IS_ENCRYTION_ENABLED.read(),
                    is_ecrypted: false,
                });
                // TODO: display into UI about failed attempt
                self.disk_layout = self.disk_layout.add_partition(partition_def).unwrap();

                PARTITION_BROKER.send(PartitionMsg::AdvancedDisk(DiskPartitionMsg::Add(
                    self.disk_layout.clone(),
                )));
            }
            AdvancedDiskGroupMsg::DeletePartition(label) => {
                let (index, partition) = self
                    .partitions
                    .iter()
                    .enumerate()
                    .find(|(_, partition)| {
                        partition
                            .partition_disko
                            .label
                            .as_deref()
                            .map(|l| l == label)
                            .unwrap_or_default()
                    })
                    .unwrap();

                // add back used mountpoints to list
                let mut mountpoints = partition
                    .partition_disko
                    .content
                    .clone()
                    .map(|c| {
                        c.mountpoints()
                            .into_iter()
                            .map(String::from)
                            .collect::<Vec<String>>()
                    })
                    .unwrap_or_default();
                MOUNTPOINT_LIST.write().append(&mut mountpoints);

                self.partitions.guard().remove(index);
                self.disk_layout = self.disk_layout.remove_partition(&label).unwrap();

                PARTITION_BROKER.send(PartitionMsg::AdvancedDisk(DiskPartitionMsg::Delete(
                    self.disk_layout.clone(),
                )));
            }
            AdvancedDiskGroupMsg::LuksPartition(old_label, new_def) => {
                // let partition = self.partitions.guard().index_mut(index);
                //                 let mut partitions: Vec<PartitionDef> = self.disk_layout.partitions().into();
                //                 partitions.retain(|p| p.label.as_deref() != Some(&old_label));
                //                 partitions.push(new_def);
                //
                //                 self.disk_layout.part
                //
                //                 PARTITION_BROKER.send(PartitionMsg::AdvancedDisk(DiskPartitionMsg::Add(
                //                     self.disk_layout.clone(),
                //                 )));
            }
        }
        self.update_view(widgets, sender);
    }
}

impl AdvancedDiskGroup {
    pub fn init_dialog(
        &mut self,
        sender: &FactorySender<Self>,
    ) -> Controller<AddPartitionDialogModel> {
        let mut dialog_model = AddPartitionDialogInit {
            disk_layout: self.disk_layout.clone(),
            free_space: self.disk_layout.free_space::<MiB>().to_bytes(),
            filesystem_list_factory: FactoryVecDeque::builder().launch_default().forward(
                sender.input_sender(),
                |msg: ListItemMsgGeneric<LinuxFsUI>| match msg {
                    ListItemMsgGeneric::Select(id) => AdvancedDiskGroupMsg::FileSystemSelect(id),
                    ListItemMsgGeneric::Deselect(_id) => AdvancedDiskGroupMsg::NoOperation,
                },
            ),
            mountpoint_list_factory: FactoryVecDeque::builder().launch_default().forward(
                sender.input_sender(),
                |msg| match msg {
                    ListItemMsg::Select(id) => AdvancedDiskGroupMsg::MountpointSelect(id),
                    ListItemMsg::Deselect(id) => AdvancedDiskGroupMsg::MountpointDeSelect(id),
                },
            ),
        };

        // filesystem widget components
        let fs_group = gtk::CheckButton::new();
        dialog_model.filesystem_list_factory.extend(
            LinuxFsUI::all_list()
                .into_iter()
                .map(|item| item.to_list_item(fs_group.clone().into(), None)),
        );

        AddPartitionDialogModel::builder()
            .launch(dialog_model)
            .forward(sender.input_sender(), |message| match message {
                AddPartitionDialogOutput::Apply(partition_def) => {
                    AdvancedDiskGroupMsg::AddPartition(partition_def)
                }
            })
    }
    fn disk_total_and_free_space_verbose(&self) -> String {
        format!(
            "{}: {} - {}: {}",
            gettext("Total"),
            to_disko_str_ui(&PartitionSize::Gib(
                self.disk_layout.total_space::<disk::GiB>()
            )),
            gettext("Free"),
            to_disko_str_ui(&PartitionSize::Gib(
                self.disk_layout.free_space::<disk::GiB>()
            ))
        )
    }
}
