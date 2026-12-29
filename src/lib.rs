use std::fs::File;

use anyhow::Context;
use gettextrs::LocaleCategory;
use log::LevelFilter;
use simplelog::{ColorChoice, CombinedLogger, Config, TermLogger, TerminalMode, WriteLogger};

use crate::config::{GETTEXT_PACKAGE, LOCALEDIR};

pub mod config;
pub mod ui;
pub mod utils;

pub fn setup_logger() -> anyhow::Result<()> {
    let mut log_level_filter = LevelFilter::Warn;

    if cfg!(debug_assertions) {
        log_level_filter = LevelFilter::Debug;
    }

    CombinedLogger::init(vec![
        TermLogger::new(
            log_level_filter,
            Config::default(),
            TerminalMode::Mixed,
            ColorChoice::Auto,
        ),
        WriteLogger::new(
            LevelFilter::Debug,
            Config::default(),
            File::create("/tmp/xeonitte.log").context("Can't open log file: /tmp/xeonitte.log")?,
        ),
    ])
    .context("Failed to initialize loggers")
}

pub fn setup_gettext() -> anyhow::Result<()> {
    // Prepare i18n
    gettextrs::setlocale(LocaleCategory::LcAll, "");
    gettextrs::bindtextdomain(GETTEXT_PACKAGE, LOCALEDIR)
        .context("Unable to bind the text domain")?;
    gettextrs::bind_textdomain_codeset(GETTEXT_PACKAGE, "UTF-8")
        .context("Unable to bind the text domain codeset to UTF-8")?;
    gettextrs::textdomain(GETTEXT_PACKAGE).context("Unable to switch to the text domain")?;
    Ok(())
}
