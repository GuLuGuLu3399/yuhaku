//预防 Windows 平台下的控制台窗口弹出，只有在 debug 模式下才会显示控制台窗口。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    yuhaku_lib::run()
}
