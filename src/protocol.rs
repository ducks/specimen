use schemars::JsonSchema;

pub const VERSION: &str = "20261226";
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

#[derive(Deserialize, Serialize, Clone, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Limits {
    pub characters: usize,
    pub distinct: usize,
    pub size: u32,
    pub width: u32,
    pub height: u32,
    pub pixels: u32,
    pub features: Vec<String>,
    pub per_minute: u32,
    #[serde(default = "default_key_rate")]
    pub key_per_minute: u32,
    #[serde(default = "default_global_rate")]
    pub global_per_minute: u32,
    #[serde(default = "default_read_rate")]
    pub reads_per_minute: u32,
    pub jobs: usize,
    pub timeout_ms: u64,
    pub ttl_seconds: u64,
    pub cache_bytes: usize,
    pub warnings: bool,
    pub watermark: String,
}
fn default_key_rate() -> u32 {
    120
}
fn default_global_rate() -> u32 {
    240
}
fn default_read_rate() -> u32 {
    180
}

#[derive(Deserialize, Serialize, Clone, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Access {
    Public,
    Authenticated,
    Catalog,
    Disabled,
}
#[derive(Deserialize, Serialize, Clone, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Style {
    #[schemars(regex(pattern = "^[a-z0-9][a-z0-9-]{0,63}$"))]
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub axes: Vec<Axis>,
    #[serde(default)]
    pub instances: Vec<Instance>,
}
#[derive(Deserialize, Serialize, Clone, JsonSchema)]
pub struct Axis {
    pub tag: String,
    pub min: f32,
    pub default: f32,
    pub max: f32,
}
#[derive(Deserialize, Serialize, Clone, JsonSchema)]
pub struct Instance {
    pub name: String,
    pub axes: BTreeMap<String, f32>,
}
#[derive(Deserialize, Serialize, Clone, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Family {
    #[schemars(regex(pattern = "^[a-z0-9][a-z0-9-]{0,63}$"))]
    pub id: String,
    pub name: String,
    pub classification: String,
    pub description: String,
    pub tags: Vec<String>,
    pub design_date: Option<String>,
    pub credits: Vec<String>,
    pub provenance: String,
    pub scripts: Vec<String>,
    pub languages: Vec<String>,
    pub coverage: String,
    pub license: String,
    pub license_url: String,
    pub purchase_url: Option<String>,
    pub specimen_url: String,
    pub access: Access,
    #[schemars(regex(pattern = "^[a-z0-9][a-z0-9-]{0,63}$"))]
    pub revision: String,
    pub styles: Vec<Style>,
}
#[derive(Deserialize, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Preview {
    #[schemars(regex(pattern = "^[a-z0-9][a-z0-9-]{0,63}$"))]
    pub family_id: String,
    #[schemars(regex(pattern = "^[a-z0-9][a-z0-9-]{0,63}$"))]
    pub style_id: String,
    #[schemars(length(min = 1, max = 1024))]
    pub text: String,
    #[serde(default = "size")]
    #[schemars(range(min = 8, max = 256))]
    pub size_px: u32,
    #[serde(default = "width")]
    #[schemars(range(min = 64, max = 4096))]
    pub width_px: u32,
    #[serde(default = "height")]
    #[schemars(range(min = 48, max = 2048))]
    pub height_px: u32,
    #[serde(default = "ink")]
    #[schemars(regex(pattern = "^#[0-9a-fA-F]{6}$"))]
    pub foreground: String,
    #[serde(default = "paper")]
    #[schemars(regex(pattern = "^#[0-9a-fA-F]{6}$"))]
    pub background: String,
    #[serde(default = "left")]
    #[schemars(regex(pattern = "^(left|center|right)$"))]
    pub align: String,
    #[serde(default)]
    #[schemars(range(min = -4.0, max = 20.0))]
    pub tracking: f32,
    #[serde(default = "leading")]
    #[schemars(range(min = 0.8, max = 3.0))]
    pub line_height: f32,
    #[serde(default)]
    pub axes: BTreeMap<String, f32>,
    #[serde(default)]
    pub features: BTreeMap<String, bool>,
    #[serde(default = "lang")]
    pub language: String,
    #[serde(default = "ltr")]
    #[schemars(regex(pattern = "^(ltr|rtl)$"))]
    pub direction: String,
    #[serde(default = "png")]
    #[schemars(regex(pattern = "^png$"))]
    pub format: String,
}
fn size() -> u32 {
    56
}
fn width() -> u32 {
    1000
}
fn height() -> u32 {
    300
}
fn leading() -> f32 {
    1.2
}
fn ink() -> String {
    "#171717".into()
}
fn paper() -> String {
    "#f8f5ed".into()
}
fn left() -> String {
    "left".into()
}
fn lang() -> String {
    "und".into()
}
fn ltr() -> String {
    "ltr".into()
}
fn png() -> String {
    "png".into()
}
#[derive(Serialize, Deserialize, JsonSchema)]
pub struct Proof {
    pub preview_id: String,
    pub url: String,
    #[schemars(range(min = 64, max = 4096))]
    pub width_px: u32,
    #[schemars(range(min = 48, max = 2048))]
    pub height_px: u32,
    pub media_type: String,
    #[schemars(regex(pattern = "^[a-z0-9][a-z0-9-]{0,63}$"))]
    pub family_id: String,
    #[schemars(regex(pattern = "^[a-z0-9][a-z0-9-]{0,63}$"))]
    pub style_id: String,
    #[schemars(regex(pattern = "^[a-z0-9][a-z0-9-]{0,63}$"))]
    pub revision: String,
    pub axes: BTreeMap<String, f32>,
    pub warnings: Vec<String>,
    pub attribution: String,
    pub expires_at: u64,
}

pub fn id(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        && !s.starts_with('-')
}
pub fn color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|c| c.is_ascii_hexdigit())
}
impl Preview {
    pub fn validate(&self, l: &Limits) -> Result<(), &'static str> {
        if self.features.keys().any(|k| !l.features.contains(k)) {
            return Err("unsupported_feature");
        }
        if self.format != "png" {
            return Err("unsupported_format");
        }
        if !id(&self.family_id)
            || !id(&self.style_id)
            || !color(&self.foreground)
            || !color(&self.background)
            || !matches!(self.align.as_str(), "left" | "center" | "right")
            || !matches!(self.direction.as_str(), "ltr" | "rtl")
            || self.language.len() > 35
            || !self.language.split('-').enumerate().all(|(i, p)| {
                (1..=8).contains(&p.len())
                    && p.bytes()
                        .all(|c| c.is_ascii_alphabetic() || i > 0 && c.is_ascii_digit())
            })
            || !(8..=l.size).contains(&self.size_px)
            || !(64..=l.width).contains(&self.width_px)
            || !(48..=l.height).contains(&self.height_px)
            || self.width_px * self.height_px > l.pixels
            || !(-4.0..=20.).contains(&self.tracking)
            || !(0.8..=3.).contains(&self.line_height)
        {
            return Err("invalid_settings");
        }
        if self.text.trim().is_empty()
            || self.text.chars().count() > l.characters
            || self.text.chars().collect::<HashSet<_>>().len() > l.distinct
            || self.text.chars().any(|c| {
                c != '\n' && c.is_control()
                    || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            })
        {
            return Err("invalid_text");
        }
        Ok(())
    }
}

impl Style {
    pub fn resolve_axes(
        &self,
        requested: &BTreeMap<String, f32>,
    ) -> Result<BTreeMap<String, f32>, &'static str> {
        let mut resolved: BTreeMap<_, _> = self
            .axes
            .iter()
            .map(|axis| (axis.tag.clone(), axis.default))
            .collect();
        for (tag, value) in requested {
            let axis = self
                .axes
                .iter()
                .find(|a| a.tag == *tag)
                .ok_or("unsupported_axis")?;
            if !(axis.min..=axis.max).contains(value) {
                return Err("axis_out_of_range");
            }
            resolved.insert(tag.clone(), *value);
        }
        Ok(resolved)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validation() {
        assert!(!id("../font") && !id("Upper") && id("my-sans-1"));
        assert!(color("#abcdef") && !color("#00000000"));
        let json = serde_json::json!({"family_id":"a","style_id":"b","text":"e\u{301}"});
        let p: Preview = serde_json::from_value(json).unwrap();
        let config: crate::storage::Config =
            toml::from_str(include_str!("../examples/foundry.toml")).unwrap();
        assert!(p.validate(&config.limits).is_ok());
        assert_eq!(
            schemars::schema_for!(Preview).as_value()["additionalProperties"],
            false
        );
    }
}
