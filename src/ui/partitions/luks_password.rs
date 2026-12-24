use crate::ui::partitions::partition_page::PartitionMsg;
use gettextrs::gettext;
use relm4::{adw::prelude::*, *};

pub static IS_ENCRYTION_ENABLED: SharedState<bool> = SharedState::new();

pub struct LuksPasswordComponent {
    pub encryption_enabled: bool,
    pub passphrase: String,
    pub passphrase_confirm: String,
    pub is_password_valid: bool,
}

#[derive(Debug)]
pub enum LuksPasswordMsg {
    SetEncryption(bool),
    SetPassphrase(String),
    SetPassphraseConfirm(String),
    CheckPassphrase,
}

#[relm4::component(pub)]
impl SimpleComponent for LuksPasswordComponent {
    type Input = LuksPasswordMsg;
    type Output = PartitionMsg;
    type Init = ();

    view! {
        adw::PreferencesGroup {
            #[watch]
            set_title: &gettext("Encryption"),
            adw::SwitchRow {
                // #[watch]
                // set_visible: !model.advanced,
                #[watch]
                set_title: &gettext("Enable Disk Encryption"),
                #[watch]
                set_subtitle: &gettext("Encrypt your disk with LUKS"),
                #[watch]
                set_active: model.encryption_enabled,
                connect_active_notify[sender] => move |switch| {
                    sender.input(LuksPasswordMsg::SetEncryption(switch.is_active()));
                }
            },
            adw::PasswordEntryRow {
                #[watch]
                set_title: &gettext("Encryption Password"),
                #[watch]
                set_visible: model.encryption_enabled,
                connect_changed[sender] => move |entry| {
                    sender.input(LuksPasswordMsg::SetPassphrase(entry.text().to_string()));
                }
            },
            adw::PasswordEntryRow {
                #[watch]
                set_title: &gettext("Confirm Password"),
                #[watch]
                set_visible: model.encryption_enabled,
                connect_changed[sender] => move |entry| {
                    sender.input(LuksPasswordMsg::SetPassphraseConfirm(entry.text().to_string()));
                }
            },
            gtk::Label {
                #[watch]
                set_visible: (model.encryption_enabled) && !model.passphrase.is_empty() && model.passphrase != model.passphrase_confirm,
                #[watch]
                set_label: &gettext("Passwords do not match"),
                add_css_class: "error",
            },
            gtk::Label {
                #[watch]
                set_visible: (model.encryption_enabled) && model.passphrase.is_empty(),
                #[watch]
                set_label: &gettext("Password is required"),
                add_css_class: "warning",
            },
        },
    }

    fn init(
        _init: Self::Init,
        root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        *IS_ENCRYTION_ENABLED.write() = false;

        let model = LuksPasswordComponent {
            encryption_enabled: false,
            // advanced: false,
            passphrase: String::new(),
            passphrase_confirm: String::new(),
            is_password_valid: false,
        };
        let widgets = view_output!();

        ComponentParts { model, widgets }
    }
    fn update(&mut self, message: Self::Input, sender: ComponentSender<Self>) {
        match message {
            LuksPasswordMsg::SetEncryption(switch) => {
                self.encryption_enabled = switch;
                *IS_ENCRYTION_ENABLED.write() = switch;
            }
            LuksPasswordMsg::SetPassphrase(entry) => {
                self.passphrase = entry;
                sender.input(LuksPasswordMsg::CheckPassphrase);
            }
            LuksPasswordMsg::SetPassphraseConfirm(entry) => {
                self.passphrase_confirm = entry;
                sender.input(LuksPasswordMsg::CheckPassphrase);
            }
            LuksPasswordMsg::CheckPassphrase => {
                // Check password validity if encryption is enabled
                let password_valid = !self.encryption_enabled
                    || (!self.passphrase.is_empty() && self.passphrase == self.passphrase_confirm);

                self.is_password_valid = password_valid;

                if self.is_password_valid {
                    sender.output(PartitionMsg::SetEncryption);
                }
            }
        }
    }
}
