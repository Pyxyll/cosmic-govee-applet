mod app;
mod config;
mod govee;

fn main() -> cosmic::iced::Result {
    cosmic::applet::run::<app::AppModel>(())
}
