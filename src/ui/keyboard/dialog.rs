use crate::ui::{
    keyboard::keyboard_model::KeyboardMsg,
    welcome::selector::{Selector, SelectorInit, SelectorMsg, SelectorRowOutput},
};
use adw::prelude::*;
use gettextrs::gettext;
use relm4::*;

pub static DIALOG_BROKER: MessageBroker<DialogMsg> = MessageBroker::new();

#[derive(Debug)]
pub struct Dialog {
    visible: bool,
    selected: bool,
    selector: Controller<Selector>,
}

#[derive(Debug)]
pub enum DialogMsg {
    ShowSearch(bool),
    Selected(bool),
    ToggleSearch,
}

#[relm4::component(pub)]
impl SimpleComponent for Dialog {
    type Init = ();
    type Input = DialogMsg;
    type Output = KeyboardMsg;

    view! {
        dialog =  adw::Dialog {
            set_title: &gettext("List of keyboard layouts"),
            set_follows_content_size: true,
            set_presentation_mode: adw::DialogPresentationMode::Floating,
            #[wrap(Some)]
            set_child = &adw::ToolbarView {
                add_top_bar = &adw::HeaderBar {
                    set_show_end_title_buttons: false,
                    #[wrap(Some)]
                    set_title_widget = &adw::WindowTitle {
                        set_title: &gettext("Add new keyboard layout"),
                    },
                    pack_start = &gtk::Button {
                        set_icon_name: "system-search",
                        add_css_class: "circular",
                        connect_clicked[sender] => move |_| {
                            sender.input(DialogMsg::ToggleSearch);
                        }
                    },
                    pack_end = if model.selected {
                        gtk::Button {
                            set_icon_name: "object-select",
                            add_css_class: "suggested-action",
                            add_css_class: "circular",
                            connect_clicked[sender] => move |_| {
                        }
                    }} else {
                        gtk::Button {
                            // set_icon_name: "window-close",
                            add_css_class: "circular",
                            add_css_class: "raised",
                            connect_clicked[sender] => move |_| {
                            },
                            gtk::Image {
                                set_icon_name: Some("window-close"),
                                set_pixel_size: 24,
                            },
                        }
                    }
                },
                #[wrap(Some)]
                set_content = &gtk::Box {
                    set_margin_all: 20,
                    model.selector.widget(),
                }
            }
        }
    }

    fn init(
        _init: Self::Init,
        root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        let selector = Selector::builder()
            .launch(SelectorInit {
                default: None,
                list: vec![],
                search_placeholder: Some("Search layouts".into()),
            })
            .forward(sender.output_sender(), move |msg| match msg {
                SelectorRowOutput::Select(index) => KeyboardMsg::SetSelected(None),
            });

        let model = Dialog {
            visible: false,
            selected: false,
            selector,
        };
        let widgets = view_output!();
        ComponentParts { model, widgets }
    }

    fn update(&mut self, msg: Self::Input, _sender: ComponentSender<Self>) {
        match msg {
            DialogMsg::ToggleSearch => self.selector.emit(SelectorMsg::ToggleSearch),
            DialogMsg::ShowSearch(bool) => self.selector.emit(SelectorMsg::ShowSearch(bool)),
            DialogMsg::Selected(is_selected) => self.selected = is_selected,
        }
    }
}
