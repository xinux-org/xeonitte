use std::collections::{BTreeMap, HashSet};

use gettextrs::gettext;
use log::debug;
use relm4::adw::{self, prelude::*};
use relm4::factory::FactoryVecDeque;
use relm4::{Component, ComponentParts, ComponentSender, gtk};

use crate::modules::disk::{
    BtrfsContent, BtrfsSubvolume, Content, DiskLayout, Fs, LayoutError, MiB, PartitionDef,
    PartitionSize, Size, SwapContent,
};
use crate::ui::list::list_model::{ListItem, ListItemGeneric};
use crate::ui::partitions::advanced::{ContentUI, LinuxFsUI};
use crate::ui::partitions::partition_page::MOUNTPOINT_LIST;

#[derive(Debug)]
pub struct AddPartitionDialogModel {
    pub disk_layout: DiskLayout,
    pub creating_partition: bool,
    pub new_partition_size: size::Size,
    pub size_adjustment_value: f64,
    pub linux_fs_ui: LinuxFsUI,
    pub filesystem_list_factory: FactoryVecDeque<ListItemGeneric<LinuxFsUI>>,
    pub mountpoint_list_factory: FactoryVecDeque<ListItem>,
    pub stack_page: AddPartitionStackPage,
    pub partition_disko: Option<PartitionDef>,
    pub mountpoint_list: Vec<String>,
    pub is_label_name_valid: bool,
    pub label_name: String,
}

#[derive(Debug)]
pub enum AddPartitionDialogInput {
    SetStackPage(AddPartitionStackPage),
    SetPartitionSize(f64),
    SelectLinuxFs(LinuxFsUI),
    DeSelectLinuxFs,
    MountpointSelect(String),
    MountpointDeSelect(String),
    ClearMountpointList,
    Apply,
    SetVolumeLabelName(String),
}

#[derive(Debug)]
pub enum AddPartitionDialogOutput {
    Apply(PartitionDef),
}

#[derive(Debug, Default, PartialEq, Eq)]
pub enum AddPartitionStackPage {
    #[default]
    Size,
    FilsSystemFormat,
    MountPoint,
}

#[relm4::component(pub)]
impl Component for AddPartitionDialogModel {
    type Init = AddPartitionDialogModel;
    type Input = AddPartitionDialogInput;
    type Output = AddPartitionDialogOutput;
    type CommandOutput = ();

    view! {
        #[root]
        dialog = adw::Dialog {
            set_content_width: 450,
            set_content_height: 450,
            set_vexpand: true,
            #[wrap(Some)]
            set_child = &adw::ToolbarView {
                add_top_bar = match &model.stack_page {
                    AddPartitionStackPage::Size => {
                        adw::HeaderBar {
                            set_show_end_title_buttons: false,
                            #[wrap(Some)]
                            set_title_widget = &adw::WindowTitle {
                                set_title: &gettext("Add partition size"),
                            },
                            pack_start = &gtk::Button {
                                set_label: &gettext("Cancel"),
                                connect_clicked[dialog] => move |_| {
                                    dialog.close();
                                    dialog.set_can_close(true);
                                }
                            },
                            pack_end = &gtk::Button {
                                set_label: &gettext("Next"),
                                add_css_class: "suggested-action",
                                connect_clicked[sender] => move |_| {
                                    sender.input(AddPartitionDialogInput::SetStackPage(AddPartitionStackPage::FilsSystemFormat));
                                }
                            }
                        }
                    },
                    AddPartitionStackPage::FilsSystemFormat => {
                        adw::HeaderBar {
                            set_show_end_title_buttons: false,
                            #[wrap(Some)]
                            set_title_widget = &adw::WindowTitle {
                                set_title: &gettext("Format Volume"),
                            },
                            pack_start = &gtk::Button {
                                set_label: &gettext("Back"),
                                connect_clicked[sender] => move |_| {
                                    sender.input(AddPartitionDialogInput::DeSelectLinuxFs);
                                    sender.input(AddPartitionDialogInput::SetStackPage(AddPartitionStackPage::Size));
                                }
                            },
                            pack_end = match model.linux_fs_ui {
                                LinuxFsUI::Swap => &gtk::Button {
                                    set_label: &gettext("Apply"),
                                    add_css_class: "suggested-action",
                                    #[watch]
                                    set_sensitive: model.is_label_name_valid,
                                    connect_clicked[sender, dialog] => move |_| {
                                        sender.input(AddPartitionDialogInput::Apply);
                                        dialog.close();
                                    }
                                },
                                _ => &gtk::Button {
                                    set_label: &gettext("Next"),
                                    add_css_class: "suggested-action",
                                    #[watch]
                                    set_sensitive: model.is_label_name_valid,
                                    connect_clicked[sender] => move |_| {
                                        sender.input(AddPartitionDialogInput::SetStackPage(AddPartitionStackPage::MountPoint));
                                    }
                                },
                            },
                        }
                    },
                    AddPartitionStackPage::MountPoint => {
                        adw::HeaderBar {
                            set_show_end_title_buttons: false,
                            #[wrap(Some)]
                            set_title_widget = &adw::WindowTitle {
                                set_title: &gettext("Mount partition"),
                            },
                            pack_start = &gtk::Button {
                                set_label: &gettext("Back"),
                                connect_clicked[sender] => move |_| {
                                    sender.input(AddPartitionDialogInput::ClearMountpointList);
                                    sender.input(AddPartitionDialogInput::SetStackPage(AddPartitionStackPage::FilsSystemFormat));
                                }
                            },
                            pack_end = &gtk::Button {
                                set_label: &gettext("Apply"),
                                add_css_class: "suggested-action",
                                #[watch]
                                set_sensitive: !model.mountpoint_list.is_empty(),
                                connect_clicked[sender, dialog] => move |_| {
                                    sender.input(AddPartitionDialogInput::Apply);
                                    dialog.close();
                                }
                            },
                        }
                    }
                },
                #[wrap(Some)]
                set_content = &gtk::ScrolledWindow {
                    set_hexpand: true,
                    set_vexpand: true,
                    match model.stack_page {
                        AddPartitionStackPage::Size => {
                            adw::PreferencesPage {
                                #[name(size_scale)]
                                adw::PreferencesGroup {
                                    add: &scaler,
                                },
                                adw::PreferencesGroup {
                                  #[name(size_row)]
                                  adw::SpinRow {
                                    set_title: "Partition Size",
                                    #[watch]
                                    set_text: &format!("{} MB", model.size_adjustment_value),
                                    #[wrap(Some)]
                                    #[name(size_adjustment)]
                                    set_adjustment = &gtk::Adjustment {
                                      #[watch]
                                      set_upper: model.disk_layout.free_space::<MiB>().to_bytes() as f64,
                                      set_step_increment: 1.0,
                                      set_page_increment: 10.0,
                                      // #[block_signal(upper_handler)]
                                      #[watch]
                                      set_value: model.size_adjustment_value,
                                      connect_value_changed[sender] => move |adjustment| {
                                          sender.input(AddPartitionDialogInput::SetPartitionSize(adjustment.value()));
                                      },
                                    },
                                  },
                                  #[name(free_space_row)]
                                  adw::SpinRow {
                                    set_title: "Free Space",
                                    set_subtitle: "Space following new partition",
                                    #[watch]
                                    set_text: &format!("{} MB", (model.disk_layout.free_space::<MiB>().to_bytes() as f64 - model.size_adjustment_value)),
                                    #[wrap(Some)]
                                    #[name(free_following_adjustment)]
                                    set_adjustment = &gtk::Adjustment {
                                      #[watch]
                                      set_upper: size_adjustment.upper(),
                                      set_step_increment: 1.0,
                                      set_page_increment: 10.0,
                                      #[watch]
                                      set_value: size_adjustment.upper() - size_adjustment.value(),
                                      // connect_value_changed[sender] => move |adjustment| {
                                      //     sender.input(XAddPartitionDialogInput::SetPartitionSize(adjustment.value()));
                                      // },
                                    },
                                  }
                                },
                                adw::PreferencesGroup {
                                  #[name(size_unit_combo)]
                                  adw::ComboRow  {
                                    set_title: &gettext("Units"),
                                    // notify::selected => $on_size_unit_changed_cb(template);
                                    set_model: Some(&gtk::StringList::new(&[
                                        &gettext("MB"),
                                        &gettext("GB"),
                                        &gettext("TB"),
                                    ])),
                                  }
                                }
                            }
                        },
                        AddPartitionStackPage::FilsSystemFormat => {
                            adw::PreferencesPage {
                                adw::PreferencesGroup {
                                    #[name(name_entry)]
                                    adw::EntryRow {
                                        set_title: &gettext("Volume Name"),
                                        set_use_underline: true,
                                        connect_changed[sender] => move |entry| {
                                            sender.input(AddPartitionDialogInput::SetVolumeLabelName(entry.text().to_string()));
                                        },
                                    },
                                    gtk::Label {
                                        #[watch]
                                        set_visible: !model.is_label_name_valid && !name_entry.text().is_empty(),
                                        #[watch]
                                        set_label: &gettext("Dublicated label"),
                                        add_css_class: "error",
                                        set_halign: gtk::Align::Start,
                                        set_margin_top: 11,
                                    },

                                },
                                #[local_ref]
                                filesystem_list_factory_widget -> adw::PreferencesGroup {},
                            }
                        },
                        AddPartitionStackPage::MountPoint => {
                            adw::PreferencesPage {
                                #[local_ref]
                                mountpoint_list_factory_widget -> adw::PreferencesGroup {},
                            }
                        },
                    },
                }
            }
        },
        scaler = gtk::Scale::builder()
            .digits(0)
            .round_digits(2)
            .adjustment(&size_adjustment)
            .name("Partition size")
            .build(),
    }

    fn init(
        init: Self::Init,
        root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        let mut model = Self {
            disk_layout: init.disk_layout,
            creating_partition: init.creating_partition,
            new_partition_size: init.new_partition_size,
            size_adjustment_value: init.size_adjustment_value,
            stack_page: AddPartitionStackPage::Size,
            filesystem_list_factory: init.filesystem_list_factory,
            mountpoint_list_factory: init.mountpoint_list_factory,
            partition_disko: init.partition_disko,
            linux_fs_ui: init.linux_fs_ui,
            mountpoint_list: init.mountpoint_list,
            is_label_name_valid: init.is_label_name_valid,
            label_name: init.label_name,
        };

        let filesystem_list_factory_widget = model.filesystem_list_factory.widget();
        let mountpoint_list_factory_widget = model.mountpoint_list_factory.widget();
        let widgets = view_output!();

        model.refresh_mountpoint_list();

        ComponentParts { model, widgets }
    }

    fn update(&mut self, message: Self::Input, sender: ComponentSender<Self>, _root: &Self::Root) {
        match message {
            AddPartitionDialogInput::SetPartitionSize(size) => self.size_adjustment_value = size,
            AddPartitionDialogInput::SetStackPage(stack_page) => {
                debug!("Add partition StackPage: {:?}", stack_page);
                if stack_page.ne(&self.stack_page) {
                    self.stack_page = stack_page;
                }
            }
            AddPartitionDialogInput::SelectLinuxFs(filesystem) => {
                debug!("SelectLinuxFs: {filesystem:?}");
                self.linux_fs_ui = filesystem;
                self.refresh_mountpoint_list();
            }
            AddPartitionDialogInput::DeSelectLinuxFs => {}
            AddPartitionDialogInput::MountpointSelect(id) => {
                debug!("added mountpoint: {:?}", id);
                self.mountpoint_list.push(id);
            }
            AddPartitionDialogInput::MountpointDeSelect(id) => {
                debug!("removed mountpoint: {:?}", id);
                self.mountpoint_list.retain(|mountpoint| mountpoint != &id);
            }
            AddPartitionDialogInput::ClearMountpointList => self.mountpoint_list.clear(),
            AddPartitionDialogInput::Apply => {
                use LinuxFsUI::*;

                match self.linux_fs_ui {
                    Ext4 | Xfs | F2fs | Bcachefs | Exfat | Ntfs => {
                        self.partition_disko = PartitionDef {
                            label: Some(self.label_name.clone()),
                            size: PartitionSize::Gib(Size::new(2)),
                            type_code: None,
                            content: Some(Content::Filesystem(Fs::linux(
                                self.linux_fs_ui.to_linux_fs(),
                                self.mountpoint_list.first().unwrap(),
                            ))),
                        }
                        .into();
                    }
                    LinuxFsUI::Vfat => {
                        self.partition_disko = PartitionDef {
                            label: Some(self.label_name.clone()),
                            size: PartitionSize::Gib(Size::new(2)),
                            type_code: None,
                            content: Some(Content::Filesystem(Fs::efi(
                                self.mountpoint_list.first().unwrap(),
                            ))),
                        }
                        .into();
                    }
                    LinuxFsUI::Btrfs => {
                        let mut subvolumes: BTreeMap<String, BtrfsSubvolume> = BTreeMap::new();

                        for v in &self.mountpoint_list {
                            subvolumes.insert(
                                v.into(),
                                BtrfsSubvolume {
                                    mountpoint: Some(v.into()),
                                    mount_options: vec!["noatime".into()],
                                },
                            );
                        }

                        self.partition_disko = PartitionDef {
                            label: Some(self.label_name.clone()),
                            size: PartitionSize::Gib(Size::new(2)),
                            type_code: None,
                            content: Some(Content::Btrfs(BtrfsContent {
                                extra_args: vec!["-f".into()],
                                mountpoint: None,
                                mount_options: vec![],
                                subvolumes,
                            })),
                        }
                        .into();
                    }
                    LinuxFsUI::Swap => {
                        self.partition_disko = PartitionDef {
                            label: Some(self.label_name.clone()),
                            size: PartitionSize::Gib(Size::new(2)),
                            type_code: None,
                            content: Some(Content::Swap(SwapContent {
                                resume_device: true,
                                ..Default::default()
                            })),
                        }
                        .into();
                    }
                };

                sender.output(AddPartitionDialogOutput::Apply(
                    self.partition_disko.clone().unwrap(),
                ));

                // remove used mountpoints from list
                MOUNTPOINT_LIST
                    .write()
                    .retain(|m| !self.mountpoint_list.contains(m));

                debug!("outputing of AddPartitionDialogOutput::Apply");
            }
            AddPartitionDialogInput::SetVolumeLabelName(label) => {
                let used_labels = Self::get_unique_label(self.disk_layout.partitions().iter())
                    .unwrap_or_default();

                self.is_label_name_valid =
                    !label.is_empty() && !used_labels.contains(label.as_str());
                self.label_name = label;
            }
        }
    }
}

impl AddPartitionDialogModel {
    fn refresh_mountpoint_list(&mut self) {
        // Create mountpoint widget components
        let mut mountpoint_list_guard = self.mountpoint_list_factory.guard();
        mountpoint_list_guard.clear();
        let group = match self.linux_fs_ui.to_content_ui() {
            ContentUI::Filesystem => Some(gtk::CheckButton::new()),
            ContentUI::Btrfs | ContentUI::Swap => None,
        };
        for choice in MOUNTPOINT_LIST.read().clone() {
            let item: ListItem = ListItem {
                title: choice.to_owned(),
                description: "description".into(),
                group: group.clone(),
                selected: false,
                ..Default::default()
            };
            mountpoint_list_guard.push_back(item);
        }
        mountpoint_list_guard.drop();
    }

    // Fails on the first label or mountpoint that appears twice.
    // TODO. Check all disks not one disk.
    fn get_unique_label<'a>(
        partitions: impl Iterator<Item = &'a PartitionDef>,
    ) -> Result<HashSet<&'a str>, LayoutError> {
        let mut labels: HashSet<&str> = HashSet::new();

        for p in partitions {
            if let Some(label) = p.label.as_deref() {
                labels
                    .insert(label)
                    .then_some(())
                    .ok_or_else(|| LayoutError::DuplicateLabel(label.into()))?
            }
        }

        Ok(labels)
    }
}
