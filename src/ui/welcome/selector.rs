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
                set_max_width_chars: 30,
                set_ellipsize: gtk::pango::EllipsizeMode::End,
                set_hexpand: true,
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
    search_text: Option<String>,
    search_placeholder: Option<String>,
    show_search: bool,
    rows: FactoryVecDeque<SelectorRow>,
    pub list: Vec<(String, String)>,
    pub vadjustment: gtk::Adjustment,
}

pub struct SelectorInit {
    pub default: Option<String>,
    pub list: Vec<(String, String)>,
    pub search_placeholder: Option<String>,
    pub show_search: bool,
}

#[derive(Debug)]
pub enum SelectorMsg {
    Search(String),
    Select(String),
    ScrollTo(u32),
    ShowSearch(bool),
    ToggleSearch,
    // Works like key value. Since it can be sorted and insertion order is available, it is superior to hashmap
}

#[relm4::component(pub)]
impl SimpleComponent for Selector {
    type Init = SelectorInit;
    type Input = SelectorMsg;
    type Output = SelectorRowOutput;

    view! {
        adw::PreferencesGroup {
            gtk::Revealer {
                #[watch]
                set_reveal_child: model.search_text.is_some() || model.show_search,
                set_transition_type: gtk::RevealerTransitionType::SlideDown,
                gtk::Entry {
                    set_margin_bottom: 12,
                    set_placeholder_text: model.search_placeholder.as_deref(),
                    connect_changed[sender] => move |component| {
                        sender.input(SelectorMsg::Search(component.text().to_string()));
                    }
                }
                // #[local_ref]
                // search_bar -> gtk::SearchBar {
                    // margin_all: 40
                // },
            },
            #[name = "scroll"]
            gtk::ScrolledWindow {
                set_vexpand: true,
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

        let search = gtk::SearchEntry::new();

        search.set_hexpand(true);
        let search_bar = gtk::SearchBar::new();
        search_bar.set_child(Some(&search));
        search_bar.connect_entry(&search);
        // search_bar.connect
        // search_bar.set_key_capture_widget(Some(&window));
        // search_bar.set_search_mode(true);
        // search_bar.set_show_close_button(false);

        let model = Selector {
            search_text: None,
            show_search: init.show_search,
            search_placeholder: init.search_placeholder,
            rows,
            list: init.list,
            vadjustment: gtk::Adjustment::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        };

        let rows_box = model.rows.widget();

        let widgets = view_output!();

        let adj_upper: f64 = ((model.list.len() as u32) * 50).into();
        model.vadjustment.set_upper(adj_upper);
        widgets.scroll.set_vadjustment(Some(&model.vadjustment));

        ComponentParts { model, widgets }
    }

    fn update(&mut self, message: Self::Input, sender: ComponentSender<Self>) {
        match message {
            SelectorMsg::Select(key) => {
                dbg!(&key);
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
            SelectorMsg::Search(value) => self.search_text = value.into(),
            SelectorMsg::ShowSearch(bool) => self.show_search = bool,
            SelectorMsg::ToggleSearch => self.show_search = !self.show_search,
        }
    }
}
