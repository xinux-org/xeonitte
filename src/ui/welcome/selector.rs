use relm4::factory::{DynamicIndex, FactoryComponent, FactorySender, FactoryVecDeque};
use relm4::{ComponentParts, ComponentSender, SimpleComponent};
use relm4::{adw, adw::prelude::*, gtk};
use std::collections::HashMap;
use std::convert::identity;

#[derive(Debug)]
pub struct SelectorRow {
    is_default: bool,
    key: String,
    value: String,
    group: gtk::ToggleButton,
}

#[derive(Debug)]
pub enum SelectorRowOutput {
    Select(String),
}

#[relm4::factory(pub)]
impl FactoryComponent for SelectorRow {
    type Init = SelectorRow;
    type Input = ();
    type Output = SelectorRowOutput;
    type CommandOutput = ();
    type ParentWidget = gtk::Box;

    view! {
        #[root]
        gtk::ToggleButton {
            set_active: self.is_default,
            set_group: Some(&self.group),
            set_has_frame: false,
            add_css_class: "selector-row",
            remove_css_class: "toggle",

            connect_toggled[sender, key = self.key.clone()] => move |button| {
                if button.is_active() {
                    sender.output(SelectorRowOutput::Select(key.clone()));
                }
            },

            #[name(label)]
            gtk::Label {
                #[watch]
                set_label: &self.value,
                set_halign: gtk::Align::Start,
            },
        }
    }

    fn init_model(init: Self::Init, _index: &DynamicIndex, _sender: FactorySender<Self>) -> Self {
        init
    }
}

#[derive(Debug)]
pub struct Selector {
    rows: FactoryVecDeque<SelectorRow>,
}

pub struct SelectorInit {
    pub default: Option<String>,
    pub list: HashMap<String, String>,
}

#[relm4::component(pub)]
impl SimpleComponent for Selector {
    type Init = SelectorInit;
    type Input = ();
    type Output = SelectorRowOutput;

    view! {
        adw::PreferencesGroup {
            gtk::ScrolledWindow {
                set_height_request: 391,
                add_css_class: "rounded-scroll",

                #[local_ref]
                rows_box -> gtk::Box {
                    set_orientation: gtk::Orientation::Vertical,
                    set_spacing: 1,
                    set_hexpand: true,
                    set_overflow: gtk::Overflow::Hidden,
                    add_css_class: "selector-box",
                },
            }
        }
    }

    fn init(
        init: Self::Init,
        root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        let mut rows = FactoryVecDeque::builder()
            .launch(gtk::Box::default())
            .forward(sender.output_sender(), identity);

        // add rows to the selector component's factory
        let group = gtk::ToggleButton::new();
        init.list.into_iter().for_each(|(key, value)| {
            rows.guard().push_back(SelectorRow {
                is_default: init
                    .default
                    .clone()
                    .is_some_and(|default_value| default_value.eq(&value)),
                group: group.clone(),
                key,
                value,
            });
        });

        // if there is default option available, then make it already chosen during init
        if let Some(index) = init.default {
            sender.output(SelectorRowOutput::Select(index));
        }

        let model = Selector { rows };

        let rows_box = model.rows.widget();

        let widgets = view_output!();
        ComponentParts { model, widgets }
    }
}
