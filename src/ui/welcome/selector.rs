use relm4::factory::{DynamicIndex, FactoryComponent, FactorySender, FactoryVecDeque};
use relm4::{ComponentParts, ComponentSender, RelmIterChildrenExt, RelmWidgetExt, SimpleComponent};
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
    search_text: String,
    search_placeholder: Option<String>,
    show_search: bool,
    rows: FactoryVecDeque<SelectorRow>,
    result_rows: FactoryVecDeque<SelectorRow>,
    selected: Option<String>,
    pub list: Vec<(String, String)>,
    pub vadjustment: gtk::Adjustment,
    center: f64,
    item_height: f64,
    gap: f64,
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
                set_reveal_child: !model.search_text.is_empty() || model.show_search,
                set_transition_type: gtk::RevealerTransitionType::SlideDown,
                gtk::Entry {
                    set_margin_bottom: 12,
                    set_placeholder_text: model.search_placeholder.as_deref(),
                    connect_changed[sender] => move |component| {
                        sender.input(SelectorMsg::Search(component.text().to_string()));
                    }
                }
            },
            #[name = "scroll"]
            gtk::ScrolledWindow {
                set_vexpand: true,
                // set_orientation: gtk::Orientation::Vertical,
                add_css_class: "rounded-scroll",
                gtk::Box {
                    #[local_ref]
                    rows_box -> gtk::Box {
                        #[watch]
                        set_visible: model.search_text.is_empty(),
                        set_orientation: gtk::Orientation::Vertical,
                        set_spacing: 1,
                        set_hexpand: true,
                        set_overflow: gtk::Overflow::Hidden,
                        add_css_class: "selector-box",
                    },
                    #[local_ref]
                    result_rows_box -> gtk::Box {
                        #[watch]
                        set_visible: !model.search_text.is_empty(),
                        set_orientation: gtk::Orientation::Vertical,
                        set_spacing: 1,
                        set_hexpand: true,
                        set_overflow: gtk::Overflow::Hidden,
                        add_css_class: "selector-box",
                    }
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

        let result_rows = FactoryVecDeque::builder()
            .launch(gtk::Box::default())
            .forward(sender.input_sender(), |output| match output {
                SelectorRowOutput::Select(key) => SelectorMsg::Select(key),
            });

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
        if let Some(key) = init.default.clone() {
            sender.input(SelectorMsg::Select(key.clone()));
            sender.output(SelectorRowOutput::Select(key));
        }

        let mut model = Selector {
            search_text: "".into(),
            show_search: init.show_search,
            search_placeholder: init.search_placeholder,
            selected: init.default,
            rows,
            result_rows,
            list: init.list,
            vadjustment: gtk::Adjustment::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
            center: 3.5,
            gap: 1.0,
            item_height: 48.0,
        };

        let rows_box = model.rows.widget();
        let result_rows_box = model.result_rows.widget();

        let widgets = view_output!();

        let item_height = widgets
            .scroll
            .child()
            .and_then(|w| w.dynamic_cast::<gtk::Viewport>().ok())
            .and_then(|w| w.child())
            .and_then(|w| w.dynamic_cast::<gtk::Box>().ok())
            .and_then(|w| w.first_child())
            .and_then(|w| w.dynamic_cast::<gtk::Box>().ok())
            .and_then(|w| w.first_child())
            .map(|w| w.preferred_size().0.height() as f64)
            .unwrap_or(48.0);

        let gap: f64 = widgets
            .scroll
            .child()
            .and_then(|w| w.dynamic_cast::<gtk::Viewport>().ok())
            .and_then(|w| w.child())
            .and_then(|w| w.dynamic_cast::<gtk::Box>().ok())
            .and_then(|w| w.first_child())
            .and_then(|w| w.dynamic_cast::<gtk::Box>().ok())
            .map(|w| w.spacing() as f64)
            .unwrap_or(48.0);

        model.item_height = item_height;
        model.gap = gap;

        // items.len() * (item_height + gap) - gap
        // because box is [item, gap, item, gap, item]
        let adj_upper = (model.list.len() as f64) * (model.item_height + model.gap) - model.gap;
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
                if !self.search_text.is_empty() {
                    self.search_text = "".into();
                    self.selected = key.clone().into();
                }
            }
            SelectorMsg::ScrollTo(index) => {
                self.vadjustment
                    .set_value((index as f64 - self.center) * (self.item_height + self.gap));
            }
            SelectorMsg::Search(value) => {
                if !value.is_empty() {
                    self.result_rows.guard().clear();
                    let group = gtk::ToggleButton::new();
                    self.list
                        .iter()
                        .filter(|(_k, v)| v.to_lowercase().contains(&value.to_lowercase()))
                        .for_each(|(k, v)| {
                            self.result_rows.guard().push_back(SelectorRow {
                                active: self.selected.clone().map(|s| s == *k).unwrap_or(false),
                                group: group.clone(),
                                key: k.into(),
                                value: v.into(),
                            });
                        });
                }
                self.search_text = value.clone();
            }
            SelectorMsg::ShowSearch(bool) => self.show_search = bool,
            SelectorMsg::ToggleSearch => self.show_search = !self.show_search,
        }
    }
}
