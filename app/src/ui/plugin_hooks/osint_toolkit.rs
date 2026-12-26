//! OSINTToolkit: pure-Rust Discord Snowflake decoder and timestamp inspector.

use super::super::{Root, color};
use chrono::{DateTime, Utc};
use gpui::{AnyElement, Context, FontWeight, IntoElement, ParentElement, Styled, div, px};

#[allow(dead_code)]
pub(in crate::ui) const ID: &str = "OSINTToolkit";
pub(in crate::ui) const DISCORD_EPOCH_MS: u64 = 1_420_070_400_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) struct SnowflakeInfo {
    pub id: u64,
    pub timestamp_ms: u64,
    pub worker_id: u64,
    pub process_id: u64,
    pub increment: u64,
}

impl SnowflakeInfo {
    pub(in crate::ui) fn decode(id: u64) -> Self {
        Self {
            id,
            timestamp_ms: (id >> 22) + DISCORD_EPOCH_MS,
            worker_id: (id & 0x003E_0000) >> 17,
            process_id: (id & 0x0001_F000) >> 12,
            increment: id & 0x0FFF,
        }
    }

    pub(in crate::ui) fn utc_string(self) -> String {
        let secs = (self.timestamp_ms / 1000) as i64;
        let nanos = ((self.timestamp_ms % 1000) * 1_000_000) as u32;
        DateTime::<Utc>::from_timestamp(secs, nanos)
            .map(|dt| dt.format("%Y-%m-%d %H:%M:%S UTC").to_string())
            .unwrap_or_else(|| "Invalid timestamp".to_owned())
    }
}

#[allow(dead_code)]
pub(in crate::ui) fn on() -> bool {
    !crate::plugins::bypassed() && crate::plugins::on(ID)
}

impl Root {
    pub(super) fn osint_toolkit_settings(&self, _cx: &mut Context<Self>) -> AnyElement {
        let sample = self
            .stores
            .current_user
            .as_ref()
            .map(|u| SnowflakeInfo::decode(u.id))
            .unwrap_or_else(|| SnowflakeInfo::decode(175_928_847_299_117_063));
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(color("--text-default"))
                    .child("Snowflake Decoder (Current Account)"),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(color("--text-muted"))
                    .child(format!(
                        "ID: {} | Created: {} | Worker: {} | Process: {} | Inc: {}",
                        sample.id,
                        sample.utc_string(),
                        sample.worker_id,
                        sample.process_id,
                        sample.increment
                    )),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_discord_example_snowflake() {
        let info = SnowflakeInfo::decode(175_928_847_299_117_063);
        assert_eq!(info.timestamp_ms, 1_462_015_105_796);
        assert_eq!(info.worker_id, 1);
        assert_eq!(info.process_id, 0);
        assert_eq!(info.increment, 7);
    }
}
