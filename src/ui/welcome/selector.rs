use relm4::factory::{DynamicIndex, FactoryComponent, FactorySender, FactoryVecDeque};
use relm4::{ComponentParts, ComponentSender, SimpleComponent};
use relm4::{adw, adw::prelude::*, gtk};
use std::convert::identity;

#[derive(Debug)]
pub struct SelectorRow {
    is_default: bool,
    content: String,
    group: gtk::ToggleButton,
}

#[derive(Debug)]
pub enum SelectorRowOutput {
    Select(usize),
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

            connect_toggled[sender, index] => move |button| {
                if button.is_active() {
                    sender.output(SelectorRowOutput::Select(index.current_index()));
                }
            },

            #[name(label)]
            gtk::Label {
                #[watch]
                set_label: &self.content,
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
    search_text: Option<String>,
    search_placeholder: Option<String>,
    show_search: bool,
    rows: FactoryVecDeque<SelectorRow>,
}

pub struct SelectorInit {
    pub default: Option<usize>,
    pub list: Vec<String>,
    pub search_placeholder: Option<String>,
    pub show_search: bool,
}

#[derive(Debug)]
pub enum SelectorMsg {
    Search(String),
    ShowSearch(bool),
    ToggleSearch,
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
        init.list.iter().enumerate().for_each(|(index, row)| {
            rows.guard().push_back(SelectorRow {
                is_default: init.default.is_some_and(|value| value == index),
                content: row.into(),
                group: group.clone(),
            });
        });

        // if there is default option available, then make it already chosen during init
        if let Some(index) = init.default {
            sender.output(SelectorRowOutput::Select(index));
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
        };

        let rows_box = model.rows.widget();

        let widgets = view_output!();
        ComponentParts { model, widgets }
    }

    fn update(&mut self, message: Self::Input, _sender: ComponentSender<Self>) {
        match message {
            SelectorMsg::Search(value) => self.search_text = value.into(),
            SelectorMsg::ShowSearch(bool) => self.show_search = bool,
            SelectorMsg::ToggleSearch => self.show_search = !self.show_search,
        }
    }
}
