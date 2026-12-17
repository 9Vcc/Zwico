//! 展示层推断：把 DefaultIcon 原始值翻译成用户看得懂的「图标来源」。
//!
//! 解析规则与 `icon::parse_icon_value` 共用；这里只做**展示推断**，不回写任何数据。

use crate::association::FileAssociation;
use crate::icon::{self, IconState};
use crate::zed::Channel;

/// 标签色调（对应主题里的语义色 `-soft` / `-border` 成对使用）
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Ok,
    Info,
    Warn,
    Danger,
    Muted,
}

/// 图标来源描述（文案以 i18n key + 参数形式返回，由界面按当前语言渲染）
#[derive(Clone, Debug)]
pub struct IconDescription {
    pub label_key: &'static str,
    pub label_params: Vec<String>,
    pub tone: Tone,
    /// 需要翻译的详情（key + 参数）
    pub detail_key: Option<&'static str>,
    pub detail_params: Vec<String>,
    /// 无需翻译的详情（如文件路径，原样显示）
    pub detail_text: Option<String>,
}

impl IconDescription {
    fn new(label_key: &'static str, tone: Tone) -> Self {
        Self {
            label_key,
            label_params: Vec::new(),
            tone,
            detail_key: None,
            detail_params: Vec::new(),
            detail_text: None,
        }
    }

    fn with_detail_key(mut self, key: &'static str, params: Vec<String>) -> Self {
        self.detail_key = Some(key);
        self.detail_params = params;
        self
    }

    fn with_detail_text(mut self, text: String) -> Self {
        self.detail_text = Some(text);
        self
    }

    /// 详情的可读文本（当前语言）
    pub fn detail(&self) -> String {
        if let Some(key) = self.detail_key {
            i18n::tf(key, &self.detail_params)
        } else {
            self.detail_text.clone().unwrap_or_default()
        }
    }

    /// 标签的可读文本（当前语言）
    pub fn label(&self) -> String {
        i18n::tf(self.label_key, &self.label_params)
    }
}

/// 取路径中的文件名
pub fn base_name(path: &str) -> String {
    path.rsplit(['\\', '/']).next().unwrap_or(path).to_string()
}

/// 通道对应的可执行文件名（用于判断是否为「Zed 应用图标」）
pub fn channel_exe_name(channel: Channel) -> &'static str {
    channel.exe_name()
}

/// 推断某个关联当前使用的图标来源
pub fn describe_icon(assoc: &FileAssociation, exe_name: &str) -> IconDescription {
    let raw = assoc.current_icon.as_deref().unwrap_or("");
    let (file, index) = icon::parse_icon_value(raw);

    if !assoc.has_default_icon || raw.is_empty() {
        return IconDescription::new("icon.none", Tone::Muted)
            .with_detail_key("icon.none.detail", Vec::new());
    }

    if assoc.icon_state == IconState::Missing {
        return IconDescription::new("icon.missing", Tone::Danger)
            .with_detail_key("icon.missing.detail", vec![file]);
    }

    let name = base_name(&file).to_lowercase();
    if name == "imageres.dll" {
        let suffix = index.map(|value| format!(",{value}")).unwrap_or_default();
        return IconDescription::new("icon.system", Tone::Info)
            .with_detail_key("icon.system.detail", vec![suffix]);
    }
    if name == exe_name.to_lowercase() {
        return IconDescription::new("icon.app", Tone::Ok).with_detail_text(file);
    }
    if name.ends_with(".ico") {
        let mut desc = IconDescription::new("icon.custom", Tone::Ok).with_detail_text(file);
        desc.label_params = vec![name];
        return desc;
    }
    IconDescription::new("icon.unknown", Tone::Warn).with_detail_text(raw.to_string())
}

/// 生效来源的 i18n key 后缀（`sourceKind.<key>`）
pub fn source_kind_key(source: crate::association::ProgIdSource) -> &'static str {
    use crate::association::ProgIdSource;
    match source {
        ProgIdSource::UserChoice => "sourceKind.userChoice",
        ProgIdSource::ClassesDefault => "sourceKind.classesDefault",
        ProgIdSource::ProgIdOnly => "sourceKind.progIdOnly",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::association::ProgIdSource;

    fn assoc(current: Option<&str>, state: IconState) -> FileAssociation {
        FileAssociation {
            extension: "md".to_string(),
            prog_id: "ZedG.md".to_string(),
            prog_id_source: ProgIdSource::ClassesDefault,
            shared_prog_id: false,
            shared_with: Vec::new(),
            has_default_icon: current.is_some(),
            current_icon: current.map(str::to_string),
            icon_state: state,
        }
    }

    #[test]
    fn describes_icon_sources() {
        let none = describe_icon(&assoc(None, IconState::None), "ZedG.exe");
        assert_eq!(none.label_key, "icon.none");
        assert_eq!(none.tone, Tone::Muted);

        let missing = describe_icon(&assoc(Some("\"C:\\gone\\py.ico\",0"), IconState::Missing), "ZedG.exe");
        assert_eq!(missing.label_key, "icon.missing");
        assert_eq!(missing.tone, Tone::Danger);
        assert_eq!(missing.detail_params, vec!["C:\\gone\\py.ico".to_string()]);

        let system = describe_icon(&assoc(Some("imageres.dll,-102"), IconState::Valid), "ZedG.exe");
        assert_eq!(system.label_key, "icon.system");
        assert_eq!(system.tone, Tone::Info);
        assert_eq!(system.detail_params, vec![",-102".to_string()]);

        let app = describe_icon(&assoc(Some("\"D:\\ZedG.exe\",0"), IconState::Valid), "ZedG.exe");
        assert_eq!(app.label_key, "icon.app");
        assert_eq!(app.tone, Tone::Ok);

        let custom = describe_icon(&assoc(Some("\"D:\\icons\\py.ico\",0"), IconState::Valid), "ZedG.exe");
        assert_eq!(custom.label_key, "icon.custom");
        assert_eq!(custom.label_params, vec!["py.ico".to_string()]);

        let unknown = describe_icon(&assoc(Some("weird.bin,1"), IconState::Valid), "ZedG.exe");
        assert_eq!(unknown.label_key, "icon.unknown");
        assert_eq!(unknown.tone, Tone::Warn);
    }

    #[test]
    fn base_name_handles_both_separators() {
        assert_eq!(base_name(r"D:\Scoop\apps\zedg\ZedG.exe"), "ZedG.exe");
        assert_eq!(base_name("C:/icons/py.ico"), "py.ico");
        assert_eq!(base_name("bare"), "bare");
    }
}
