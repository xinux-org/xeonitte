use gettextrs::gettext;
use relm4::{adw::prelude::*, factory::*, *};

use crate::modules::disk::{self, Disk, GiB, KiB, PartitionSize};
use crate::ui::partitions::PartitionMethod;
use crate::ui::partitions::advanced_disks::utils::to_disko_str_ui;
use crate::ui::partitions::partition_page::{PARTITION_BROKER, PartitionMsg};
use crate::{get_disk_brand_name, is_disk_busy};

#[derive(Debug)]
pub struct BasicPartitingModel {
    basic_disk_factory: FactoryVecDeque<WholeDisk>,
    disk_group_btn: gtk::CheckButton,
}

#[derive(Debug)]
pub enum BasicPartitingMsg {
    Refresh(Vec<Disk>),
}

#[derive(Debug)]
pub enum ComponentOutput {}

pub struct ComponentInit {}

#[relm4::component(pub)]
impl Component for BasicPartitingModel {
    type CommandOutput = ();
    type Input = BasicPartitingMsg;
    type Output = PartitionMsg;
    type Init = ();

    view! {
        #[root]
        gtk::Box {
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
                        sender.output(PartitionMsg::SetMethod(PartitionMethod::Advanced));
                    },
                },
                gtk::Button {
                    set_valign: gtk::Align::Center,
                    add_css_class: "pill",
                    connect_clicked[sender] => move |_| {
                        sender.output(PartitionMsg::Refresh);
                    },
                    adw::ButtonContent {
                        set_icon_name: "view-refresh-symbolic",
                        #[watch]
                        set_label: &gettext("Refresh")
                    }
                }
            }
        }
    }

    fn init(
        _init: Self::Init,
        root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        let basic_disk_factory: FactoryVecDeque<WholeDisk> =
            FactoryVecDeque::builder().launch_default().detach();

        let model = BasicPartitingModel {
            basic_disk_factory,
            disk_group_btn: gtk::CheckButton::new(),
        };

        let basic_disk_box = model.basic_disk_factory.widget();

        let widgets = view_output!();
        ComponentParts { model, widgets }
    }

    fn update(&mut self, message: Self::Input, _sender: ComponentSender<Self>, _root: &Self::Root) {
        match message {
            BasicPartitingMsg::Refresh(disks) => {
                let mut basic_partition_factory_guard = self.basic_disk_factory.guard();
                basic_partition_factory_guard.clear();

                for disk in &disks {
                    basic_partition_factory_guard.push_back(WholeDisk {
                        name: disk.name.to_string(),
                        id_path: disk.id_path(),
                        brand_name: get_disk_brand_name(&disk.name),
                        size: disk.size,
                        group: self.disk_group_btn.clone(),
                    });
                }
                basic_partition_factory_guard.drop();
            }
        }
    }
}

#[derive(Default, Debug, PartialEq, Eq, Clone)]
pub struct WholeDisk {
    pub name: String,
    pub id_path: String,
    pub brand_name: Option<String>,
    pub size: u64,
    pub group: gtk::CheckButton,
}

#[relm4::factory(pub)]
impl FactoryComponent for WholeDisk {
    type Init = WholeDisk;
    type Input = ();
    type Output = ();
    type ParentWidget = gtk::ListBox;
    type CommandOutput = ();

    view! {
        adw::ActionRow {
            set_title: &self.brand_name.as_ref().map_or_else(|| self.name.clone(), |brand_name| { brand_name.to_owned() }) ,
            #[watch]
            set_subtitle: &self.disk_total_space_verbose(),
            set_activatable: true,
            set_sensitive: self.size >= 20 * 1024u64.pow(3) && !is_disk_busy(&self.name), // 20GB
            #[name(checkbtn)]
            add_suffix = &gtk::CheckButton {
                set_group: Some(&self.group),
                connect_toggled[name = self.name.to_string(), id_path = self.id_path.to_string(), size = self.size] => move |btn| {
                    if btn.is_active() {
                        PARTITION_BROKER.send(PartitionMsg::SetFullDisk(name.to_string(), id_path.to_string(), size));
                    }
                }
            },
            // TODO: Display tooltip why this disk cannot be selected.
            // Example: https://gitlab.gnome.org/Teams/Design/os-mockups/-/blob/master/installer/installer-disk-selection.png?ref_type=heads
            // add_suffix = &gtk::Box {},
            connect_activated[checkbtn, name = self.name.to_string(), id_path = self.id_path.to_string(), size = self.size] => move |_| {
                checkbtn.set_active(true);
                PARTITION_BROKER.send(PartitionMsg::SetFullDisk(name.to_string(), id_path.to_string(), size));
            }
        }
    }

    fn init_model(parent: Self::Init, _index: &DynamicIndex, _sender: FactorySender<Self>) -> Self {
        parent
    }
}

impl WholeDisk {
    fn disk_total_space_verbose(&self) -> String {
        // The string reads disk size indicating that the given disk is
        // not large enough over 20 GiB
        if self.size >= 20 * 1024u64.pow(3) {
            // itʻs byte so make it KiB at least then convert
            to_disko_str_ui(&PartitionSize::Gib(
                disk::Size::<KiB>::new(self.size / 1_024).convert::<GiB>(),
            ))
        } else {
            gettext("20 GB minimum needed")
        }
    }
}
