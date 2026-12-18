use gettextrs::gettext;
use relm4::{adw::prelude::*, factory::*, *};

use crate::is_disk_busy;
use crate::modules::disk::{self, GiB, KiB, PartitionSize};
use crate::ui::partitions::advanced::to_disko_str_ui;
use crate::ui::partitions::partition_page::{PARTITION_BROKER, PartitionMsg};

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
