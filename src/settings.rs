use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, BufReader, Write},
    path::PathBuf,
    sync::LazyLock,
};

use jiff::tz::TimeZoneDatabase;
use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

use crate::{clock::Alarm, theme::Theme};

pub static WORLD_TIME_ZONES: LazyLock<TimeZoneDatabase> = LazyLock::new(TimeZoneDatabase::bundled);

const CITIES: &[(&str, &str)] = &[
    ("Asia/Shanghai", "上海"),
    ("Asia/Tokyo", "东京"),
    ("Europe/London", "伦敦"),
    ("America/New_York", "纽约"),
    ("America/Los_Angeles", "洛杉矶"),
    ("Asia/Hong_Kong", "香港"),
    ("Asia/Taipei", "台北"),
    ("Asia/Singapore", "新加坡"),
    ("Asia/Seoul", "首尔"),
    ("Asia/Bangkok", "曼谷"),
    ("Asia/Kolkata", "加尔各答"),
    ("Asia/Dubai", "迪拜"),
    ("Europe/Paris", "巴黎"),
    ("Europe/Berlin", "柏林"),
    ("Europe/Rome", "罗马"),
    ("Europe/Moscow", "莫斯科"),
    ("Africa/Cairo", "开罗"),
    ("Africa/Johannesburg", "约翰内斯堡"),
    ("Australia/Sydney", "悉尼"),
    ("Pacific/Auckland", "奥克兰"),
    ("America/Chicago", "芝加哥"),
    ("America/Toronto", "多伦多"),
    ("America/Mexico_City", "墨西哥城"),
    ("America/Sao_Paulo", "圣保罗"),
    ("Pacific/Honolulu", "檀香山"),
    ("UTC", "协调世界时"),
];

pub fn city_name(zone: &str) -> &str {
    CITIES
        .iter()
        .find(|(known, _)| known.eq_ignore_ascii_case(zone))
        .map_or_else(|| zone.rsplit('/').next().unwrap_or(zone), |(_, name)| name)
}

pub fn city_matches(query: &str, added: &[String]) -> Vec<String> {
    let query = query.trim().to_ascii_lowercase();
    let matches = |zone: &str| {
        let identifier = zone.to_ascii_lowercase();
        !added
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(zone))
            && (city_name(zone).to_ascii_lowercase().contains(&query)
                || identifier.contains(&query)
                || identifier.replace('_', " ").contains(&query))
    };
    let known = CITIES.iter().map(|(zone, _)| *zone);
    known
        .clone()
        .filter(|zone| matches(zone))
        .map(str::to_owned)
        .chain(WORLD_TIME_ZONES.available().filter_map(|zone| {
            let zone = zone.as_str();
            (!known.clone().any(|known| known.eq_ignore_ascii_case(zone)) && matches(zone))
                .then(|| zone.to_owned())
        }))
        .collect()
}

#[derive(Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct Settings {
    pub cities: Vec<String>,
    pub alarms: Vec<Alarm>,
    #[serde(default, skip_serializing_if = "Theme::is_default")]
    pub theme: Theme,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            cities: CITIES[..5]
                .iter()
                .map(|(zone, _)| (*zone).to_owned())
                .collect(),
            alarms: Vec::new(),
            theme: Theme::default(),
        }
    }
}

pub struct Store {
    pub path: PathBuf,
}

impl Store {
    pub fn user() -> io::Result<Self> {
        let data_dir =
            dirs::data_local_dir().ok_or_else(|| io::Error::other("找不到用户数据目录"))?;
        let project = if cfg!(windows) {
            "MeridianClock/data"
        } else if cfg!(target_os = "macos") {
            "MeridianClock"
        } else {
            "meridianclock"
        };
        Ok(Self {
            path: data_dir.join(project).join("settings.json"),
        })
    }

    pub fn load(&self) -> io::Result<Settings> {
        let file = match File::open(&self.path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Settings::default()),
            Err(error) => return Err(error),
        };
        let settings: Settings = serde_json::from_reader(BufReader::new(file))
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        let mut unique = HashSet::new();
        if settings.cities.iter().any(|zone| {
            !unique.insert(zone.to_ascii_lowercase()) || WORLD_TIME_ZONES.get(zone).is_err()
        }) || settings.alarms.iter().any(|alarm| {
            alarm.name.chars().any(char::is_control)
                || alarm.time.second() != 0
                || alarm.time.subsec_nanosecond() != 0
        }) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "配置包含无效条目",
            ));
        }
        Ok(settings)
    }

    pub fn save(&self, settings: &Settings) -> io::Result<()> {
        let parent = self
            .path
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .ok_or_else(|| io::Error::other("找不到配置文件的上级目录"))?;
        fs::create_dir_all(parent)?;

        let mut temporary = NamedTempFile::new_in(parent)?;
        serde_json::to_writer_pretty(temporary.as_file_mut(), settings)?;
        temporary.write_all(b"\n")?;
        temporary.as_file().sync_all()?;
        temporary.persist(&self.path)?;
        Ok(())
    }
}
