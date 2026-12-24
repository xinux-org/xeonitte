use crate::{
    modules::disk::{Content, LUKS_PASSWORD_FILE, LuksContent, PartitionDef},
    ui::partitions::{advanced_disks::utils::to_disko_str_ui, luks_password::IS_ENCRYTION_ENABLED},
};
use gettextrs::gettext;
use relm4::{
    actions::{RelmAction, RelmActionGroup},
    adw::prelude::*,
    factory::*,
    *,
};

#[derive(Debug, Clone)]
pub struct Partition {
    pub is_swap: bool,
    pub is_boot: bool,
    pub is_full: bool,
    pub partition_disko: PartitionDef,
    // toggle on/off encrytion in UI
    pub is_ecryption_enabled: bool,
    pub is_ecrypted: bool,
}

#[derive(Debug)]
pub enum PartitionRowMsg {
    SetSwap(bool),
    SetBoot(bool),
    Delete,
    EncryptionStatus(bool),
    SetEncryption,
}

#[derive(Debug)]
pub enum PartitionOut {
    Delete(String),
    LuksPartition(String, PartitionDef),
}

#[relm4::factory(pub)]
impl FactoryComponent for Partition {
    type Init = Partition;
    type Input = PartitionRowMsg;
    type Output = PartitionOut;
    type ParentWidget = adw::ExpanderRow;
    type CommandOutput = ();

    menu! {
        block_menu: {
            section! {
                &gettext("Delete...") => DeletePartitionAction,
                &gettext("Edit mountpoint") => EditMountpointPartitionAction,
                &gettext("Resize") => ResizePartitionAction,
            }
        }
    }

    view! {
        adw::ActionRow {
            set_title: &to_disko_str_ui(&self.partition_disko.size) ,
            #[watch]
            set_subtitle: &self.partition_disko.label.clone().unwrap(),
            set_subtitle_selectable: true,
            add_suffix = &gtk::Button {
                set_tooltip_text: Some(&gettext("Encryption password not set yet")),
                set_icon_name: "feather-unlock-symbolic",
                add_css_class: "flat",
                connect_clicked[index, sender = sender.clone()] => move |_| {
                    sender.input(PartitionRowMsg::SetEncryption)
                },
                #[watch]
                set_visible: !self.is_ecrypted && self.is_ecryption_enabled,
            },
            add_suffix = &gtk::Button {
                set_tooltip_text: Some(&gettext("Enrytion enabled")),
                set_icon_name: "system-lock-screen-symbolic",
                add_css_class: "flat",
                // connect_clicked => AppMsg::SelectMode(SelectModeMsg::OpenFile),
                #[watch]
                set_visible: self.is_ecrypted && self.is_ecryption_enabled,
            },
            add_suffix = &gtk::Button {
                set_tooltip_text: Some(&gettext("Disabled encrytion")),
                set_icon_name: "feather-unlock-symbolic",
                add_css_class: "flat",
                set_sensitive: false,
                #[watch]
                set_visible: !self.is_ecryption_enabled,
            },
            #[name = "block_menu_id"]
            add_suffix = &gtk::MenuButton {
                set_icon_name: "view-more-symbolic",
                set_tooltip_text: Some(&gettext("Partition Options")),
                set_menu_model: Some(&block_menu),
                add_css_class: "flat",
            },
        },
    }
    fn init_model(parent: Self::Init, _index: &DynamicIndex, sender: FactorySender<Self>) -> Self {
        IS_ENCRYTION_ENABLED.subscribe(sender.input_sender(), |status| {
            PartitionRowMsg::EncryptionStatus(*status)
        });

        Partition {
            is_swap: false,
            is_boot: false,
            is_full: false,
            partition_disko: parent.partition_disko,
            is_ecrypted: false,
            is_ecryption_enabled: parent.is_ecryption_enabled,
        }
    }
    fn init_widgets(
        &mut self,
        index: &DynamicIndex,
        root: Self::Root,
        _returned_widget: &<Self::ParentWidget as FactoryView>::ReturnedWidget,
        sender: FactorySender<Self>,
    ) -> Self::Widgets {
        let widgets = view_output!();

        let mut actions = RelmActionGroup::<PartitionActionGroup>::new();

        let delete_sender = sender.clone();
        let delete_partition_action =
            RelmAction::<DeletePartitionAction>::new_stateless(move |_| {
                delete_sender.input(PartitionRowMsg::Delete);
            });

        // let add_btrfs_subvolume_action =
        //     RelmAction::<DeletePartitionAction>::new_stateless(move |_| {
        //         sender.input(PartitionRowMsg::Delete);
        //     });

        actions.add_action(delete_partition_action);
        // actions.add_action(add_btrfs_subvolume_action);
        actions.register_for_widget(&widgets.block_menu_id);

        widgets
    }
    fn update(&mut self, msg: Self::Input, sender: FactorySender<Self>) {
        match msg {
            PartitionRowMsg::SetSwap(status) => {
                self.is_swap = status;
            }
            PartitionRowMsg::SetBoot(status) => {
                self.is_boot = status;
            }
            PartitionRowMsg::Delete => {
                sender.output(PartitionOut::Delete(
                    self.partition_disko.label.clone().unwrap(),
                ));
            }
            PartitionRowMsg::EncryptionStatus(s) => self.is_ecryption_enabled = s,
            PartitionRowMsg::SetEncryption => {
                let label = self.partition_disko.label.clone().unwrap();
                let luks_label = format!("crypt-{}", label.clone());
                let content = self.partition_disko.content.clone().unwrap();

                let luks = Content::Luks(
                    LuksContent::new(luks_label, Some(LUKS_PASSWORD_FILE.into()), content)
                        .allow_discards(),
                );

                self.partition_disko.content = luks.into();
                self.is_ecrypted = true;

                sender.output(PartitionOut::LuksPartition(
                    label,
                    self.partition_disko.clone(),
                ));
            }
        }
    }
}

relm4::new_action_group!(pub PartitionActionGroup, "partition");
relm4::new_stateless_action!(
    DeletePartitionAction,
    PartitionActionGroup,
    "delete-partition"
);
relm4::new_stateless_action!(
    EditMountpointPartitionAction,
    PartitionActionGroup,
    "edit-mountpoint-partition"
);
relm4::new_stateless_action!(
    ResizePartitionAction,
    PartitionActionGroup,
    "resize-partition"
);
