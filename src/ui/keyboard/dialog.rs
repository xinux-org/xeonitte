use crate::ui::{
    keyboard::keyboard_model::KeyboardMsg,
    welcome::selector::{Selector, SelectorInit, SelectorRowOutput},
};
use adw::prelude::*;
use gettextrs::gettext;
use relm4::{gtk::glib, *};

pub static DIALOG_BROKER: MessageBroker<DialogMsg> = MessageBroker::new();

#[derive(Debug)]
pub struct Dialog {
    visible: bool,
    selector: Controller<Selector>,
}

#[derive(Debug)]
pub enum DialogMsg {
    Show,
    Hide,
}

#[relm4::component(pub)]
impl SimpleComponent for Dialog {
    type Init = ();
    type Input = DialogMsg;
    type Output = KeyboardMsg;

    view! {
        dialog =  adw::Dialog {
            set_title: &gettext("List of used e-imzo websites"),
            set_follows_content_size: true,
            set_presentation_mode: adw::DialogPresentationMode::Floating,

            #[wrap(Some)]
            set_child = &adw::ToolbarView {
                add_top_bar = &adw::HeaderBar,
                // #[wrap(Some)]
                set_content = model.selector.widget().into(),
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
            })
            .forward(sender.output_sender(), move |msg| match msg {
                SelectorRowOutput::Select(index) => KeyboardMsg::SetSelected(None),
            });

        let model = Dialog {
            visible: false,
            selector,
        };
        let widgets = view_output!();
        ComponentParts { model, widgets }
    }

    fn update(&mut self, msg: Self::Input, _sender: ComponentSender<Self>) {
        match msg {
            DialogMsg::Show => self.visible = true,
            DialogMsg::Hide => self.visible = false,
        }
    }
}
