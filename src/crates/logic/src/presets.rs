//! 预置扩展名与预设包：把「图标模式 + 自定义目录 + 逐项图标」导出为 JSON。
//!
//! 预设只描述「怎么设置图标」，不含任何注册表结果，因此导入后必须显式点「应用」才生效。

use serde::{Deserialize, Serialize};

use crate::clock::timestamp_slug_now;
use crate::icon::IconMode;
use crate::text::{encoded, encoded_str};

pub const PRESET_FORMAT: &str = "rsicon-preset";
pub const PRESET_VERSION: u32 = 1;

/// 预置常用扩展名（按用途分组）：应用注册覆盖范围使用
pub const PRESET_GROUPS: &[(&str, &[&str])] = &[
    (
        "code",
        &[
            "py", "rs", "go", "js", "ts", "tsx", "jsx", "vue", "java", "c", "cpp", "h", "cs", "rb",
            "php", "swift", "kt", "lua", "sh", "sql",
        ],
    ),
    (
        "config",
        &["json", "yaml", "yml", "toml", "ini", "conf", "env", "xml"],
    ),
    ("doc", &["md", "txt", "rst", "tex", "csv", "log"]),
    (
        "web",
        &["html", "htm", "css", "scss", "less", "svelte"],
    ),
];

/// 预置组的全部扩展名（去重排序）
pub fn all_preset_extensions() -> Vec<String> {
    let mut set: Vec<String> = PRESET_GROUPS
        .iter()
        .flat_map(|(_, exts)| exts.iter().map(|ext| ext.to_string()))
        .collect();
    set.sort();
    set.dedup();
    set
}

/// 扩展名合法性（与 `register::is_valid_extension` 保持一致；调用方先归一化）
pub fn is_valid_extension(extension: &str) -> bool {
    !extension.is_empty()
        && extension.len() <= 32
        && extension
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' || ch == '+')
}

/// 预设包
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    pub format: String,
    pub version: u32,
    /// 生成时间（Unix 秒）
    pub created_at: u64,
    pub mode: IconMode,
    pub custom_dir: String,
    /// 扩展名 → .ico 绝对路径（逐项指定的图标）
    pub per_extension: std::collections::BTreeMap<String, String>,
}

/// 由当前配置构造预设
pub fn build(mode: IconMode, custom_dir: &str, per_extension: &std::collections::BTreeMap<String, String>) -> Preset {
    Preset {
        format: PRESET_FORMAT.to_string(),
        version: PRESET_VERSION,
        created_at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_secs())
            .unwrap_or(0),
        mode,
        custom_dir: custom_dir.to_string(),
        per_extension: per_extension.clone(),
    }
}

/// 序列化为带缩进的 JSON 文本
pub fn to_text(preset: &Preset) -> String {
    let mut text = serde_json::to_string_pretty(preset).unwrap_or_else(|_| "{}".to_string());
    text.push('\n');
    text
}

/// 解析预设文本；校验失败返回编码后的 i18n key。
///
/// 对可疑字段采取「规范化 + 丢弃非法项」而不是整体失败，避免手工编辑的预设直接不可用。
pub fn parse(text: &str) -> Result<Preset, String> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|_| "preset.err.json".to_string())?;
    let Some(record) = value.as_object() else {
        return Err("preset.err.shape".to_string());
    };
    if record.get("format").and_then(|v| v.as_str()) != Some(PRESET_FORMAT) {
        return Err("preset.err.format".to_string());
    }
    let version = record
        .get("version")
        .and_then(|v| v.as_u64())
        .unwrap_or(0) as u32;
    if version > PRESET_VERSION {
        return Err(encoded(
            "preset.err.version",
            &[version.to_string(), PRESET_VERSION.to_string()],
        ));
    }
    let mode = match record.get("mode").and_then(|v| v.as_str()) {
        Some("app") => IconMode::App,
        Some("custom") => IconMode::Custom,
        _ => IconMode::System,
    };
    let custom_dir = record
        .get("customDir")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let mut per_extension = std::collections::BTreeMap::new();
    if let Some(map) = record.get("perExtension").and_then(|v| v.as_object()) {
        for (key, value) in map {
            let Some(value) = value.as_str() else { continue };
            if value.trim().is_empty() {
                continue;
            }
            let extension = key.trim().trim_start_matches('.').to_ascii_lowercase();
            if extension.is_empty() || extension.contains('.') {
                continue;
            }
            per_extension.insert(extension, value.to_string());
        }
    }
    let created_at = record
        .get("createdAt")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    Ok(Preset {
        format: PRESET_FORMAT.to_string(),
        version,
        created_at,
        mode,
        custom_dir,
        per_extension,
    })
}

/// 预设的默认文件名
pub fn file_name() -> String {
    format!("rsicon-preset-{}.json", timestamp_slug_now())
}

/// 校验扩展名列表并归一化（供设置页「手动添加」使用）：返回（合法项去重，非法项）
pub fn split_extensions(input: &str) -> (Vec<String>, Vec<String>) {
    let mut valid: Vec<String> = Vec::new();
    let mut invalid: Vec<String> = Vec::new();
    for part in input.split(|ch: char| ch.is_whitespace() || matches!(ch, ',' | '，' | ';' | '；')) {
        let ext = part.trim().trim_start_matches('.').to_ascii_lowercase();
        if ext.is_empty() {
            continue;
        }
        if is_valid_extension(&ext) {
            if !valid.contains(&ext) {
                valid.push(ext);
            }
        } else {
            invalid.push(ext);
        }
    }
    (valid, invalid)
}

/// 错误文案的便捷编码（供外部构造同款错误）
pub fn version_error(version: u32) -> String {
    encoded_str("preset.err.version", &[&version.to_string(), &PRESET_VERSION.to_string()])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn preset_groups_are_valid_unique() {
        let all = all_preset_extensions();
        assert!(all.len() >= 40);
        let mut copy = all.clone();
        copy.dedup();
        assert_eq!(all, copy, "all_preset_extensions must be deduplicated");
        for ext in &all {
            assert!(is_valid_extension(ext), "invalid preset extension: {ext}");
        }
    }

    #[test]
    fn preset_roundtrip() {
        let mut per = BTreeMap::new();
        per.insert("py".to_string(), r"C:\icons\py.ico".to_string());
        let preset = build(IconMode::Custom, r"C:\icons", &per);
        let text = to_text(&preset);
        let parsed = parse(&text).unwrap();
        assert_eq!(parsed.format, PRESET_FORMAT);
        assert_eq!(parsed.version, PRESET_VERSION);
        assert_eq!(parsed.mode, IconMode::Custom);
        assert_eq!(parsed.custom_dir, r"C:\icons");
        assert_eq!(parsed.per_extension.get("py").map(String::as_str), Some(r"C:\icons\py.ico"));
    }

    #[test]
    fn preset_parse_normalizes_and_rejects() {
        assert_eq!(parse("not json").unwrap_err(), "preset.err.json");
        assert_eq!(parse("[]").unwrap_err(), "preset.err.shape");
        assert_eq!(parse(r#"{"format":"other"}"#).unwrap_err(), "preset.err.format");
        let version_err = parse(r#"{"format":"rsicon-preset","version":99}"#).unwrap_err();
        assert!(version_err.starts_with("preset.err.version\u{1}99\u{1}"));

        let parsed = parse(
            r#"{"format":"rsicon-preset","version":1,"mode":"weird","customDir":5,
                "perExtension":{".PY":"C:\\py.ico","a.b":"x","bad":""," ": "y"}}"#,
        )
        .unwrap();
        assert_eq!(parsed.mode, IconMode::System);
        assert_eq!(parsed.custom_dir, "");
        assert_eq!(parsed.per_extension.len(), 1);
        assert!(parsed.per_extension.contains_key("py"));
    }

    #[test]
    fn split_extensions_mixed_input() {
        let (valid, invalid) = split_extensions(".PY, rs； md  a.b  py  bad/ext");
        assert_eq!(valid, vec!["py".to_string(), "rs".to_string(), "md".to_string()]);
        assert_eq!(invalid, vec!["a.b".to_string(), "bad/ext".to_string()]);
    }
}
