// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

#![windows_subsystem = "windows"]

fn message(text: &str, flags: u32) -> i32 {
    use windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW;
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    unsafe { MessageBoxW(std::ptr::null_mut(), wide(text).as_ptr(), wide("brename").as_ptr(), flags) }
}

fn ask_take_over(text: &str) -> std::io::Result<bool> {
    use brename::lang::t;
    use windows_sys::Win32::UI::Controls::{TaskDialogIndirect, TASKDIALOGCONFIG, TASKDIALOG_BUTTON, TDF_ALLOW_DIALOG_CANCELLATION};
    const TAKE: i32 = 100;
    const SKIP: i32 = 101;
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (title, text) = (wide("brename"), wide(text));
    let (take, skip) = (wide(t("Übernehmen", "Import")), wide(t("Ohne Übernahme starten", "Start without importing")));
    let buttons = [TASKDIALOG_BUTTON { nButtonID: TAKE, pszButtonText: take.as_ptr() }, TASKDIALOG_BUTTON { nButtonID: SKIP, pszButtonText: skip.as_ptr() }];
    // SAFETY: an all-zero TASKDIALOGCONFIG is valid; the strings and buttons outlive the call.
    let mut config: TASKDIALOGCONFIG = unsafe { std::mem::zeroed() };
    config.cbSize = std::mem::size_of::<TASKDIALOGCONFIG>() as u32;
    config.dwFlags = TDF_ALLOW_DIALOG_CANCELLATION;
    config.pszWindowTitle = title.as_ptr();
    config.pszContent = text.as_ptr();
    config.cButtons = buttons.len() as u32;
    config.pButtons = buttons.as_ptr();
    config.nDefaultButton = TAKE;
    // In dialog units: wide enough for the longest German line without a break.
    config.cxWidth = 210;
    let mut chosen = 0;
    let hr = unsafe { TaskDialogIndirect(&config, &mut chosen, std::ptr::null_mut(), std::ptr::null_mut()) };
    if hr < 0 { return Err(std::io::Error::from_raw_os_error(hr)); }
    Ok(chosen == TAKE)
}

/// Runs before the window, so nothing is written to the new data folder first.
fn take_over() -> bool {
    use brename::backup;
    use brename::lang::t;
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONWARNING, MB_OK};
    let Some(program) = backup::take_over_pending() else { return true };
    let own = std::fs::read(program.join(brename::config::CONFIG_FILE)).ok().and_then(|b| brename::config::Config::parse(&b));
    brename::lang::apply(&own.unwrap_or_else(brename::config::Config::load).language);
    let ask = || {
        let question = brename::tf!(
            "brename ist jetzt installiert.\n\nEinstellungen, Sicherungen und Protokolle übernehmen von\n{}\nnach\n{}\n\nVorhandene werden gesichert und ersetzt.",
            "brename is installed now.\n\nImport settings, backups and logs from\n{}\nto\n{}\n\nExisting ones will be backed up and replaced.",
            program.display(),
            brename::config::home().display()
        );
        ask_take_over(&question)
    };
    let Err(failed) = brename::takeover::run(backup::has_portable_data(&program), ask, backup::take_over) else { return true };
    brename::installer_window::on_close(|| std::process::exit(1));
    message(&failed.message("brename", &brename::failure::lines(&failed.error), t), MB_OK | MB_ICONWARNING);
    false
}

fn main() {
    brename::installer_window::start();
    if !take_over() { std::process::exit(1); }
    brename::gui::run();
}
