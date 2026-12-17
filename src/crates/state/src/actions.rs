//! 全局动作：键盘快捷键派发到这些动作，由 `views::Root` 处理。
//!
//! 输入框聚焦时（`TextInput` 上下文）优先级更高的编辑绑定会先吃掉按键，
//! 因此全局绑定只作用于「不在输入框里」的场景（见 `zwico::actions::bind_keys`）。

use gpui::actions;

actions!(
    zwico,
    [
        /// Ctrl+A：选中列表中的全部可见项
        SelectAllVisible,
        /// Ctrl+Z：撤销上次操作
        UndoLast,
        /// Ctrl+R：重新加载关联列表
        ReloadList,
        /// Esc：关闭对话框 / 菜单 / 下拉，或清空选择
        Escape,
        /// Enter：确认对话框 / 下拉选项，或应用到选中项
        Confirm,
        /// ↑ / ↓：下拉菜单键盘导航
        MenuUp,
        MenuDown,
        /// 标题栏窗口按钮
        MinimizeWindow,
        HideWindow,
    ]
);
