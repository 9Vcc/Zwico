//! 撤销快照：写入前记录 DefaultIcon 原值，撤销时恢复（只能使用一次）。
//!
//! 快照保存在应用数据目录的 `undo.json`（跨进程可用的唯一持久状态）。

use serde::{Deserialize, Serialize};

use crate::icon::IconTarget;
use crate::registry;
use crate::text::{encoded, short_reason};

/// 撤销快照：写入前记录的 DefaultIcon 原值
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct UndoSnapshot {
    /// Unix 秒
    pub timestamp: u64,
    /// "apply" | "remove"
    pub action: String,
    pub entries: Vec<UndoEntry>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct UndoEntry {
    pub prog_id: String,
    pub extension: String,
    /// 写入前的 DefaultIcon 值（None 表示原本没有）
    pub previous: Option<String>,
}

/// 撤销可用性（界面据此决定按钮是否可点）
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UndoStatus {
    pub available: bool,
    /// Unix 秒
    pub timestamp: Option<u64>,
    pub action: Option<String>,
    pub count: usize,
}

/// 查询撤销状态（只读）
pub fn status() -> UndoStatus {
    match read() {
        Some(snapshot) => UndoStatus {
            available: !snapshot.entries.is_empty(),
            timestamp: Some(snapshot.timestamp),
            action: Some(snapshot.action),
            count: snapshot.entries.len(),
        },
        None => UndoStatus::default(),
    }
}

/// 写前快照：记录每个目标当前的 DefaultIcon 原值
pub fn capture(targets: &[IconTarget], action: &str) -> UndoSnapshot {
    let entries = targets
        .iter()
        .map(|target| {
            let previous = registry::get_default_value(&format!("{}\\DefaultIcon", target.prog_id))
                .ok()
                .flatten();
            UndoEntry {
                prog_id: target.prog_id.clone(),
                extension: target.extension.clone(),
                previous,
            }
        })
        .collect();

    UndoSnapshot {
        timestamp: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_secs())
            .unwrap_or(0),
        action: action.to_string(),
        entries,
    }
}

/// 读取撤销快照（不存在 / 损坏时返回 None）
pub fn read() -> Option<UndoSnapshot> {
    let path = paths::undo_path().ok()?;
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

/// 写入撤销快照（覆盖上一次）
pub fn save(snapshot: &UndoSnapshot) -> Result<(), String> {
    let path = paths::undo_path().map_err(|err| encoded("back.appDataDir", &[err.to_string()]))?;
    let json = serde_json::to_string_pretty(snapshot)
        .map_err(|err| encoded("back.serializeFailed", &[err.to_string()]))?;
    std::fs::write(&path, json).map_err(|err| encoded("back.writeUndoFailed", &[err.to_string()]))
}

/// 删除撤销快照（撤销成功后调用，保证只能用一次）
pub fn clear() {
    if let Ok(path) = paths::undo_path() {
        let _ = std::fs::remove_file(path);
    }
}

/// 按快照恢复 DefaultIcon 原值
///
/// 返回（成功恢复数，失败明细：扩展名 + 原因）。失败不中断后续条目。
pub fn restore(snapshot: &UndoSnapshot) -> (usize, Vec<(String, String)>) {
    let mut restored = 0usize;
    let mut failures: Vec<(String, String)> = Vec::new();
    for entry in &snapshot.entries {
        let key = format!("{}\\DefaultIcon", entry.prog_id);
        let result = match &entry.previous {
            Some(value) => registry::set_default_value(&key, value),
            None => registry::delete_key(&key),
        };
        match result {
            Ok(()) => restored += 1,
            Err(err) => failures.push((entry.extension.clone(), short_reason(&err))),
        }
    }
    (restored, failures)
}
