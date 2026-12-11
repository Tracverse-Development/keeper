//! Settings Keeper couldn't read are kept aside, never overwritten (FIX-0092).
/// The name a settings file that couldn't be read is kept under, beside the new one.
pub const SET_ASIDE_PREFIX: &str = "settings.json.bad-";

/// How long Settings' health list mentions a set-aside file before it is old news.
pub const TOLD_FOR_DAYS: i64 = 7;

/// Move the file aside under the local time it happened, never onto an earlier one (a second in
/// the same second gets `-2`, `-3`); if it can't be moved, a copy is kept instead, so the save
/// that follows can't take the only one.
pub(super) fn set_aside(path: &std::path::Path, why: &str) {
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let free = (1..).map(|n| if n == 1 { stamp.clone() } else { format!("{stamp}-{n}") }).map(|s| path.with_file_name(format!("{SET_ASIDE_PREFIX}{s}"))).find(|p| !p.exists()).expect("an unused name");
    let kept = std::fs::rename(path, &free).or_else(|_| std::fs::copy(path, &free).map(|_| ()));
    match kept {
        Ok(()) => crate::kernel::log::error("settings", &format!("settings could not be read ({why}); kept aside as {}, starting fresh", free.display())),
        Err(e) => crate::kernel::log::error("settings", &format!("settings could not be read ({why}) nor kept aside ({e})")),
    }
}

/// The settings files kept aside because they couldn't be read, newest first (file names only).
pub fn set_aside_files() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(crate::kernel::paths::app_home()).into_iter().flatten().flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.starts_with(SET_ASIDE_PREFIX))
        .collect();
    names.sort_unstable_by(|a, b| b.cmp(a));
    names
}

