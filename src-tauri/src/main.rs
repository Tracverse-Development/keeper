// Prevents an extra console window on Windows in release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Claude Code calls this program back as the look hook (allow or deny one tool call).
    if std::env::args().nth(1).as_deref() == Some("--look-guard") {
        return keeper_lib::look_guard_hook();
    }
    // ...and as the change hook (only the change the person approved may reach a service).
    if std::env::args().nth(1).as_deref() == Some("--change-guard") {
        return keeper_lib::change_guard_hook();
    }
    // ...and as the plan hook (a step outside the plan the person approved is refused before it runs).
    if std::env::args().nth(1).as_deref() == Some("--plan-guard") {
        return keeper_lib::plan_guard_hook();
    }
    // ...and as the keep hook (an acting engine keeps off Keeper's own places and wrecking commands).
    if std::env::args().nth(1).as_deref() == Some("--keep-guard") {
        return keeper_lib::keep_guard_hook();
    }
    keeper_lib::run();
}
