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
    // visible: bool,
    selected: bool,
    selector: Controller<Selector>,
}

#[derive(Debug)]
pub enum DialogMsg {
    ShowSearch(bool),
    Select(String),
    ToggleSearch,
    Close,
}

#[relm4::component(pub)]
impl Component for Dialog {
    type Init = ();
    type Input = DialogMsg;
    type Output = KeyboardMsg;
    type CommandOutput = ();

    view! {
        dialog =  adw::Dialog {
            set_title: &gettext("List of keyboard layouts"),
            set_follows_content_size: true,
            set_presentation_mode: adw::DialogPresentationMode::Floating,
            #[wrap(Some)]
            set_child = &adw::ToolbarView {
                set_margin_all: 4,
                add_top_bar = &adw::HeaderBar {
                    set_show_end_title_buttons: false,
                    #[wrap(Some)]
                    set_title_widget = &adw::WindowTitle {
                        set_title: &gettext("Add keyboard layout"),
                    },
                    pack_start = &gtk::Button {
                        set_label: "Back",
                        connect_clicked[sender] => move |_| {
                            sender.input(DialogMsg::Close);
                        }
                    },
                    pack_end = &gtk::Button {
                        set_label: "Apply",
                        add_css_class: "suggested-action",
                        #[watch]
                        set_sensitive: model.selected,
                        connect_clicked[sender] => move |_| {
                            sender.input(DialogMsg::Select("".into()));
                        },
                    }
                },
                #[wrap(Some)]
                set_content = &gtk::Box {
                    set_margin_all: 8,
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
                show_search: true,
            })
            .forward(sender.output_sender(), move |msg| match msg {
                SelectorRowOutput::Select(index) => KeyboardMsg::SetSelected(None),
            });

        let model = Dialog {
            // visible: false,
            selected: false,
            selector,
        };
        let widgets = view_output!();
        ComponentParts { model, widgets }
    }

    fn update_with_view(
        &mut self,
        widgets: &mut Self::Widgets,
        msg: Self::Input,
        sender: ComponentSender<Self>,
        root: &Self::Root,
    ) {
        match msg {
            DialogMsg::ToggleSearch => self.selector.emit(SelectorMsg::ToggleSearch),
            DialogMsg::ShowSearch(bool) => self.selector.emit(SelectorMsg::ShowSearch(bool)),
            DialogMsg::Select(key) => self.selected = true,
            DialogMsg::Close => {
                widgets.dialog.close();
            }
        }
    }
}
