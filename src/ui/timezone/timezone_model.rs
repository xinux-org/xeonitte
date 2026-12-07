use crate::ui::welcome::selector::{Selector, SelectorInit, SelectorRowOutput};
use crate::ui::window::AppMsg;
use adw::prelude::*;
use gettextrs::gettext;
use gnome_desktop::{self, WallClockExt};
use log::trace;
use relm4::gtk::glib::{self, TimeZone};
use relm4::*;
use std::{collections::HashMap, process::Command};

#[tracker::track]
#[derive(Debug)]
pub struct TimeZoneModel {
    timezones: Vec<(String, Vec<(String, TimeZone)>)>,
    language: Option<String>,
    country: Option<String>,
    showall: bool,
    selectiongroup: gtk::CheckButton,
    selected: Option<String>,
    expanders: Vec<adw::ExpanderRow>,
    time: String,
    timelist: HashMap<TimeZone, gtk::Label>,
    #[tracker::no_eq]
    timezones_component: Controller<Selector>,
}

#[derive(Debug)]
pub enum TimeZoneMsg {
    ToggleShowall,
    SetSelected(Option<String>),
    SetCountry(Option<String>),
    SetTime(String),
    CheckSelected,
}

#[relm4::component(pub)]
impl SimpleComponent for TimeZoneModel {
    type Input = TimeZoneMsg;
    type Output = AppMsg;
    type Init = ();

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
                        set_label: &gettext("Timezone"),
                        add_css_class: "title-1"
                    },
                    model.timezones_component.widget(),
                }
            }
        }
    }

    fn init(
        _parent_window: Self::Init,
        root: Self::Root,
        sender: ComponentSender<Self>,
    ) -> ComponentParts<Self> {
        let mut locvec: Vec<libgweather::Location> = vec![];
        let x = libgweather::Location::world().unwrap();
        loop {
            let loc = x.next_child(locvec.last().cloned());
            if loc.is_none() {
                break;
            }
            let loc = loc.unwrap();
            locvec.push(loc);
        }

        let countries = libgweather::Location::world().unwrap();

        let y = countries.timezones();

        let selected = gnome_desktop::WallClock::new()
            .timezone()
            .map(|x| x.identifier().to_string());

        // if ["UTC", "CET", "Etc/GMT+12"].contains(&selected.as_ref().unwrap().as_str()) {
        //     selected = Some("America/New_York".to_string());
        // }
        // debug!("Selected timezone: {:?}", selected);

        let mut timezones: HashMap<String, Vec<(String, TimeZone)>> = HashMap::new();
        for tz in y.get(2..).unwrap() {
            if let (Some(country), Some(region)) = (
                tz.identifier().split('/').next(),
                tz.identifier().split('/').nth(1),
            ) {
                if !timezones.contains_key(country) {
                    timezones.insert(country.to_string(), vec![]);
                }
                timezones
                    .get_mut(country)
                    .unwrap()
                    .push((region.to_string(), tz.clone()));
            }
        }

        // vector of timezones and its UTC codes: (+5, ("Asia/Tashkent", "Asia/Tashkent"))
        // the logic "Asia/Tashkent" might be used twice here, but it is rare case.
        // because most of the times key&value won't be same, and here is exception
        let mut timezones_with_utc: Vec<(i32, (String, String))> = vec![];

        let tzvec = timezones.into_iter().collect::<Vec<_>>();
        for (_country, zones) in tzvec.clone() {
            for (_zone, tz) in zones {
                // offset is provided in seconds, so we need to convert it to hours
                let offset = tz.offset(0);
                let utc = ((offset % 3600) + offset) / 3600;
                let utc_str = if utc > 0 {
                    format!("+{utc}")
                } else {
                    utc.to_string()
                };
                timezones_with_utc.push((
                    utc,
                    (
                        tz.identifier().to_string(),
                        format!("(GMT {utc_str}) {}", tz.identifier()),
                    ),
                ));
            }
        }

        // sort timezones based on utc codes, e.g: GMT -1, GMT 0, GMT +1
        timezones_with_utc.sort_by(|(a, _), (b, _)| a.cmp(b));
        dbg!(&timezones_with_utc);

        let timezones_vec: Vec<(String, String)> =
            timezones_with_utc.into_iter().map(|(_, tz)| tz).collect();

        let timezones_component = Selector::builder()
            .launch(SelectorInit {
                default: None,
                list: timezones_vec,
            })
            .forward(sender.input_sender(), move |msg| match msg {
                SelectorRowOutput::Select(key) => TimeZoneMsg::SetSelected(key.into()),
            });

        let model = TimeZoneModel {
            language: Some("en".to_string()),
            country: Some("us".to_string()),
            timezones: tzvec,
            showall: true,
            selected,
            selectiongroup: gtk::CheckButton::new(),
            expanders: vec![],
            time: String::default(),
            timelist: HashMap::new(),
            timezones_component,
            tracker: 0,
        };

        let asyncsender = sender.clone();
        sender.command(|_, shutdown_receiver| {
            shutdown_receiver
                .register(async move {
                    loop {
                        let time = glib::DateTime::now(&glib::TimeZone::utc())
                            .unwrap()
                            .format("%H:%M")
                            .unwrap()
                            .to_string();
                        asyncsender.input(TimeZoneMsg::SetTime(time));
                        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                    }
                })
                .drop_on_shutdown()
        });

        let widgets = view_output!();

        ComponentParts { model, widgets }
    }

    fn update(&mut self, msg: Self::Input, sender: ComponentSender<Self>) {
        self.reset();
        match msg {
            TimeZoneMsg::SetSelected(layout) => {
                if layout.is_some() {
                    let _ = sender.output(AppMsg::SetTimezoneConfig(layout.clone()));
                }
                self.selectiongroup.set_active(layout.is_none());
                let _ = sender.output(AppMsg::SetCanGoForward(layout.is_some()));

                self.selected = layout;
                if let Some(selected) = &self.selected {
                    let _ = Command::new("timedatectl")
                        .arg("--no-ask-password")
                        .arg("set-timezone")
                        .arg(selected)
                        .spawn();
                }
            }
            TimeZoneMsg::CheckSelected => {
                trace!("TimeZoneMsg::CheckSelected {}", self.selected.is_some());
                let _ = sender.output(AppMsg::SetCanGoForward(self.selected.is_some()));
            }
            TimeZoneMsg::ToggleShowall => {
                if !self.showall {
                    for expander in &self.expanders {
                        expander.set_expanded(false);
                    }
                }
                self.showall = !self.showall;
            }
            TimeZoneMsg::SetTime(time) => {
                if time != self.time {
                    self.set_time(time);
                    self.timelist.clone().iter_mut().for_each(|(tz, label)| {
                        let timestr = if let Ok(time) = glib::DateTime::now(tz) {
                            time.format("%H:%M")
                                .unwrap_or_else(|_| glib::GString::from("??"))
                                .to_string()
                        } else {
                            "??".to_string()
                        };
                        label.set_label(&timestr);
                    });
                }
            }
            TimeZoneMsg::SetCountry(country) => self.country = country,
        }
    }
}
