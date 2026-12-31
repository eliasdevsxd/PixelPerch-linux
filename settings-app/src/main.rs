//! Native GTK4 + libadwaita Preferences app for PixelPerch.

mod config;

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use gtk4::{Adjustment, Align, Box as GtkBox, Button, ColorDialog, ColorDialogButton, Orientation, Scale, StringList};
use libadwaita as adw;
use libadwaita::prelude::*;

use config::{ALL_TABS, BUILTIN_AIS, ClockDate, Config, CustomAi, Idle, OpenOn, Rgba, Shape, Theme};

fn main() {
    let app = adw::Application::builder()
        .application_id("com.pixelperch.settings")
        .build();

    app.connect_activate(build_ui);
    app.run();
}

fn build_ui(app: &adw::Application) {
    let cfg = Rc::new(RefCell::new(Config::load()));
    let win = adw::PreferencesWindow::builder()
        .application(app)
        .title("PixelPerch Settings")
        .default_width(620)
        .default_height(660)
        .build();

    win.add(&build_appearance_page(&cfg));
    win.add(&build_behaviour_page(&cfg));
    win.add(&build_tabs_ai_page(&cfg));

    win.present();
}

fn build_appearance_page(cfg: &Rc<RefCell<Config>>) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::builder()
        .title("Appearance")
        .icon_name("preferences-desktop-theme-symbolic")
        .build();

    let theme_group = adw::PreferencesGroup::builder()
        .title("Theme & Colours")
        .description("Changes save to config.toml and apply live to the island.")
        .build();

    // Theme preset dropdown
    let mut preset_labels = vec!["Custom"];
    preset_labels.extend_from_slice(&Theme::PRESET_NAMES);
    let preset_model = StringList::new(&preset_labels);
    let preset_row = adw::ComboRow::builder()
        .title("Theme Preset")
        .model(&preset_model)
        .build();

    let current_preset_idx = {
        let c = cfg.borrow();
        Theme::PRESET_NAMES
            .iter()
            .position(|name| {
                let p = Theme::preset(name);
                p.accent == c.theme.accent && p.text == c.theme.text && p.background.0 == c.theme.background.0
            })
            .map(|i| (i + 1) as u32)
            .unwrap_or(0)
    };
    preset_row.set_selected(current_preset_idx);

    let bg_btn = ColorDialogButton::new(Some(ColorDialog::new()));
    let accent_btn = ColorDialogButton::new(Some(ColorDialog::new()));
    let text_btn = ColorDialogButton::new(Some(ColorDialog::new()));
    {
        let c = cfg.borrow();
        bg_btn.set_rgba(&c.theme.background.to_gdk());
        accent_btn.set_rgba(&c.theme.accent.to_gdk());
        text_btn.set_rgba(&c.theme.text.to_gdk());
    }

    let opacity_scale = Scale::with_range(Orientation::Horizontal, 40.0, 100.0, 2.0);
    opacity_scale.set_width_request(180);
    opacity_scale.set_draw_value(true);
    opacity_scale.set_value((f64::from(cfg.borrow().theme.background.3) / 255.0) * 100.0);

    let syncing = Rc::new(RefCell::new(false));

    {
        let cfg = Rc::clone(cfg);
        let bg_btn = bg_btn.clone();
        let accent_btn = accent_btn.clone();
        let text_btn = text_btn.clone();
        let opacity_scale = opacity_scale.clone();
        let syncing = Rc::clone(&syncing);
        preset_row.connect_selected_notify(move |row| {
            let idx = row.selected() as usize;
            if idx == 0 {
                return;
            }
            if let Some(name) = Theme::PRESET_NAMES.get(idx - 1) {
                let preset = Theme::preset(name);
                *syncing.borrow_mut() = true;
                bg_btn.set_rgba(&preset.background.to_gdk());
                accent_btn.set_rgba(&preset.accent.to_gdk());
                text_btn.set_rgba(&preset.text.to_gdk());
                opacity_scale.set_value((f64::from(preset.background.3) / 255.0) * 100.0);
                *syncing.borrow_mut() = false;

                let mut c = cfg.borrow_mut();
                c.theme = preset;
                c.save();
            }
        });
    }

    {
        let cfg = Rc::clone(cfg);
        let syncing = Rc::clone(&syncing);
        let opacity_scale = opacity_scale.clone();
        bg_btn.connect_rgba_notify(move |btn| {
            if *syncing.borrow() {
                return;
            }
            let rgba = Rgba::from_gdk(btn.rgba());
            opacity_scale.set_value((f64::from(rgba.3) / 255.0) * 100.0);
            let mut c = cfg.borrow_mut();
            c.theme.background = rgba;
            c.save();
        });
    }
    {
        let cfg = Rc::clone(cfg);
        let syncing = Rc::clone(&syncing);
        accent_btn.connect_rgba_notify(move |btn| {
            if *syncing.borrow() {
                return;
            }
            let mut c = cfg.borrow_mut();
            c.theme.accent = Rgba::from_gdk(btn.rgba());
            c.save();
        });
    }
    {
        let cfg = Rc::clone(cfg);
        let syncing = Rc::clone(&syncing);
        text_btn.connect_rgba_notify(move |btn| {
            if *syncing.borrow() {
                return;
            }
            let mut c = cfg.borrow_mut();
            c.theme.text = Rgba::from_gdk(btn.rgba());
            c.save();
        });
    }
    {
        let cfg = Rc::clone(cfg);
        let syncing = Rc::clone(&syncing);
        let bg_btn = bg_btn.clone();
        opacity_scale.connect_value_changed(move |sc| {
            if *syncing.borrow() {
                return;
            }
            let alpha = ((sc.value() / 100.0) * 255.0).round().clamp(0.0, 255.0) as u8;
            let mut c = cfg.borrow_mut();
            c.theme.background.3 = alpha;
            *syncing.borrow_mut() = true;
            bg_btn.set_rgba(&c.theme.background.to_gdk());
            *syncing.borrow_mut() = false;
            c.save();
        });
    }

    let bg_row = adw::ActionRow::builder().title("Background Colour").build();
    bg_row.add_suffix(&bg_btn);
    let accent_row = adw::ActionRow::builder().title("Accent Colour").build();
    accent_row.add_suffix(&accent_btn);
    let text_row = adw::ActionRow::builder().title("Text Colour").build();
    text_row.add_suffix(&text_btn);
    let op_row = adw::ActionRow::builder()
        .title("Background Opacity")
        .subtitle("Transparency of the pill and expanded card")
        .build();
    op_row.add_suffix(&opacity_scale);

    theme_group.add(&preset_row);
    theme_group.add(&bg_row);
    theme_group.add(&accent_row);
    theme_group.add(&text_row);
    theme_group.add(&op_row);

    // Geometry group
    let geom_group = adw::PreferencesGroup::builder()
        .title("Shape & Size")
        .build();

    let shape_row = adw::ComboRow::builder()
        .title("Notch Shape")
        .model(&StringList::new(&["Hanging (with shoulders)", "Floating pill"]))
        .selected(match cfg.borrow().island.shape {
            Shape::Hanging => 0,
            Shape::Floating => 1,
        })
        .build();
    {
        let cfg = Rc::clone(cfg);
        shape_row.connect_selected_notify(move |r| {
            let mut c = cfg.borrow_mut();
            c.island.shape = if r.selected() == 0 {
                Shape::Hanging
            } else {
                Shape::Floating
            };
            c.save();
        });
    }

    let exp_w = spin_row("Expanded Width", 420.0, 820.0, 10.0, f64::from(cfg.borrow().island.expanded_w));
    {
        let cfg = Rc::clone(cfg);
        exp_w.connect_value_notify(move |r| {
            let mut c = cfg.borrow_mut();
            c.island.expanded_w = r.value() as f32;
            c.save();
        });
    }

    let exp_h = spin_row("Expanded Height", 200.0, 420.0, 8.0, f64::from(cfg.borrow().island.expanded_h));
    {
        let cfg = Rc::clone(cfg);
        exp_h.connect_value_notify(move |r| {
            let mut c = cfg.borrow_mut();
            c.island.expanded_h = r.value() as f32;
            c.save();
        });
    }

    let col_w = spin_row("Closed Pill Width", 120.0, 320.0, 8.0, f64::from(cfg.borrow().island.collapsed_w));
    {
        let cfg = Rc::clone(cfg);
        col_w.connect_value_notify(move |r| {
            let mut c = cfg.borrow_mut();
            c.island.collapsed_w = r.value() as f32;
            c.save();
        });
    }

    geom_group.add(&shape_row);
    geom_group.add(&exp_w);
    geom_group.add(&exp_h);
    geom_group.add(&col_w);

    page.add(&theme_group);
    page.add(&geom_group);
    page
}

fn build_behaviour_page(cfg: &Rc<RefCell<Config>>) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::builder()
        .title("Behaviour")
        .icon_name("preferences-system-symbolic")
        .build();

    let inter_group = adw::PreferencesGroup::builder()
        .title("Interaction")
        .build();

    let open_row = adw::ComboRow::builder()
        .title("Open Island On")
        .subtitle("Click avoids opening accidentally over browser tabs")
        .model(&StringList::new(&["Click", "Hover"]))
        .selected(match cfg.borrow().island.open_on {
            OpenOn::Click => 0,
            OpenOn::Hover => 1,
        })
        .build();
    {
        let cfg = Rc::clone(cfg);
        open_row.connect_selected_notify(move |r| {
            let mut c = cfg.borrow_mut();
            c.island.open_on = if r.selected() == 0 {
                OpenOn::Click
            } else {
                OpenOn::Hover
            };
            c.save();
        });
    }

    let idle_row = adw::ComboRow::builder()
        .title("Closed Idle Style")
        .model(&StringList::new(&["Clock", "Thin Line", "Empty Pill", "Hidden"]))
        .selected(match cfg.borrow().island.idle {
            Idle::Clock => 0,
            Idle::Line => 1,
            Idle::Pill => 2,
            Idle::Hidden => 3,
        })
        .build();
    {
        let cfg = Rc::clone(cfg);
        idle_row.connect_selected_notify(move |r| {
            let mut c = cfg.borrow_mut();
            c.island.idle = match r.selected() {
                1 => Idle::Line,
                2 => Idle::Pill,
                3 => Idle::Hidden,
                _ => Idle::Clock,
            };
            c.save();
        });
    }

    let date_row = adw::ComboRow::builder()
        .title("Clock Date Format")
        .model(&StringList::new(&["Time Only", "Weekday", "Day + Date"]))
        .selected(match cfg.borrow().island.clock_date {
            ClockDate::None => 0,
            ClockDate::Weekday => 1,
            ClockDate::Day => 2,
        })
        .build();
    {
        let cfg = Rc::clone(cfg);
        date_row.connect_selected_notify(move |r| {
            let mut c = cfg.borrow_mut();
            c.island.clock_date = match r.selected() {
                0 => ClockDate::None,
                1 => ClockDate::Weekday,
                _ => ClockDate::Day,
            };
            c.save();
        });
    }

    let fs_row = adw::SwitchRow::builder()
        .title("Dodge Fullscreen Windows")
        .subtitle("Shrink to a thin top line when an app is fullscreen (Niri IPC)")
        .active(cfg.borrow().island.hide_in_fullscreen)
        .build();
    {
        let cfg = Rc::clone(cfg);
        fs_row.connect_active_notify(move |r| {
            let mut c = cfg.borrow_mut();
            c.island.hide_in_fullscreen = r.is_active();
            c.save();
        });
    }

    inter_group.add(&open_row);
    inter_group.add(&idle_row);
    inter_group.add(&date_row);
    inter_group.add(&fs_row);

    let anim_group = adw::PreferencesGroup::builder()
        .title("Animation & Timing")
        .build();

    let pace_idx = {
        let p = cfg.borrow().island.pace;
        if p < 0.85 {
            0
        } else if p > 1.15 {
            2
        } else {
            1
        }
    };
    let pace_row = adw::ComboRow::builder()
        .title("Spring Speed")
        .model(&StringList::new(&["Fast (0.7×)", "Normal (1.0×)", "Smooth (1.35×)"]))
        .selected(pace_idx)
        .build();
    {
        let cfg = Rc::clone(cfg);
        pace_row.connect_selected_notify(move |r| {
            let mut c = cfg.borrow_mut();
            c.island.pace = match r.selected() {
                0 => 0.7,
                2 => 1.35,
                _ => 1.0,
            };
            c.save();
        });
    }

    let collapse_ms = spin_row(
        "Auto-collapse Delay (ms)",
        100.0,
        2000.0,
        50.0,
        cfg.borrow().island.collapse_delay_ms as f64,
    );
    {
        let cfg = Rc::clone(cfg);
        collapse_ms.connect_value_notify(move |r| {
            let mut c = cfg.borrow_mut();
            c.island.collapse_delay_ms = r.value() as u64;
            c.save();
        });
    }

    anim_group.add(&pace_row);
    anim_group.add(&collapse_ms);

    page.add(&inter_group);
    page.add(&anim_group);
    page
}

fn build_tabs_ai_page(cfg: &Rc<RefCell<Config>>) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::builder()
        .title("Tabs & AI")
        .icon_name("applications-internet-symbolic")
        .build();

    // Tabs group
    let tabs_group = adw::PreferencesGroup::builder()
        .title("Visible Island Tabs")
        .description("At least one tab stays active.")
        .build();

    for (id, title) in ALL_TABS {
        let active = cfg
            .borrow()
            .island
            .tabs
            .iter()
            .any(|t| t.eq_ignore_ascii_case(id));
        let row = adw::SwitchRow::builder()
            .title(title)
            .active(active)
            .build();
        let cfg = Rc::clone(cfg);
        row.connect_active_notify(move |r| {
            let mut c = cfg.borrow_mut();
            let on = r.is_active();
            let pos = c.island.tabs.iter().position(|t| t.eq_ignore_ascii_case(id));
            if on && pos.is_none() {
                c.island.tabs.push(id.to_string());
                c.save();
            } else if !on {
                if c.island.tabs.len() <= 1 {
                    r.set_active(true);
                    return;
                }
                if let Some(idx) = pos {
                    c.island.tabs.remove(idx);
                    c.save();
                }
            }
        });
        tabs_group.add(&row);
    }

    // Custom AI links group
    let custom_group = adw::PreferencesGroup::builder()
        .title("Custom AI / Web Apps")
        .description("Add your own assistants (Open WebUI, T3 Chat, local LLM, etc.).")
        .build();

    let name_entry = adw::EntryRow::builder().title("Display Name").build();
    let url_entry = adw::EntryRow::builder().title("URL (https://...)").build();
    let add_btn = Button::builder()
        .label("Add Assistant")
        .css_classes(["suggested-action", "pill"])
        .halign(Align::End)
        .margin_top(6)
        .margin_bottom(6)
        .build();

    let custom_list = GtkBox::new(Orientation::Vertical, 6);
    rebuild_custom_list(&custom_list, cfg);

    {
        let cfg = Rc::clone(cfg);
        let name_entry = name_entry.clone();
        let url_entry = url_entry.clone();
        let custom_list = custom_list.clone();
        add_btn.connect_clicked(move |_| {
            let name = name_entry.text().trim().to_string();
            let mut url = url_entry.text().trim().to_string();
            if name.is_empty() || url.is_empty() {
                return;
            }
            if !url.starts_with("http://") && !url.starts_with("https://") {
                url = format!("https://{url}");
            }
            {
                let mut c = cfg.borrow_mut();
                c.ai.custom.push(CustomAi { name, url });
                c.save();
            }
            name_entry.set_text("");
            url_entry.set_text("");
            rebuild_custom_list(&custom_list, &cfg);
        });
    }

    custom_group.add(&name_entry);
    custom_group.add(&url_entry);
    custom_group.add(&add_btn);
    custom_group.add(&custom_list);

    // Built-in AIs group
    let builtin_group = adw::PreferencesGroup::builder()
        .title("Built-in AI Assistants")
        .description("Choose which assistants appear in the AI tab.")
        .build();

    for (id, name) in BUILTIN_AIS {
        let shown = !cfg
            .borrow()
            .ai
            .hidden
            .iter()
            .any(|h| h.eq_ignore_ascii_case(id));
        let row = adw::SwitchRow::builder().title(name).active(shown).build();
        let cfg = Rc::clone(cfg);
        row.connect_active_notify(move |r| {
            let mut c = cfg.borrow_mut();
            let want_shown = r.is_active();
            let pos = c.ai.hidden.iter().position(|h| h.eq_ignore_ascii_case(id));
            if want_shown {
                if let Some(idx) = pos {
                    c.ai.hidden.remove(idx);
                }
            } else if pos.is_none() {
                c.ai.hidden.push(id.to_string());
            }
            c.save();
        });
        builtin_group.add(&row);
    }

    page.add(&tabs_group);
    page.add(&custom_group);
    page.add(&builtin_group);
    page
}

fn rebuild_custom_list(container: &GtkBox, cfg: &Rc<RefCell<Config>>) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
    let items = cfg.borrow().ai.custom.clone();
    for (idx, item) in items.into_iter().enumerate() {
        let row = adw::ActionRow::builder()
            .title(&item.name)
            .subtitle(&item.url)
            .build();
        let del = Button::builder()
            .icon_name("user-trash-symbolic")
            .valign(Align::Center)
            .css_classes(["flat"])
            .build();
        let cfg_cl = Rc::clone(cfg);
        let cont_cl = container.clone();
        del.connect_clicked(move |_| {
            {
                let mut c = cfg_cl.borrow_mut();
                if idx < c.ai.custom.len() {
                    c.ai.custom.remove(idx);
                    c.save();
                }
            }
            rebuild_custom_list(&cont_cl, &cfg_cl);
        });
        row.add_suffix(&del);
        container.append(&row);
    }
}

fn spin_row(title: &str, min: f64, max: f64, step: f64, val: f64) -> adw::SpinRow {
    let adj = Adjustment::new(val, min, max, step, step * 2.0, 0.0);
    adw::SpinRow::builder()
        .title(title)
        .adjustment(&adj)
        .digits(0)
        .build()
}
