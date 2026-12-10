//! Settings tab — edits `config.toml`.

use gtk::prelude::*;

use std::process::Command;

use ps_daemon::Config;

use crate::state::parse_layouts;
use crate::ui;

/// systemd user unit written by the Status tab.
const SERVICE_UNIT: &str = "power_switcher.service";

fn service_state() -> String {
    Command::new("systemctl")
        .args(["--user", "is-enabled", SERVICE_UNIT])
        .output()
        .map(|out| {
            let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if stdout.is_empty() {
                String::from_utf8_lossy(&out.stderr).trim().to_string()
            } else {
                stdout
            }
        })
        .unwrap_or_else(|err| format!("systemctl unavailable: {err}"))
}

fn autostart_enabled() -> bool {
    matches!(service_state().as_str(), "enabled" | "enabled-runtime")
}

fn toggle_autostart() -> Result<(), String> {
    let args: &[&str] = if autostart_enabled() {
        &["--user", "disable", SERVICE_UNIT]
    } else {
        &["--user", "enable", "--now", SERVICE_UNIT]
    };
    let out = Command::new("systemctl")
        .args(args)
        .output()
        .map_err(|err| err.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if stderr.is_empty() {
            format!("systemctl exited with {}", out.status)
        } else {
            stderr
        })
    }
}

fn refresh_autostart(button: &gtk::Button, status: &gtk::Label) {
    let state = service_state();
    let enabled = matches!(state.as_str(), "enabled" | "enabled-runtime");
    button.set_label(if enabled {
        "Отключить автозапуск"
    } else {
        "Включить автозапуск"
    });
    button.set_sensitive(state != "not-found");
    let text = match state.as_str() {
        "enabled" | "enabled-runtime" => "Автозапуск при входе включён.".to_string(),
        "disabled" => "Автозапуск при входе отключён.".to_string(),
        "not-found" => {
            "Служба не установлена. Откройте «Состояние» → «Установить службу».".to_string()
        }
        other => format!("Состояние: {other}"),
    };
    status.set_text(&text);
}

pub struct SettingsTab {
    pub root: gtk::ScrolledWindow,
    layouts: gtk::Entry,
    default_layout: gtk::Entry,
    threshold: gtk::SpinButton,
    min_word_len: gtk::SpinButton,
    auto_detect: gtk::Switch,
    developer_mode: gtk::Switch,

    trigger_space: gtk::Switch,
    trigger_enter: gtk::Switch,
    trigger_tab: gtk::Switch,
    trigger_punctuation: gtk::Switch,
    snippet_space: gtk::Switch,
    snippet_enter: gtk::Switch,
    snippet_tab: gtk::Switch,

    arrows_cancel: gtk::Switch,
    live_fix_enabled: gtk::Switch,
    spell_check: gtk::Switch,
    lr_shift_pause: gtk::Switch,
    shift_tap_switch_layout: gtk::Switch,
    manual_only_last_word: gtk::Switch,
    self_learning: gtk::Switch,
    sound_enabled: gtk::Switch,
    debug_log: gtk::Switch,
    no_correct_after_switch: gtk::SpinButton,

    undo_words: gtk::SpinButton,
    undo_seconds: gtk::SpinButton,

    hotkey_convert: gtk::Entry,
    hotkey_selection: gtk::Entry,
}

fn switch(active: bool) -> gtk::Switch {
    let sw = gtk::Switch::builder().active(active).build();
    sw.set_halign(gtk::Align::Start);
    sw.set_valign(gtk::Align::Center);
    sw
}

fn spin(min: f64, max: f64, step: f64, digits: u32, value: f64) -> gtk::SpinButton {
    let spin = gtk::SpinButton::with_range(min, max, step);
    spin.set_digits(digits);
    spin.set_value(value);
    spin.set_halign(gtk::Align::Start);
    spin
}

impl SettingsTab {
    pub fn new(config: &Config) -> Self {
        let (root, content) = ui::page();

        // ── Layouts ─────────────────────────────────────────────────────
        content.append(&ui::section("Раскладки"));
        let grid = ui::form();
        let layouts = gtk::Entry::builder()
            .text(config.layouts.join(", "))
            .width_chars(30)
            .hexpand(true)
            .build();
        let default_layout = gtk::Entry::builder()
            .text(&config.default_layout)
            .width_chars(12)
            .build();
        ui::row(&grid, 0, "Раскладки через запятую", &layouts);
        ui::row(&grid, 1, "Раскладка по умолчанию", &default_layout);
        content.append(&grid);
        content.append(&ui::hint(
            "Для каждой раскладки нужен языковой профиль. Доступны en, ru, ua, de, fr, es, it, pl.",
        ));

        // ── Detection ───────────────────────────────────────────────────
        content.append(&ui::section("Распознавание"));
        let grid = ui::form();
        let threshold = spin(0.5, 10.0, 0.1, 1, config.threshold);
        let min_word_len = spin(1.0, 20.0, 1.0, 0, config.min_word_len as f64);
        let auto_detect = switch(config.auto_detect);
        let developer_mode = switch(config.developer_mode);
        ui::row(&grid, 0, "Порог распознавания", &threshold);
        ui::row(&grid, 1, "Минимальная длина слова", &min_word_len);
        ui::row(&grid, 2, "Автоопределение раскладки", &auto_detect);
        ui::row(
            &grid,
            3,
            "Режим разработчика (без автоисправления раскладки)",
            &developer_mode,
        );
        content.append(&grid);
        content.append(&ui::hint(
            "Lower thresholds convert more eagerly; a known word of the current language is only \
             converted with a much larger margin.",
        ));

        // ── Triggers ────────────────────────────────────────────────────
        content.append(&ui::section("Клавиши проверки"));
        let grid = ui::form();
        let trigger_space = switch(config.trigger_space);
        let trigger_enter = switch(config.trigger_enter);
        let trigger_tab = switch(config.trigger_tab);
        let trigger_punctuation = switch(config.trigger_punctuation);
        let snippet_space = switch(config.snippet_expand_space);
        let snippet_enter = switch(config.snippet_expand_enter);
        let snippet_tab = switch(config.snippet_expand_tab);
        ui::row(&grid, 0, "Проверять слово по пробелу", &trigger_space);
        ui::row(&grid, 1, "Проверять слово по Enter", &trigger_enter);
        ui::row(&grid, 2, "Проверять слово по Tab", &trigger_tab);
        ui::row(
            &grid,
            3,
            "Проверять слово по знакам препинания",
            &trigger_punctuation,
        );
        ui::row(
            &grid,
            4,
            "Разворачивать сниппеты по пробелу",
            &snippet_space,
        );
        ui::row(&grid, 5, "Разворачивать сниппеты по Enter", &snippet_enter);
        ui::row(&grid, 6, "Разворачивать сниппеты по Tab", &snippet_tab);
        content.append(&grid);

        // ── Behaviour ───────────────────────────────────────────────────
        content.append(&ui::section("Поведение"));
        let grid = ui::form();
        let arrows_cancel = switch(config.arrows_cancel);
        let live_fix_enabled = switch(config.live_fix_enabled);
        let spell_check = switch(config.spell_check);
        let lr_shift_pause = switch(config.lr_shift_pause);
        let shift_tap_switch_layout = switch(config.shift_tap_switch_layout);
        let manual_only_last_word = switch(config.manual_only_last_word);
        let self_learning = switch(config.self_learning);
        let sound_enabled = switch(config.sound_enabled);
        let no_correct_after_switch = spin(0.0, 10.0, 0.1, 1, config.no_correct_after_switch);
        ui::row(&grid, 0, "Стрелки отменяют распознавание", &arrows_cancel);
        ui::row(
            &grid,
            1,
            "Исправлять слово во время набора",
            &live_fix_enabled,
        );
        ui::row(&grid, 2, "Автоматически исправлять опечатки", &spell_check);
        ui::row(
            &grid,
            3,
            "Оба Shift приостанавливают автоопределение",
            &lr_shift_pause,
        );
        ui::row(
            &grid,
            4,
            "Одиночное нажатие Shift меняет раскладку (устаревший режим)",
            &shift_tap_switch_layout,
        );
        ui::row(
            &grid,
            5,
            "Горячая клавиша исправляет только последнее слово",
            &manual_only_last_word,
        );
        ui::row(
            &grid,
            6,
            "Запоминать слова после отмены и повторного ввода",
            &self_learning,
        );
        ui::row(&grid, 7, "Звуковое сопровождение", &sound_enabled);
        ui::row(
            &grid,
            8,
            "Пауза автоопределения после смены раскладки (с)",
            &no_correct_after_switch,
        );
        content.append(&grid);
        content.append(&ui::hint(
            "Автоисправление заменяет незнакомое слово, если находит один правдоподобный вариант. Слова из вкладки «Слова» защищены. Незнакомые слова запоминаются после трёх употреблений.",
        ));
        content.append(&ui::hint(
            "Если среда уже переключает раскладку по Super+Space, оставьте одиночный Shift выключенным.",
        ));

        // ── Undo ────────────────────────────────────────────────────────
        content.append(&ui::section("Отмена"));
        let grid = ui::form();
        let undo_words = spin(0.0, 50.0, 1.0, 0, config.undo_words as f64);
        let undo_seconds = spin(0.0, 60.0, 0.5, 1, config.undo_seconds);
        ui::row(&grid, 0, "Слов для отмены (0 — одно слово)", &undo_words);
        ui::row(&grid, 1, "Время на отмену (с)", &undo_seconds);
        content.append(&grid);

        // ── Hotkeys ─────────────────────────────────────────────────────
        content.append(&ui::section("Горячие клавиши"));
        let grid = ui::form();
        let hotkey_convert = gtk::Entry::builder()
            .text(&config.hotkey_convert)
            .width_chars(20)
            .build();
        let hotkey_selection = gtk::Entry::builder()
            .text(&config.hotkey_selection)
            .width_chars(20)
            .build();
        ui::row(&grid, 0, "Исправить раскладку вручную", &hotkey_convert);
        ui::row(
            &grid,
            1,
            "Исправить раскладку выделенного текста",
            &hotkey_selection,
        );
        content.append(&grid);
        content.append(&ui::hint(
            "Для исправления вручную используйте ctrl+alt+z, pause, break или двойное нажатие Shift. Значение off отключает назначаемую комбинацию. Исправление выделения через alt+shift пока недоступно в Wayland.",
        ));
        content.append(&ui::hint(
            "При сохранении config.toml комментарии удаляются. Перезапустите службу на вкладке «Состояние». Если список раскладок изменился, при перезапуске обновятся языковые профили.",
        ));

        // ── System ──────────────────────────────────────────────────────
        content.append(&ui::section("Система"));
        let autostart_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let autostart = gtk::Button::new();
        let autostart_status = gtk::Label::new(None);
        autostart_status.set_xalign(0.0);
        autostart_status.set_wrap(true);
        autostart_status.set_opacity(0.75);
        autostart_row.append(&autostart);
        autostart_row.append(&autostart_status);
        content.append(&autostart_row);
        refresh_autostart(&autostart, &autostart_status);
        {
            let button = autostart.clone();
            let status = autostart_status.clone();
            autostart.connect_clicked(move |_| match toggle_autostart() {
                Ok(()) => refresh_autostart(&button, &status),
                Err(err) => status.set_text(&format!("Ошибка: {err}")),
            });
        }
        content.append(&ui::hint(
            "Автозапуск управляется пользовательской службой power_switcher.service. Включение сразу запускает службу. После отключения автозапуска службу можно остановить через меню в трее.",
        ));

        content.append(&ui::section("Диагностика"));
        let debug_grid = ui::form();
        let debug_log = switch(config.debug_log);
        ui::row(&debug_grid, 0, "Отладочный журнал", &debug_log);
        content.append(&debug_grid);
        content.append(&ui::hint(
            "Включите отладочный журнал, перезапустите службу и воспроизведите проблему. Затем откройте «Состояние» → «Сообщить о проблеме». Набранные слова в журнал не записываются.",
        ));

        Self {
            root,
            layouts,
            default_layout,
            threshold,
            min_word_len,
            auto_detect,
            developer_mode,
            trigger_space,
            trigger_enter,
            trigger_tab,
            trigger_punctuation,
            snippet_space,
            snippet_enter,
            snippet_tab,
            arrows_cancel,
            live_fix_enabled,
            spell_check,
            lr_shift_pause,
            shift_tap_switch_layout,
            manual_only_last_word,
            self_learning,
            sound_enabled,
            debug_log,
            no_correct_after_switch,
            undo_words,
            undo_seconds,
            hotkey_convert,
            hotkey_selection,
        }
    }

    /// Copy the widget values into `config`, validating user input.
    pub fn apply(&self, config: &mut Config) -> Result<(), String> {
        let layouts = parse_layouts(&self.layouts.text())?;
        let default_layout = self.default_layout.text().trim().to_lowercase();
        if default_layout.is_empty() {
            return Err("Укажите раскладку по умолчанию.".to_string());
        }
        if !layouts.contains(&default_layout) {
            return Err(format!(
                "Раскладка по умолчанию «{default_layout}» отсутствует в списке ({}).",
                layouts.join(", ")
            ));
        }

        config.layouts = layouts;
        config.default_layout = default_layout;
        config.threshold = self.threshold.value();
        config.min_word_len = self.min_word_len.value() as usize;
        config.auto_detect = self.auto_detect.is_active();
        config.developer_mode = self.developer_mode.is_active();

        config.trigger_space = self.trigger_space.is_active();
        config.trigger_enter = self.trigger_enter.is_active();
        config.trigger_tab = self.trigger_tab.is_active();
        config.trigger_punctuation = self.trigger_punctuation.is_active();
        config.snippet_expand_space = self.snippet_space.is_active();
        config.snippet_expand_enter = self.snippet_enter.is_active();
        config.snippet_expand_tab = self.snippet_tab.is_active();

        config.arrows_cancel = self.arrows_cancel.is_active();
        config.live_fix_enabled = self.live_fix_enabled.is_active();
        config.spell_check = self.spell_check.is_active();
        config.lr_shift_pause = self.lr_shift_pause.is_active();
        config.shift_tap_switch_layout = self.shift_tap_switch_layout.is_active();
        config.manual_only_last_word = self.manual_only_last_word.is_active();
        config.self_learning = self.self_learning.is_active();
        config.sound_enabled = self.sound_enabled.is_active();
        config.debug_log = self.debug_log.is_active();
        config.no_correct_after_switch = self.no_correct_after_switch.value();

        config.undo_words = self.undo_words.value() as usize;
        config.undo_seconds = self.undo_seconds.value();

        config.hotkey_convert = self.hotkey_convert.text().trim().to_string();
        config.hotkey_selection = self.hotkey_selection.text().trim().to_string();
        Ok(())
    }
}
