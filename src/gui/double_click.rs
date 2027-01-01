// Copyright (c) 2027 Bolle - https://github.com/Bolle1987

use eframe::egui::{Context, Event, Id, PointerButton, Response};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;

pub(crate) fn follow_windows(ctx: &Context) {
    let delay = f64::from(unsafe { GetDoubleClickTime() }) / 1000.0;
    if ctx.options(|o| o.input_options.max_double_click_delay) != delay {
        ctx.options_mut(|o| o.input_options.max_double_click_delay = delay);
    }
    let (clicked, double, triple, releases) = ctx.input(|i| {
        let p = &i.pointer;
        let releases = i.events.iter().filter(|e| matches!(e, Event::PointerButton { button: PointerButton::Primary, pressed: false, .. })).count();
        (p.primary_clicked(), p.button_double_clicked(PointerButton::Primary), p.button_triple_clicked(PointerButton::Primary), releases)
    });
    if clicked {
        ctx.data_mut(|d| {
            let (clicks, pair_done) = d.get_temp_mut_or_default::<(usize, bool)>(clicks_id());
            let before = *clicks;
            *clicks = if triple { before + releases } else if double { 2 } else { 1 };
            *pair_done = *clicks / 2 > before / 2;
        });
    }
}

pub(crate) fn double_clicked(r: &Response) -> bool {
    r.double_clicked() || r.triple_clicked() && r.ctx.data(|d| d.get_temp::<(usize, bool)>(clicks_id())).is_some_and(|(_, pair_done)| pair_done)
}

fn clicks_id() -> Id {
    Id::unique("double-click-count")
}
