use anyhow::Context;
use gettextrs::LocaleCategory;
use log::LevelFilter;
use simplelog::{ColorChoice, CombinedLogger, Config, TermLogger, TerminalMode, WriteLogger};
use std::fs::File;

use crate::config::{GETTEXT_PACKAGE, LOCALEDIR};

pub mod config;
pub mod modules;
pub mod ui;
pub mod utils;

pub fn get_memory_size() -> Option<u64> {
    let contents = std::fs::read_to_string("/proc/meminfo").unwrap_or_else(|e| {
        eprintln!("Couldnʻt read the /proc/meminfo file: {e}");
        "".into()
    });

    contents
        .lines()
        .filter(|line| line.contains("MemTotal"))
        .map(|x| {
            x.chars()
                .filter(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse::<u64>()
                .ok()
        })
        .collect::<Vec<_>>()
        .first()
        .copied()
        .flatten()
}

pub fn get_storage_size(device: &str, logical_block_size: u64) -> Option<u64> {
    let device = if device.contains("/dev/") {
        &device[5..]
    } else {
        device
    };
    let contents = std::fs::read_to_string(format!("/sys/class/block/{device}/size"))
        .unwrap_or_else(|e| {
            eprintln!("Couldn't read the /sys/class/block/{device}/size file: {e}",);
            "".to_string()
        })
        .trim()
        .to_string();

    contents
        .parse::<u64>()
        .ok()
        .map(|x| x * logical_block_size / 1_000_000)
}

// device format: sda, nvme0n1
pub fn get_disk_brand_name(device: &str) -> Option<String> {
    let contents = std::fs::read_to_string(format!("/sys/class/block/{device}/device/model"))
        .map(|text| text.trim().to_string());
    if let Err(why) = &contents {
        eprintln!("Couldn't read the /sys/class/block/{device}/device/model file: {why}");
    }

    contents.ok()
}

pub fn is_disk_busy(device: &str) -> bool {
    let contents = std::fs::read_to_string("/proc/mounts").unwrap_or_default();
    let device = format!("/dev/{}", device);
    contents.contains(&device)
}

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
