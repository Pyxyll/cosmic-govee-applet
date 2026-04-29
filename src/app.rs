use std::collections::HashMap;

use crate::config::Config;
use crate::govee::{self, Device, DeviceState};
use cosmic::app::{Core, Task};
use cosmic::cosmic_config::{self, CosmicConfigEntry};
use cosmic::iced::{Length, Subscription, window::Id};
use cosmic::prelude::*;
use cosmic::surface::action::{app_popup, destroy_popup};
use cosmic::widget;

const APP_ID: &str = "com.pyxyll.CosmicGoveeApplet";

#[derive(Default)]
pub struct AppModel {
    core: Core,
    popup: Option<Id>,
    config: Config,
    api_key_input: String,
    devices: Vec<Device>,
    states: HashMap<String, DeviceState>,
    error: Option<String>,
    loading: bool,
}

#[derive(Debug, Clone)]
pub enum Message {
    Surface(cosmic::surface::Action),
    PopupClosed(Id),
    UpdateConfig(Config),
    ApiKeyInput(String),
    SaveApiKey,
    Refresh,
    DevicesLoaded(Result<Vec<Device>, String>),
    StateLoaded(String, Result<DeviceState, String>),
    TogglePower(String),
    SetBrightness(String, u8),
    SetColor(String, u8, u8, u8),
    ControlResult(Result<(), String>),
}

impl cosmic::Application for AppModel {
    type Executor = cosmic::executor::Default;
    type Flags = ();
    type Message = Message;
    const APP_ID: &'static str = APP_ID;

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(core: Core, _flags: ()) -> (Self, Task<Message>) {
        let config = cosmic_config::Config::new(Self::APP_ID, Config::VERSION)
            .map(|ctx| match Config::get_entry(&ctx) {
                Ok(c) => c,
                Err((_e, c)) => c,
            })
            .unwrap_or_default();

        let api_key_input = config.api_key.clone();
        let has_key = !config.api_key.is_empty();

        let app = AppModel {
            core,
            config,
            api_key_input,
            ..Default::default()
        };

        let task = if has_key {
            cosmic::task::message(cosmic::Action::App(Message::Refresh))
        } else {
            Task::none()
        };
        (app, task)
    }

    fn on_close_requested(&self, id: Id) -> Option<Message> {
        Some(Message::PopupClosed(id))
    }

    fn view(&self) -> Element<Message> {
        let popup_id = self.popup;
        self.core
            .applet
            .icon_button("display-brightness-symbolic")
            .on_press_with_rectangle(move |_offset, _bounds| {
                if let Some(id) = popup_id {
                    Message::Surface(destroy_popup(id))
                } else {
                    Message::Surface(app_popup::<AppModel>(
                        |state: &mut AppModel| {
                            let new_id = Id::unique();
                            state.popup = Some(new_id);
                            let mut popup_settings = state.core.applet.get_popup_settings(
                                state.core.main_window_id().unwrap(),
                                new_id,
                                None,
                                None,
                                None,
                            );
                            popup_settings.positioner.size_limits =
                                cosmic::iced::Limits::NONE
                                    .max_width(380.0)
                                    .min_width(320.0)
                                    .min_height(180.0)
                                    .max_height(700.0);
                            popup_settings
                        },
                        None,
                    ))
                }
            })
            .into()
    }

    fn view_window(&self, _id: Id) -> Element<Message> {
        let content: Element<Message> = if self.config.api_key.is_empty() {
            self.setup_view()
        } else if let Some(err) = &self.error {
            widget::Column::new()
                .padding(12)
                .spacing(8)
                .push(widget::text("Error").size(16))
                .push(widget::text(err.clone()))
                .push(widget::button::standard("Retry").on_press(Message::Refresh))
                .into()
        } else if self.loading && self.devices.is_empty() {
            widget::Column::new()
                .padding(12)
                .push(widget::text("Loading devices..."))
                .into()
        } else if self.devices.is_empty() {
            widget::Column::new()
                .padding(12)
                .spacing(8)
                .push(widget::text("No devices found."))
                .push(widget::button::standard("Refresh").on_press(Message::Refresh))
                .into()
        } else {
            self.devices_view()
        };

        self.core.applet.popup_container(content).into()
    }

    fn subscription(&self) -> Subscription<Message> {
        self.core()
            .watch_config::<Config>(Self::APP_ID)
            .map(|update| Message::UpdateConfig(update.config))
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Surface(a) => {
                return cosmic::task::message(cosmic::Action::Cosmic(
                    cosmic::app::Action::Surface(a),
                ));
            }
            Message::PopupClosed(id) => {
                if self.popup.as_ref() == Some(&id) {
                    self.popup = None;
                }
            }
            Message::UpdateConfig(config) => {
                self.config = config;
            }
            Message::ApiKeyInput(s) => {
                self.api_key_input = s;
            }
            Message::SaveApiKey => {
                if let Ok(ctx) = cosmic_config::Config::new(Self::APP_ID, Config::VERSION) {
                    let mut new_config = self.config.clone();
                    new_config.api_key = self.api_key_input.trim().to_string();
                    let _ = new_config.write_entry(&ctx);
                    self.config = new_config;
                    self.error = None;
                    if !self.config.api_key.is_empty() {
                        return cosmic::task::message(cosmic::Action::App(Message::Refresh));
                    }
                }
            }
            Message::Refresh => {
                if self.config.api_key.is_empty() {
                    return Task::none();
                }
                self.loading = true;
                self.error = None;
                let key = self.config.api_key.clone();
                return Task::perform(govee::list_devices(key), |r| {
                    cosmic::Action::App(Message::DevicesLoaded(r))
                });
            }
            Message::DevicesLoaded(result) => {
                self.loading = false;
                match result {
                    Ok(devices) => {
                        self.devices = devices;
                        let key = self.config.api_key.clone();
                        let tasks: Vec<_> = self
                            .devices
                            .iter()
                            .map(|d| {
                                let dev = d.device.clone();
                                let model = d.model.clone();
                                let k = key.clone();
                                Task::perform(govee::get_state(k, dev, model), |(id, r)| {
                                    cosmic::Action::App(Message::StateLoaded(id, r))
                                })
                            })
                            .collect();
                        return Task::batch(tasks);
                    }
                    Err(e) => {
                        self.error = Some(e);
                    }
                }
            }
            Message::StateLoaded(device_id, result) => {
                if let Ok(state) = result {
                    self.states.insert(device_id, state);
                }
            }
            Message::TogglePower(device_id) => {
                if let Some(dev) = self.devices.iter().find(|d| d.device == device_id) {
                    let key = self.config.api_key.clone();
                    let dev_id = dev.device.clone();
                    let model = dev.model.clone();
                    let target_on =
                        !self.states.get(&device_id).map(|s| s.on).unwrap_or(false);
                    if let Some(s) = self.states.get_mut(&device_id) {
                        s.on = target_on;
                    }
                    return Task::perform(govee::turn(key, dev_id, model, target_on), |r| {
                        cosmic::Action::App(Message::ControlResult(r))
                    });
                }
            }
            Message::SetBrightness(device_id, val) => {
                if let Some(dev) = self.devices.iter().find(|d| d.device == device_id) {
                    let key = self.config.api_key.clone();
                    let dev_id = dev.device.clone();
                    let model = dev.model.clone();
                    if let Some(s) = self.states.get_mut(&device_id) {
                        s.brightness = val;
                    }
                    return Task::perform(
                        govee::set_brightness(key, dev_id, model, val),
                        |r| cosmic::Action::App(Message::ControlResult(r)),
                    );
                }
            }
            Message::SetColor(device_id, r, g, b) => {
                if let Some(dev) = self.devices.iter().find(|d| d.device == device_id) {
                    let key = self.config.api_key.clone();
                    let dev_id = dev.device.clone();
                    let model = dev.model.clone();
                    if let Some(s) = self.states.get_mut(&device_id) {
                        s.color = Some((r, g, b));
                    }
                    return Task::perform(
                        govee::set_color(key, dev_id, model, r, g, b),
                        |res| cosmic::Action::App(Message::ControlResult(res)),
                    );
                }
            }
            Message::ControlResult(result) => {
                if let Err(e) = result {
                    self.error = Some(e);
                }
            }
        }
        Task::none()
    }

    fn style(&self) -> Option<cosmic::iced::theme::Style> {
        Some(cosmic::applet::style())
    }
}

impl AppModel {
    fn setup_view(&self) -> Element<'_, Message> {
        widget::Column::new()
            .padding(12)
            .spacing(8)
            .push(widget::text("Govee API Key").size(16))
            .push(
                widget::text_input("paste API key here", &self.api_key_input)
                    .on_input(Message::ApiKeyInput)
                    .on_submit(|_| Message::SaveApiKey)
                    .password()
                    .width(Length::Fill),
            )
            .push(widget::button::suggested("Save").on_press(Message::SaveApiKey))
            .push(widget::text("Get a key at developer.govee.com").size(12))
            .into()
    }

    fn devices_view(&self) -> Element<'_, Message> {
        let mut col = widget::Column::new().padding(8).spacing(8);
        col = col.push(
            widget::Row::new()
                .push(widget::text("Govee").size(16).width(Length::Fill))
                .push(widget::button::standard("Refresh").on_press(Message::Refresh))
                .align_y(cosmic::iced::Alignment::Center),
        );

        for dev in &self.devices {
            let state = self.states.get(&dev.device).cloned().unwrap_or_default();
            let id = dev.device.clone();
            let id_b = dev.device.clone();
            let id_warm = dev.device.clone();
            let id_pink = dev.device.clone();

            let header = widget::Row::new()
                .spacing(8)
                .push(widget::text(dev.device_name.clone()).width(Length::Fill))
                .push(
                    widget::toggler(state.on)
                        .on_toggle(move |_| Message::TogglePower(id.clone())),
                )
                .align_y(cosmic::iced::Alignment::Center);

            let slider = widget::Row::new()
                .spacing(8)
                .push(
                    widget::text(format!("{}%", state.brightness))
                        .width(Length::Fixed(40.0)),
                )
                .push(
                    widget::slider(1..=100, state.brightness.max(1), move |v| {
                        Message::SetBrightness(id_b.clone(), v)
                    })
                    .width(Length::Fill),
                )
                .align_y(cosmic::iced::Alignment::Center);

            let presets = widget::Row::new()
                .spacing(8)
                .push(
                    widget::button::standard("Warm White")
                        .on_press(Message::SetColor(id_warm.clone(), 255, 200, 130)),
                )
                .push(
                    widget::button::standard("Pink")
                        .on_press(Message::SetColor(id_pink.clone(), 255, 6, 63)),
                );

            col = col.push(
                widget::container(
                    widget::Column::new()
                        .spacing(6)
                        .push(header)
                        .push(slider)
                        .push(presets),
                )
                .padding(8),
            );
        }

        col.into()
    }
}
