use gtk::prelude::*;
use relm4::factory::{DynamicIndex, FactoryComponent, FactorySender};
use relm4::{RelmWidgetExt, gtk};

use crate::ui::keyboard::keyboard_model::KeyboardMsg;

#[derive(Debug)]
pub struct LayoutBox {
    default: bool,
    key: String,
    value: String,
}

// #[derive(Debug)]
// enum LayoutBoxMsg {
// }

// #[derive(Debug)]
// struct LayoutBoxInit {
//     default: bool,
//     key: String,
//     value: String,
// }

// #[derive(Debug)]
// enum LayoutBoxOutput {
//     Remove(String),
// }

#[relm4::factory(pub)]
impl FactoryComponent for LayoutBox {
    type Init = LayoutBox;
    type Input = ();
    type Output = KeyboardMsg;
    type CommandOutput = ();
    type ParentWidget = gtk::Box;

    view! {
        #[root]
        gtk::Box {
            add_css_class: "card",
            set_halign: gtk::Align::Fill,
            set_height_request: 150,
            set_width_request: 210,
            gtk::Overlay {
                set_hexpand: true,
                gtk::Box{
                    set_halign: gtk::Align::Center,
                    set_valign: gtk::Align::Center,
                    gtk::Box {
                        set_orientation: gtk::Orientation::Vertical,
                        gtk::Button {
                            set_can_target: self.default,
                            add_css_class: "flat",
                            gtk::Image {
                                set_pixel_size: 64,
                                set_icon_name: "org.gnome.Settings-keyboard-symbolic".into(),
                            },
                            connect_clicked[sender, key = self.key.clone()] => move |_| {
                                sender.output(KeyboardMsg::RemoveLayout(key.clone()));
                            }
                        },
                        gtk::Label {
                            set_text: &self.value,
                        },
                    },
                },
                add_overlay = &gtk::Button {
                    set_icon_name: "user-trash",
                    add_css_class: "circular",
                    set_margin_all: 8,
                    set_halign: gtk::Align::End,
                    set_valign: gtk::Align::Start,
                }
            }
        },
    }

    fn init_model(init: Self::Init, _index: &DynamicIndex, _sender: FactorySender<Self>) -> Self {
        init
    }

    //     fn update(&mut self, msg: Self::Input, _sender: FactorySender<Self>) {
    //         match msg {
    //
    //         }
    //     }
}
//
// struct App {
//     created_widgets: u8,
//     counters: FactoryVecDeque<Counter>,
// }
//
// #[derive(Debug)]
// enum AppMsg {
//     AddCounter,
//     RemoveCounter,
//     SendFront(DynamicIndex),
//     MoveUp(DynamicIndex),
//     MoveDown(DynamicIndex),
// }
//
// #[relm4::component]
// impl SimpleComponent for App {
//     type Init = u8;
//     type Input = AppMsg;
//     type Output = ();
//
//     view! {
//         gtk::Window {
//             set_title: Some("Factory example"),
//             set_default_size: (300, 100),
//
//             gtk::Box {
//                 set_orientation: gtk::Orientation::Vertical,
//                 set_spacing: 5,
//                 set_margin_all: 5,
//
//                 gtk::Button {
//                     set_label: "Add counter",
//                     connect_clicked => AppMsg::AddCounter,
//                 },
//
//                 gtk::Button {
//                     set_label: "Remove counter",
//                     connect_clicked => AppMsg::RemoveCounter,
//                 },
//
//                 #[local_ref]
//                 counter_box -> gtk::Box {
//                     set_orientation: gtk::Orientation::Vertical,
//                     set_spacing: 5,
//                 }
//             }
//         }
//     }
//
//     // Initialize the UI.
//     fn init(
//         counter: Self::Init,
//         root: Self::Root,
//         sender: ComponentSender<Self>,
//     ) -> ComponentParts<Self> {
//         let counters = FactoryVecDeque::builder()
//             .launch(gtk::Box::default())
//             .forward(sender.input_sender(), |output| match output {
//                 CounterOutput::SendFront(index) => AppMsg::SendFront(index),
//                 CounterOutput::MoveUp(index) => AppMsg::MoveUp(index),
//                 CounterOutput::MoveDown(index) => AppMsg::MoveDown(index),
//             });
//
//         let model = App {
//             created_widgets: counter,
//             counters,
//         };
//
//         let counter_box = model.counters.widget();
//         let widgets = view_output!();
//
//         ComponentParts { model, widgets }
//     }
//
//     fn update(&mut self, msg: Self::Input, _sender: ComponentSender<Self>) {
//         match msg {
//             AppMsg::AddCounter => {
//                 self.counters.guard().push_back(self.created_widgets);
//                 self.created_widgets = self.created_widgets.wrapping_add(1);
//             }
//             AppMsg::RemoveCounter => {
//                 self.counters.guard().pop_back();
//             }
//             AppMsg::SendFront(index) => {
//                 self.counters.guard().move_front(index.current_index());
//             }
//             AppMsg::MoveDown(index) => {
//                 let index = index.current_index();
//                 let new_index = index + 1;
//                 // Already at the end?
//                 if new_index < self.counters.len() {
//                     self.counters.guard().move_to(index, new_index);
//                 }
//             }
//             AppMsg::MoveUp(index) => {
//                 let index = index.current_index();
//                 // Already at the start?
//                 if index != 0 {
//                     self.counters.guard().move_to(index, index - 1);
//                 }
//             }
//         }
//     }
// }
//
// fn main() {
//     let app = RelmApp::new("relm4.example.factory");
//     app.run::<App>(0);
// }
