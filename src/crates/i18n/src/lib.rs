//! 国际化：中英字典 + 翻译函数 + 语言探测。
//!
//! - 字典位于 `src/assets/i18n/{zh,en}.json`，构建期嵌入；条目键集必须一致（有单测校验）
//! - `t(key)` 取当前语言文本；`tf(key, params)` 支持 `{0}` 占位
//! - 后端日志/错误沿用 `key` 或 `key\u{1}参数1\u{1}参数2` 编码（`logic::text`），
//!   由 `t_encoded` 还原；参数里嵌套的编码串也会被逐层翻译
//! - key 缺失时先回退中文、再回退 key 原文，不会出现空白

use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

use serde::{Deserialize, Serialize};

/// 实际语言
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    Zh,
    En,
}

/// 配置里保存的语言项：auto = 跟随系统
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LangPref {
    #[default]
    Auto,
    Zh,
    En,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::Zh => "zh",
            Lang::En => "en",
        }
    }
}

impl LangPref {
    pub fn code(self) -> &'static str {
        match self {
            LangPref::Auto => "auto",
            LangPref::Zh => "zh",
            LangPref::En => "en",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "auto" => Some(LangPref::Auto),
            "zh" => Some(LangPref::Zh),
            "en" => Some(LangPref::En),
            _ => None,
        }
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

/// 切换当前语言（由 state 在语言变化时调用）
pub fn set(lang: Lang) {
    CURRENT.store(match lang {
        Lang::Zh => 0,
        Lang::En => 1,
    }, Ordering::Relaxed);
}

/// 当前语言
pub fn get() -> Lang {
    match CURRENT.load(Ordering::Relaxed) {
        1 => Lang::En,
        _ => Lang::Zh,
    }
}

/// 按系统界面语言判断（Windows 主语言为中文 → 中文，否则英文）
pub fn detect() -> Lang {
    // SAFETY：GetUserDefaultUILanguage 无参数、无副作用，仅读取当前用户界面语言。
    let lang_id = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() };
    // 主语言 ID 位于低 10 位；0x04 = LANG_CHINESE
    if (lang_id & 0x03ff) == 0x04 { Lang::Zh } else { Lang::En }
}

/// 把配置里的语言项解析成实际语言：auto = 跟随系统
pub fn resolve(pref: LangPref) -> Lang {
    match pref {
        LangPref::Auto => detect(),
        LangPref::Zh => Lang::Zh,
        LangPref::En => Lang::En,
    }
}

struct Dictionaries {
    zh: HashMap<String, String>,
    en: HashMap<String, String>,
}

fn dictionaries() -> &'static Dictionaries {
    static DICTS: OnceLock<Dictionaries> = OnceLock::new();
    DICTS.get_or_init(|| {
        let zh: HashMap<String, String> =
            serde_json::from_str(include_str!("../../../assets/i18n/zh.json"))
                .expect("zh.json dictionary is valid");
        let en: HashMap<String, String> =
            serde_json::from_str(include_str!("../../../assets/i18n/en.json"))
                .expect("en.json dictionary is valid");
        Dictionaries { zh, en }
    })
}

fn lookup(lang: Lang, key: &str) -> Option<&'static str> {
    let dicts = dictionaries();
    let table = match lang {
        Lang::Zh => &dicts.zh,
        Lang::En => &dicts.en,
    };
    table.get(key).map(|text| text.as_str())
}

/// 翻译：缺失时回退中文，再不行原样返回 key
pub fn t(key: &str) -> String {
    lookup(get(), key)
        .or_else(|| lookup(Lang::Zh, key))
        .unwrap_or(key)
        .to_string()
}

/// 翻译并替换 `{0}` `{1}` 占位；参数内部的编码串会被递归翻译
pub fn tf<P: AsRef<str>>(key: &str, params: &[P]) -> String {
    let template = t(key);
    format_template(&template, params)
}

fn format_template<P: AsRef<str>>(template: &str, params: &[P]) -> String {
    let mut out = template.to_string();
    for (index, value) in params.iter().enumerate() {
        let raw = value.as_ref();
        let value = if raw.contains('\u{1}') {
            t_encoded(raw)
        } else {
            raw.to_string()
        };
        out = out.replace(&format!("{{{index}}}"), &value);
    }
    out
}

/// 还原后端编码的错误文本（`key` 或 `key\u{1}参数…`）；普通文本原样返回
pub fn t_encoded(value: &str) -> String {
    if !value.contains('\u{1}') {
        return t(value);
    }
    let mut parts = value.split('\u{1}');
    let key = parts.next().unwrap_or("");
    let params: Vec<&str> = parts.collect();
    let template = t(key);
    format_template(&template, &params)
}

/// 渲染一条日志行（key + 参数）
pub fn render(key: &str, params: &[String]) -> String {
    tf(key, params)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dictionaries_have_same_keys() {
        let dicts = dictionaries();
        let mut zh: Vec<&String> = dicts.zh.keys().collect();
        let mut en: Vec<&String> = dicts.en.keys().collect();
        zh.sort();
        en.sort();
        assert_eq!(zh, en, "zh/en dictionaries must have identical key sets");
        assert!(zh.len() > 300);
    }

    #[test]
    fn placeholders_and_encoded_render() {
        set(Lang::Zh);
        assert_eq!(t("app.title"), "Zwico");
        assert_eq!(tf("list.counter", &[&"1", &"12"]), "已选 1 / 共 12");
        assert_eq!(t_encoded("back.assocLoaded\u{1}12"), "已加载 12 个文件关联");
        // 缺失 key 回退原文
        assert_eq!(t("no.such.key"), "no.such.key");
        set(Lang::En);
        assert_eq!(tf("list.counter", &[&"1", &"12"]), "1 of 12 selected");
        // 参数中嵌套编码错误
        let nested = tf("failFormat", &["fail.load", "back.regError\u{1}Software\\Classes\u{1}denied"]);
        assert!(nested.contains("Registry operation failed (HKCU\\Software\\Classes): denied"));
        set(Lang::Zh);
    }
}
