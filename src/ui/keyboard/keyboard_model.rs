use crate::modules::disk::layout;
use crate::ui::keyboard::dialog::{DIALOG_BROKER, Dialog, DialogMsg};
use crate::ui::keyboard::layout_box::LayoutBox;
use crate::ui::welcome::selector::SelectorInit;
use crate::ui::{templates::base::BaseSeparator, window::AppMsg};
use adw::prelude::*;
use gettextrs::gettext;
use gnome_desktop::{self, XkbInfo, XkbInfoExt};
use log::trace;
use relm4::factory::FactoryVecDeque;
use relm4::*;
use std::convert::identity;
use std::process::Command;
use vte::gtk::cairo::SubpixelOrder::Default;

const GIO_INPUT_SOURCES: &str = "org.gnome.desktop.input-sources";

#[derive(Debug, PartialEq, Clone)]
struct Layout {
    title: String,
    name: String,
    language: String,
    country: String,
    variant: String,
}

#[derive(Debug)]
pub struct KeyboardModel {
    #[allow(clippy::type_complexity)]
    layouts: Vec<Layout>,
    config_layouts: Vec<(String, String)>,
    config_layouts_box: FactoryVecDeque<LayoutBox>,
    // language: Option<String>,
    // country: Option<String>,
    showall: bool,
    // selectiongroup: gtk::CheckButton,
    selected: Option<String>,
    // expanders: Vec<adw::ExpanderRow>,
    // shortkbdbox: gtk::ListBox,
    xkb: XkbInfo,
    keyboard_settings: gtk::gio::Settings,
    dialog: Controller<Dialog>,
}

#[derive(Debug)]
pub enum KeyboardMsg {
    ToggleShowall,
    SetSelected(Option<String>),
    // SetCountry(String, String),
    CheckSelected,
    OpenDialog, // Close,
    AddLayout(String, String),
    RemoveLayout(String),
}

#[relm4::component(pub)]
impl Component for KeyboardModel {
    type Input = KeyboardMsg;
    type Output = AppMsg;
    type Init = ();
    type CommandOutput = ();

    view! {
        gtk::ScrolledWindow {
            set_hexpand: true,
            set_vexpand: true,
            adw::Clamp {
                gtk::Box {
                    set_hexpand: true,
                    set_vexpand: true,
                    set_valign: gtk::Align::Center,
                    set_orientation: gtk::Orientation::Vertical,
                    set_spacing: 20,
                    set_margin_all: 20,
                    gtk::Label {
                        #[watch]
                        set_label: &gettext("Want to add a second keyboard layout?"),
                        add_css_class: "title-1",
                    },
                    gtk::Box {
                        set_spacing: 32,
                        set_halign: gtk::Align::Center,

                        // layouts box
                        model.config_layouts_box.widget(),

                        gtk::Button {
                            add_css_class: "card",
                            set_halign: gtk::Align::Fill,
                            set_width_request: 210,
                            set_height_request: 150,
                            connect_clicked => move |_| {
                                // DIALOG_BROKER.send(DialogMsg::Show);
                                // model.dialog.widget().present(root);
                                sender.input(KeyboardMsg::OpenDialog);
                            },
                            gtk::Box {
                                set_orientation: gtk::Orientation::Vertical,
                                set_halign: gtk::Align::Center,
                                set_valign: gtk::Align::Center,
                                set_hexpand: true,
                                gtk::Button {
                                    add_css_class: "flat",
                                    set_can_target: false,
                                    gtk::Image {
                                        set_pixel_size: 68,
                                        set_icon_name: "value-increase".into(),
                                    }
                                },
                                gtk::Label {
                                    set_text: "Add another layout",
                                },
                            },
                        },
                    },
                }
            }
        }
    }

    fn init(
        _parent_window: Self::Init,
        root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        println!("Keyboard init");
        let xkb = XkbInfo::new();
        let layouts = xkb.all_layouts();

        let mut layoutvec: Vec<Layout> = vec![];

        for layout in layouts {
            let layoutinfo = xkb.layout_info(&layout);
            if let Some((Some(name), Some(lang), Some(country), Some(variant))) = layoutinfo {
                layoutvec.push(Layout {
                    title: layout.into(),
                    name: name.into(),
                    language: lang.into(),
                    country: country.into(),
                    variant: variant.into(),
                });
            }
        }
        layoutvec.sort_by(|a, b| a.name.cmp(&b.name));
        let layouts = layoutvec
            .clone()
            .into_iter()
            .filter(|l| l.language != "custom")
            .enumerate()
            .map(|(index, l)| (l.title, format!("{index} {}", l.name)))
            .collect();

        let dialog = Dialog::builder()
            .launch_with_broker(
                SelectorInit {
                    default: None,
                    list: layouts,
                    search_placeholder: Some("Find layout".into()),
                    show_search: true,
                },
                &DIALOG_BROKER,
            )
            .detach();

        let config_layouts_box = FactoryVecDeque::builder()
            .launch(gtk::Box::default())
            .forward(sender.input_sender(), identity);

        let keyboard_settings = gtk::gio::Settings::new(GIO_INPUT_SOURCES);
        let model = KeyboardModel {
            xkb,
            // language: Some("en".into()),
            // country: Some("us".into()),
            layouts: layoutvec,
            config_layouts: vec![],
            config_layouts_box,
            showall: false,
            selected: None,
            // selectiongroup: gtk::CheckButton::new(),
            // expanders: vec![],
            // shortkbdbox: gtk::ListBox::new(),
            keyboard_settings,
            dialog,
        };

        // set us keyboard as default
        sender.input(KeyboardMsg::SetSelected(Some("us".into())));

        let widgets = view_output!();

        ComponentParts { model, widgets }
    }

    fn update_with_view(
        &mut self,
        widgets: &mut Self::Widgets,
        message: Self::Input,
        sender: ComponentSender<Self>,
        root: &Self::Root,
    ) {
        match message {
            KeyboardMsg::SetSelected(layout_title) => {
                // self.selectiongroup.set_active(layout_title.is_none());
                sender.output(AppMsg::SetCanGoForward(layout_title.is_some()));

                self.selected = layout_title;

                self.selected.as_ref().map(|selected| {
                    self.layouts
                        .iter()
                        .find(|Layout { title, .. }| title == selected)
                        .map(|layout| {
                            self.config_layouts
                                .push((layout.title.clone(), layout.name.clone()));

                            let config: Vec<String> = self
                                .config_layouts
                                .iter()
                                .map(|(key, _value)| key.into())
                                .collect();
                            sender.output(AppMsg::SetKeyboardConfig(config.into()));
                        });
                    let selected_xkb: [(&str, &String); 1] = [("xkb", selected)];
                    self.keyboard_settings
                        .set_value("sources", &selected_xkb.to_variant());

                    if let (Some(layout), Some(variant)) =
                        (selected.split('+').next(), selected.split('+').nth(1))
                    {
                        let _ = Command::new("setxkbmap")
                            .arg("-layout")
                            .arg(layout)
                            .arg("-variant")
                            .arg(variant)
                            .spawn();
                    } else {
                        let _ = Command::new("setxkbmap").arg(selected).spawn();
                    }
                });
            }
            KeyboardMsg::CheckSelected => {
                trace!("KeyboardMsg::CheckSelected {}", self.selected.is_some());
                if self.selected.is_none() {
                    // self.selectiongroup.set_active(true);
                }
                sender.output(AppMsg::SetCanGoForward(self.selected.is_some()));
            }
            KeyboardMsg::ToggleShowall => {
                // if !self.showall {
                // for expander in &self.expanders {
                //     expander.set_expanded(false);
                // }
                // }
                self.showall = !self.showall;
            }
            //             KeyboardMsg::SetCountry(language, country) => {
            //                 dbg!(&language, &country);
            //                 let layouts = self
            //                     .layouts
            //                     .iter()
            //                     .filter_map(|layout| {
            //                         layout
            //                             .language
            //                             .eq(&language.to_lowercase())
            //                             .then_some(layout.title.clone())
            //                     })
            //                     .collect::<Vec<_>>();
            //                 dbg!(&layouts);
            //                 let mut shortvec = layouts
            //                     .iter()
            //                     .filter(|k| !k.contains('-') && !k.contains('_'))
            //                     .filter_map(|x| {
            //                         self.xkb
            //                             .layout_info(x)
            //                             .map(|(name, lang, country, variant)| {
            //                                 Some((
            //                                     x.to_string(),
            //                                     (
            //                                         name?.to_string(),
            //                                         lang?.to_string(),
            //                                         country?.to_string(),
            //                                         variant?.to_string(),
            //                                     ),
            //                                 ))
            //                             })?
            //                     })
            //                     .collect::<Vec<_>>();
            //
            //                 dbg!(&shortvec);
            //                 if shortvec.is_empty() {
            //                     return;
            //                 }
            //
            //                 shortvec.sort_by(|a, b| {
            //                     if a.0 == country.to_lowercase() {
            //                         return std::cmp::Ordering::Less;
            //                     } else if b.0 == country.to_lowercase() {
            //                         return std::cmp::Ordering::Greater;
            //                     };
            //                     if a.0.contains('+') && !b.0.contains('+') {
            //                         return std::cmp::Ordering::Greater;
            //                     } else if b.0.contains('+') && !a.0.contains('+') {
            //                         return std::cmp::Ordering::Less;
            //                     };
            //                     a.0.cmp(&b.0)
            //                 });
            //                 self.selected = if let Some(y) = {
            //                     shortvec
            //                         .iter()
            //                         .filter(|(x, _)| x.contains("latin"))
            //                         .collect::<Vec<_>>()
            //                         .first()
            //                         .map(|(x, _)| x.clone())
            //                 } {
            //                     Some(y)
            //                 } else if shortvec.iter().any(|(k, _)| k == &country.to_lowercase()) {
            //                     Some(country.to_lowercase())
            //                 } else {
            //                     shortvec.first().map(|(k, _)| k.to_string())
            //                 };
            //
            //                 // self.shortkbdbox.remove_all();
            //                 // for (layout, (name, _lang, _country, _variant)) in shortvec.iter().take(8) {
            //                 //     view! {
            //                 //         row = adw::PreferencesRow {
            //                 //             set_title: name,
            //                 //             set_activatable: true,
            //                 //             #[wrap(Some)]
            //                 //             set_child = &gtk::Box {
            //                 //                 set_orientation: gtk::Orientation::Horizontal,
            //                 //                 set_spacing: 6,
            //                 //                 set_margin_start: 15,
            //                 //                 set_margin_end: 7,
            //                 //                 set_margin_top: 15,
            //                 //                 set_margin_bottom: 15,
            //                 //                 gtk::Label {
            //                 //                     set_label: name,
            //                 //                 },
            //                 //                 #[template]
            //                 //                 BaseSeparator,
            //                 //                 #[name(rowbtn)]
            //                 //                 gtk::CheckButton {
            //                 //                     set_halign: gtk::Align::End,
            //                 //                     set_group: Some(&self.selectiongroup),
            //                 //                     connect_toggled[sender, layout] => move |x| {
            //                 //                         if x.is_active() {
            //                 //                             sender.input(KeyboardMsg::SetSelected(Some(layout.to_string())))
            //                 //                         }
            //                 //                     }
            //                 //                 }
            //                 //             }
            //                 //         }
            //                 //     }
            //                 //     self.shortkbdbox.append(&row);
            //                 //     rowbtn.set_active(Some(&layout.to_string()) == self.selected.as_ref());
            //                 // }
            //             }
            KeyboardMsg::OpenDialog => {
                self.dialog.widget().present(root.into());
            }
            KeyboardMsg::AddLayout(key, value) => {
                // add new layout, don't add if it already exists
                self.config_layouts
                    .iter()
                    .find(|(k, _v)| *k == key)
                    .is_none()
                    .then(|| self.config_layouts.push((key, value)));
            }
            KeyboardMsg::RemoveLayout(key) => {
                self.config_layouts
                    .iter()
                    .position(|(k, _v)| *k == key)
                    .map(|index| self.config_layouts.remove(index));
            }
        }
    }
    // fn update(&mut self, msg: Self::Input, sender: ComponentSender<Self>) {}
}
