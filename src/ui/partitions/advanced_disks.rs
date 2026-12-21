use gettextrs::gettext;
use relm4::{Component, ComponentParts, ComponentSender, gtk};
use relm4::{adw::prelude::*, prelude::*};

use crate::get_disk_brand_name;
use crate::modules::disk::{Disk, DiskLayout};
use crate::ui::partitions::PartitionMethod;
use crate::ui::partitions::advanced_disks::disk_group::AdvancedDiskGroup;
use crate::ui::partitions::advanced_disks::partition_row::Partition;
use crate::ui::partitions::partition_page::{
    DEFAULT_MOUNTPOINTS, MOUNTPOINT_LIST, PARTITION_BROKER, PartitionMsg,
};

pub mod add_partition_dialog;
pub mod disk_group;
pub mod partition_row;
pub mod utils;

#[derive(Debug)]
pub struct AdvancedPartitingModel {
    advanced_disk_factory: FactoryVecDeque<AdvancedDiskGroup>,
}

#[derive(Debug)]
pub enum AdvancedPartitingMsg {
    Refresh(Vec<Disk>),
}

#[derive(Debug)]
pub enum AdvancedPartitingOutput {}

pub struct ComponentInit {}

#[relm4::component(pub)]
impl Component for AdvancedPartitingModel {
    type Init = ();
    type Input = AdvancedPartitingMsg;
    type Output = ();
    type CommandOutput = ();

    view! {
        #[root]
        gtk::Box {
            set_orientation: gtk::Orientation::Vertical,
            set_spacing: 20,
            gtk::Label {
                #[watch]
                set_label: &gettext("Select partitions"),
                add_css_class: "title-1"
            },
                // TODO. Maybe write code calling validate_layouts only one time?
    //             gtk::Button {
    //                 #[watch]
    //                 set_css_classes: if let PartitionSchema::Custom(disks) = &model.schema && !disks.is_empty() {
    //                     match validate_layouts(disks) {
    //                         Ok(()) => &["pill", "success"],
    //                         Err(_why) => &["pill", "error"]
    //                     }
    //                 } else {&["pill", "error"]},
    //                 set_can_target: false,
    //                 gtk::Label {
    //                     #[watch]
    //                     set_markup: &if let PartitionSchema::Custom(disks) = &model.schema && !disks.is_empty() {
    //                         match validate_layouts(disks) {
    //                             Ok(()) => {
    //                                 // All requrements passed
    //                                 sender.output(AppMsg::SetCanGoForward(true));
    //                                 sender
    //                                     .output(AppMsg::SetPartitionConfig(model.schema.clone()));
    //
    //                                 gettext("Ready to install!")
    //                             },
    //                             Err(LayoutError::MissingMountpoints(mnts)) => {
    //                                 gettext("Missing %d partitions").replace("%d", &mnts.join(" "))
    //                             },
    //                             Err(why) => why.to_string()
    //                         }
    //                     } else {gettext("No disk configured yet")},
    //                 }
    //             },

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
                    connect_clicked => move |_| {
                        PARTITION_BROKER.send(PartitionMsg::SetMethod(PartitionMethod::Basic));
                    }
                },
                gtk::Button {
                    set_valign: gtk::Align::Center,
                    add_css_class: "pill",
                    connect_clicked => move |_| {
                        PARTITION_BROKER.send(PartitionMsg::Refresh);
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
        _sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        let advanced_disk_factory = FactoryVecDeque::builder()
            .launch(gtk::Box::new(gtk::Orientation::Vertical, 20))
            .detach();

        let model = Self {
            advanced_disk_factory,
        };

        let partitionbox = model.advanced_disk_factory.widget();

        let widgets = view_output!();
        ComponentParts { model, widgets }
    }

    fn update(&mut self, message: Self::Input, _sender: ComponentSender<Self>, _root: &Self::Root) {
        match message {
            AdvancedPartitingMsg::Refresh(disks) => {
                *MOUNTPOINT_LIST.write() =
                    DEFAULT_MOUNTPOINTS.iter().map(|&s| s.to_owned()).collect();

                let mut advansed_partition_groups_guard = self.advanced_disk_factory.guard();
                advansed_partition_groups_guard.clear();

                for disk in &disks {
                    let part_factoryvec: FactoryVecDeque<Partition> =
                        FactoryVecDeque::builder().launch_default().detach();

                    advansed_partition_groups_guard.push_back(AdvancedDiskGroup {
                        name: disk.name.to_string(),
                        brand_name: get_disk_brand_name(&disk.name),
                        partitions: part_factoryvec,
                        creating_partition: false,
                        disk_layout: DiskLayout::new(disk.id_path(), disk.size),
                        add_partition_dialog: None,
                    });
                }
                advansed_partition_groups_guard.drop();
            }
        }
    }
}
