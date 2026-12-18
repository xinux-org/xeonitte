use relm4::factory::{DynamicIndex, FactoryComponent, FactorySender, FactoryVecDeque};
use relm4::{ComponentParts, ComponentSender, SimpleComponent};
use relm4::{adw, adw::prelude::*, gtk};
use std::convert::identity;

#[derive(Debug)]
pub struct SelectorRow {
    active: bool,
    key: String,
    value: String,
    group: gtk::ToggleButton,
}

#[derive(Debug)]
pub enum SelectorRowOutput {
    Select(String),
}

#[derive(Debug)]
pub enum SelectorRowMsg {
    Select(bool),
}

#[relm4::factory(pub)]
impl FactoryComponent for SelectorRow {
    type Init = SelectorRow;
    type Input = SelectorRowMsg;
    type Output = SelectorRowOutput;
    type CommandOutput = ();
    type ParentWidget = gtk::Box;

    view! {
        #[root]
        gtk::ToggleButton {
            #[watch]
            set_active: self.active,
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
    fn update(&mut self, message: Self::Input, _sender: FactorySender<Self>) {
        match message {
            SelectorRowMsg::Select(active) => self.active = active,
        }
    }
}

#[derive(Debug)]
pub struct Selector {
    // Works like key value. Since it can be sorted and insertion order is available, it is superior to hashmap
    pub list: Vec<(String, String)>,
    pub rows: FactoryVecDeque<SelectorRow>,
    pub vadjustment: gtk::Adjustment,
}

pub struct SelectorInit {
    pub default: Option<String>,
    pub list: Vec<(String, String)>,
}

#[derive(Debug, Clone)]
pub enum SelectorMsg {
    Select(String),
    ScrollTo(u32),
}

#[relm4::component(pub)]
impl SimpleComponent for Selector {
    type Init = SelectorInit;
    type Input = SelectorMsg;
    type Output = SelectorRowOutput;

    view! {
        adw::PreferencesGroup {
            #[name = "scroll"]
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
        init.list.clone().into_iter().for_each(|(key, value)| {
            rows.guard().push_back(SelectorRow {
                active: init
                    .default
                    .clone()
                    .is_some_and(|default_value| default_value.eq(&value)),
                group: group.clone(),
                key,
                value,
            });
        });

        // if there is default option available, then make it already chosen during init
        if let Some(key) = init.default {
            sender.input(SelectorMsg::Select(key.clone()));
            sender.output(SelectorRowOutput::Select(key));
        }

        let model = Selector {
            rows,
            list: init.list,
            vadjustment: gtk::Adjustment::new(0.0, 0.0, 0.0, 50.0, 0.0, 0.0),
        };

        let rows_box = model.rows.widget();

        let widgets = view_output!();

        let adj_upper: f64 = ((model.list.len() as u32) * 50).into();
        model.vadjustment.set_upper(adj_upper);
        model.vadjustment.set_page_size(8.0 * 50.0);

        // sender.input(SelectorMsg::ScrollTo(100));

        widgets.scroll.set_vadjustment(Some(&model.vadjustment));

        ComponentParts { model, widgets }
    }

    fn update(&mut self, message: Self::Input, sender: ComponentSender<Self>) {
        match message {
            SelectorMsg::Select(key) => {
                self.list.iter().position(|(k, _)| key == *k).map(|index| {
                    self.rows.send(index, SelectorRowMsg::Select(true));
                    sender.input(SelectorMsg::ScrollTo(index as u32));
                });
            }
            SelectorMsg::ScrollTo(index) => {
                // substract 4.5 because the box is able to show 8 rows at once
                // so the item is placed at the center when scroll ends
                let step = 4.5;
                let coefficient = index as f64 / self.list.len() as f64;
                self.vadjustment
                    .set_value((index as f64 - (step + step * coefficient)) * 50.0);
            }
        }
    }
}
