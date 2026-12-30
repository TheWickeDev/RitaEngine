//! Real asynchronous Bevy loader, including bounded shutdown verification.

use bevy_asset::{Asset, AssetLoader, LoadContext, io::Reader};
use bevy_reflect::TypePath;
use rita_core::identity::AssetGuid;
use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

/// Player 與開發檔案來源使用相同的邏輯鍵。
pub const ROOM_KEY: &str = "valid.room";

/// 展示房間的邏輯資產識別，磁碟與內建來源共用。
pub const ROOM_GUID: AssetGuid = AssetGuid::from_u128(0xbb915ed4_ccb0_494c_87a9_44bbaa60c925);

/// 編譯時從開發 fixture 取出展示內容，供桌面 Player 的內建資產服務使用。
pub const BUNDLED_ROOM: &[u8] = include_bytes!("../assets/valid.room");

/// 桌面 host 使用同一個場景 GUID 與資產根目錄相對鍵。
pub const SCENE_GUID: AssetGuid = AssetGuid::from_u128(0xe54cb7ab_f239_4291_81fc_23e9a9bda33e);
pub const SCENE_KEY: &str = "pixel.scene";
pub const BUNDLED_SCENE: &[u8] = include_bytes!("../assets/pixel.scene");
pub const BUNDLED_MATERIALS: &[u8] = include_bytes!("../assets/pixel.material");

/// 同一場景可切換的幾何驗收情境。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scenario {
    Station,
    Ramp,
    Pilot,
    #[default]
    Classic,
}

impl Scenario {
    pub const ALL: [Self; 4] = [Self::Station, Self::Ramp, Self::Pilot, Self::Classic];

    /// 供工具列與退出紀錄共用的情境名稱。
    pub fn label(self) -> &'static str {
        match self {
            Self::Station => "Station",
            Self::Ramp => "Ramp",
            Self::Pilot => "Pilot",
            Self::Classic => "Classic",
        }
    }
}

/// 非同步載入的自轉速度與啟動情境。單行速度檔沿用舊房間。
#[derive(Asset, TypePath, Debug)]
pub struct RoomAsset {
    pub speed: f32,
    pub scenario: Scenario,
}

/// Tracks active loader futures without sharing the ECS World with workers.
#[derive(TypePath, Clone, Default)]
pub struct RoomLoader {
    pub active: Arc<AtomicUsize>,
}

struct LoadingGuard(Arc<AtomicUsize>);

impl Drop for LoadingGuard {
    /// Balance the active count on success, error, or future cancellation.
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// 解析每秒弧度與可選的 scenario 行，拒絕拼錯、重複或超出範圍的值。
fn parse_room(text: &str) -> std::io::Result<RoomAsset> {
    let mut lines = text.lines();
    let speed: f32 = lines
        .next()
        .unwrap_or_default()
        .trim()
        .parse()
        .map_err(std::io::Error::other)?;
    if !speed.is_finite() || !(0.0..=4.0).contains(&speed) {
        return Err(std::io::Error::other(
            "speed must be finite and between 0 and 4",
        ));
    }
    let scenario = match lines.next().map(str::trim) {
        None => Scenario::Classic,
        Some(line) => line
            .strip_prefix("scenario=")
            .and_then(|name| {
                Scenario::ALL
                    .into_iter()
                    .find(|s| s.label().eq_ignore_ascii_case(name))
            })
            .ok_or_else(|| std::io::Error::other("invalid scenario"))?,
    };
    if lines.next().is_some() {
        return Err(std::io::Error::other("unexpected room settings"));
    }
    Ok(RoomAsset { speed, scenario })
}

impl AssetLoader for RoomLoader {
    type Asset = RoomAsset;
    type Settings = ();
    type Error = std::io::Error;

    /// 非同步讀取 UTF-8、處理測試延遲後驗證速度與啟動情境。
    async fn load(
        &self,
        reader: &mut dyn Reader,
        _: &(),
        _: &mut LoadContext<'_>,
    ) -> Result<RoomAsset, Self::Error> {
        self.active.fetch_add(1, Ordering::SeqCst);
        let _guard = LoadingGuard(self.active.clone());
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        let text = std::str::from_utf8(&bytes)
            .map_err(std::io::Error::other)?
            .trim();
        let text = if let Some(value) = text.strip_prefix("slow:") {
            async_io::Timer::after(Duration::from_millis(200)).await;
            value
        } else {
            text
        };
        parse_room(text)
    }

    /// Register the Rita M0 .room file extension.
    fn extensions(&self) -> &[&str] {
        &["room"]
    }
}

/// 驗證舊資料、四個情境、跨平台換行和錯誤設定。
#[test]
fn scenario_settings_are_checked() {
    assert_eq!(parse_room("0.35").unwrap().scenario, Scenario::Classic);
    for scenario in Scenario::ALL {
        let settings = format!("0.5\r\nscenario={}", scenario.label().to_ascii_lowercase());
        assert_eq!(parse_room(&settings).unwrap().scenario, scenario);
    }
    for invalid in [
        "NaN",
        "0.4\nscenario=nope",
        "0.3\nscenario=ramp\nscenario=pilot",
    ] {
        assert!(parse_room(invalid).is_err());
    }
}
