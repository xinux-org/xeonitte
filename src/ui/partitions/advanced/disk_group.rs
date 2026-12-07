use crate::is_disk_busy;
use crate::modules::disk;
use crate::ui::list::list_model::ListItemMsgGeneric;
use crate::ui::partitions::advanced::add_partition_dialog::AddPartitionDialogOutput;
use crate::ui::partitions::advanced::{LinuxFsUI, to_disko_str_ui};
use crate::ui::partitions::partition_page::MOUNTPOINT_LIST;
use crate::{
    modules::disk::{DiskLayout, MiB, PartitionDef},
    ui::{
        list::list_model::ListItemMsg,
        partitions::advanced::{
            add_partition_dialog::{
                AddPartitionDialogInput, AddPartitionDialogModel, AddPartitionStackPage,
            },
            partition_row::{Partition, PartitionOut},
        },
    },
    utils::SizeType,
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
    pub new_partition_size: size::Size,
    pub size_type: SizeType,
    // We create dialog model for each disk.
    pub add_partition_dialog: Option<Controller<AddPartitionDialogModel>>,
}

#[derive(Debug)]
pub enum AdvancedDiskGroupMsg {
    AddPartitionDialog,
    FileSystemSelect(LinuxFsUI),
    FileSystemDeSelect,
    // Validate,
    NoOperation,
    MountpointSelect(String),
    MountpointDeSelect(String),
    DeletePartition(String),
    AddPartition(PartitionDef),
}

#[derive(Debug)]
pub enum AdvancedDiskGroupOut {
    AddDisk(DiskLayout),
    DeleteDisk(DiskLayout),
}

#[relm4::factory(pub)]
impl FactoryComponent for AdvancedDiskGroup {
    type Init = AdvancedDiskGroup;
    type Input = AdvancedDiskGroupMsg;
    type Output = AdvancedDiskGroupOut;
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
                    gtk::Box {
                        set_hexpand: true,
                        set_orientation: gtk::Orientation::Horizontal,
                        set_spacing: 6,
                        set_margin_bottom: 6,
                        gtk::Label {
                            set_text: &self.brand_name.as_ref().map_or_else(|| self.name.clone(), String::to_owned) ,
                            set_margin_all: 6,
                            add_css_class: "heading"
                        },
                        gtk::Box {
                            set_hexpand: true,
                            set_halign: gtk::Align::End,
                            set_spacing: 12,
                            gtk::Box {
                                set_orientation: gtk::Orientation::Horizontal,
                                set_spacing: 2,
                                gtk::Label {
                                    #[watch]
                                    set_text: &format!("{}: ", gettext("Total")),
                                    add_css_class: "heading"
                                },
                                gtk::Label {
                                    #[watch]
                                    set_text: &to_disko_str_ui(self.disk_layout.total_space::<disk::GiB>().to_disko_str()),
                                },
                            },
                            gtk::Box {
                                set_orientation: gtk::Orientation::Horizontal,
                                set_spacing: 2,
                                add_css_class: "success",
                                gtk::Label {
                                    #[watch]
                                    set_text: &format!("{}: ", gettext("Free")),
                                    add_css_class: "heading"
                                },
                                #[name = "free_space"]
                                gtk::Label {
                                    #[watch]
                                    set_text: &to_disko_str_ui(self.disk_layout.total_space::<disk::GiB>().to_disko_str()),
                                },
                            },
                            gtk::Box {
                                set_orientation: gtk::Orientation::Horizontal,
                                set_halign: gtk::Align::End,
                                set_valign: gtk::Align::Center,
                                set_spacing: 12,
                                #[name = "add_partition_button"]
                                gtk::Button {
                                    #[watch]
                                    set_icon_name: "value-increase",
                                    add_css_class: "circular",
                                    set_sensitive: !is_disk_busy(&self.name),
                                    connect_clicked[sender] => move |_| {
                                        sender.input(AdvancedDiskGroupMsg::AddPartitionDialog);
                                    }
                                },
                            },
                        },
                    },
                   // TODO: make the logic better
                    #[local_ref]
                    partition_box -> gtk::ListBox {
                        #[watch]
                        set_visible: !self.partitions.is_empty(),
                        set_hexpand: true,
                        set_sensitive: !is_disk_busy(&self.name),
                        set_selection_mode: gtk::SelectionMode::None,
                        add_css_class: "boxed-list",
                    },
                    gtk::ListBox {
                        #[watch]
                        set_visible: self.partitions.is_empty(),
                        set_sensitive: !is_disk_busy(&self.name),
                        add_css_class: "boxed-list",
                        adw::ActionRow {
                            set_title: &gettext("Free space"),
                            #[watch]
                            set_subtitle: &to_disko_str_ui(self.disk_layout.total_space::<disk::GiB>().to_disko_str()),
                            set_selectable: false,
                            set_activatable: false,
                        },
                    },
                },
            },
        }
    }

    fn init_model(disk: Self::Init, _index: &DynamicIndex, sender: FactorySender<Self>) -> Self {
        // ALL_DISKS.subscribe(sender.input_sender(), |state| PartitionMsg::XXX {
        //     system_packages: state.installed_system_packages.clone(),
        //     user_packages: state.installed_user_packages.clone(),
        // });
        let partitions = FactoryVecDeque::builder()
            .launch(gtk::ListBox::default())
            .forward(sender.input_sender(), |output| match output {
                PartitionOut::Delete(label) => AdvancedDiskGroupMsg::DeletePartition(label),
            });

        Self {
            name: disk.name,
            brand_name: disk.brand_name,
            creating_partition: disk.creating_partition,
            new_partition_size: disk.new_partition_size,
            size_type: disk.size_type,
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
                if let Some(dialog) = &self.add_partition_dialog {
                    dialog.emit(AddPartitionDialogInput::SelectLinuxFs(id))
                }
            }
            AdvancedDiskGroupMsg::FileSystemDeSelect => {
                if let Some(dialog) = &self.add_partition_dialog {
                    dialog.emit(AddPartitionDialogInput::DeSelectLinuxFs);
                }
            }
            AdvancedDiskGroupMsg::MountpointSelect(id) => {
                if let Some(dialog) = &self.add_partition_dialog {
                    dialog.emit(AddPartitionDialogInput::MountpointSelect(id))
                }
            }
            AdvancedDiskGroupMsg::MountpointDeSelect(id) => {
                if let Some(dialog) = &self.add_partition_dialog {
                    dialog.emit(AddPartitionDialogInput::MountpointDeSelect(id))
                }
            }
            AdvancedDiskGroupMsg::NoOperation => {}
            AdvancedDiskGroupMsg::AddPartition(partition_def) => {
                self.partitions.guard().push_back(Partition {
                    is_swap: false,
                    is_boot: false,
                    is_full: false,
                    partition_disko: partition_def.clone(),
                });
                // TODO: display into UI about failed attempt
                self.disk_layout = self.disk_layout.add_partition(partition_def).unwrap();

                sender.output(AdvancedDiskGroupOut::AddDisk(self.disk_layout.clone()));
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

                sender.output(AdvancedDiskGroupOut::DeleteDisk(self.disk_layout.clone()));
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
        let mut dialog_model = AddPartitionDialogModel {
            disk_layout: self.disk_layout.clone(),
            creating_partition: self.creating_partition,
            new_partition_size: self.new_partition_size,
            size_adjustment_value: self.disk_layout.free_space::<MiB>().to_bytes() as f64,
            stack_page: AddPartitionStackPage::default(),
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
            partition_disko: None,
            linux_fs_ui: LinuxFsUI::Ext4,
            mountpoint_list: vec![],
            is_label_name_valid: false,
            label_name: String::new(),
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
}
