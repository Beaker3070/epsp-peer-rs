use super::*;

pub(crate) fn toggle(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(egui::vec2(40.0, 20.0), egui::Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let p = ui.painter_at(rect);
    if *on {
        p.rect_filled(rect, 10.0, pal().accent);
        p.circle_filled(egui::pos2(rect.right() - 10.0, rect.center().y), 7.0, WHITE);
    } else {
        p.rect_stroke(rect.shrink(1.0), 9.0, egui::Stroke::new(1.5_f32, pal().dim));
        p.circle_filled(
            egui::pos2(rect.left() + 10.0, rect.center().y),
            6.0,
            pal().text,
        );
    }
    resp
}
/// トグル + 「オン/オフ」表示 (本家 ToggleSwitch の右側ラベル)
pub(crate) fn toggle_onoff(ui: &mut egui::Ui, on: &mut bool) {
    ui.horizontal(|ui| {
        toggle(ui, on);
        ui.label(rich(if *on { "オン" } else { "オフ" }, 14.0));
    });
}
/// 設定項目: ラベルが上、トグル+オン/オフが下 (本家 Setting.xaml の並び)
pub(crate) fn toggle_row(ui: &mut egui::Ui, label: &str, on: &mut bool) {
    ui.label(rich(label, 14.0));
    toggle_onoff(ui, on);
    ui.add_space(4.0);
}
// ナビアイコンを線画で描く (情報=ⓘ, 設定=歯車, 接続=地球)

impl App {
    pub(crate) fn settings_page(&mut self, ui: &mut egui::Ui) {
        let rect = ui.max_rect();
        ui.painter().rect_filled(rect, 0.0, pal().bg);
        // 左180pxナビ
        let nav = egui::Rect::from_min_size(rect.min, egui::vec2(180.0, rect.height()));
        // 本家 NavigationView 左ペイン: ライト #E6E6E6 / ダーク #1F1F1F
        ui.painter_at(nav).rect_filled(nav, 0.0, pal().settings_nav);
        let mut nav_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(nav)
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
        );
        nav_ui.add_space(12.0);
        nav_ui.horizontal(|ui| {
            ui.add_space(12.0);
            ui.label(rich("設定", 20.0));
        });
        nav_ui.add_space(8.0);
        for (section, label) in [
            (SettingSection::Boot, "起動"),
            (SettingSection::Connection, "接続"),
            (SettingSection::Shake, "「揺れた！」"),
            (SettingSection::Notification, "表示・通知"),
        ] {
            let (r, resp) =
                nav_ui.allocate_exact_size(egui::vec2(180.0, 40.0), egui::Sense::click());
            let p = nav_ui.painter_at(r);
            if self.setting_section == section {
                p.rect_filled(r, 0.0, pal().settings_select);
                p.rect_filled(
                    egui::Rect::from_min_size(
                        egui::pos2(r.left(), r.top() + 8.0),
                        egui::vec2(3.0, 24.0),
                    ),
                    0.0,
                    pal().accent,
                );
            }
            // 本家アイコン (SetLockScreen/地球/人/吹き出し) の線画代替
            let icon_kind = match section {
                SettingSection::Boot => 3,
                SettingSection::Connection => 2,
                SettingSection::Shake => 4,
                SettingSection::Notification => 5,
            };
            draw_nav_icon(
                &p,
                egui::pos2(r.left() + 24.0, r.center().y),
                icon_kind,
                pal().text,
            );
            p.text(
                egui::pos2(r.left() + 44.0, r.center().y),
                egui::Align2::LEFT_CENTER,
                label,
                font(14.0),
                pal().text,
            );
            if resp.clicked() {
                self.setting_section = section;
            }
        }
        // 右セクション
        let body = egui::Rect::from_min_max(egui::pos2(rect.left() + 180.0, rect.top()), rect.max);
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(body.shrink2(egui::vec2(16.0, 16.0)))
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
        );
        // 設定本文は通知表など最大640px幅で設計している。ウィンドウが
        // 狭いときは本文を押し潰して隠すのではなく、640px幅を保って
        // 横スクロールできるようにする。
        egui::ScrollArea::both()
            .id_salt("settings")
            .auto_shrink([false, false])
            .show(&mut child, |ui| {
                ui.set_min_width(640.0);
                match self.setting_section {
                    SettingSection::Boot => self.settings_boot(ui),
                    SettingSection::Connection => self.settings_connection(ui),
                    SettingSection::Shake => self.settings_shake(ui),
                    SettingSection::Notification => self.settings_notification(ui),
                }
                ui.add_space(16.0);
                if ui
                    .button(rich(
                        "保存 (地域・ポートは再起動後に反映。以下はRust版追加項目)",
                        13.0,
                    ))
                    .clicked()
                {
                    self.settings.notify_earthquake = self.notify.enabled[0];
                    self.settings.notify_userquake = self.notify.enabled[1];
                    self.settings.notify_tsunami = self.notify.enabled[2];
                    self.settings.notify_eew = self.notify.enabled[3];
                    match self.settings.save() {
                        Ok(()) => self
                            .log
                            .push(format!("設定を保存: {}", Settings::path().display())),
                        Err(e) => self.log.push(format!("設定保存失敗: {}", e)),
                    }
                }
                ui.label(
                    egui::RichText::new(format!("設定ファイル: {}", Settings::path().display()))
                        .size(12.0)
                        .color(pal().dim),
                );
            });
    }
    pub(crate) fn settings_boot(&mut self, ui: &mut egui::Ui) {
        ui.label(rich("起動", 20.0));
        ui.add_space(12.0);
        // 本家「Windows 起動時に P2P地震情報を開始する」のLinux読み替え
        toggle_row(
            ui,
            "ログイン時に P2P地震情報を開始する",
            &mut self.settings.boot_at_startup,
        );
        ui.label(egui::RichText::new(
            "（本家「Windows 起動時に P2P地震情報を開始する」の読み替え。autostart 登録は未実装）")
            .size(12.0).color(pal().dim));
        toggle_row(
            ui,
            "起動時に最小化する",
            &mut self.settings.minimize_at_boot,
        );
        toggle_row(ui, "自動更新する", &mut self.settings.auto_update);
        ui.label(
            egui::RichText::new("（自動更新は未実装）")
                .size(12.0)
                .color(pal().dim),
        );
    }
    pub(crate) fn settings_connection(&mut self, ui: &mut egui::Ui) {
        ui.label(rich("接続", 20.0));
        ui.add_space(12.0);
        ui.label(rich(
            "P2Pネットワークの構築には、ポートを開放したピアが必要です。",
            14.0,
        ));
        ui.add_space(8.0);
        toggle_row(ui, "ポートを開放する", &mut self.settings.port_open);
        ui.add_enabled_ui(self.settings.port_open, |ui| {
            ui.checkbox(
                &mut self.settings.use_upnp,
                rich("UPnP 機能を使用する", 14.0),
            );
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(rich("ポート番号", 14.0));
            ui.add(egui::DragValue::new(&mut self.settings.port).range(1..=65535));
        });
        ui.add_space(8.0);
        ui.separator();
        ui.add_space(8.0);
        toggle_row(
            ui,
            "接続が30分以上途切れたときに、情報を再取得する",
            &mut self.settings.disconnection_complement,
        );
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(rich("最大接続数", 14.0));
            ui.add(egui::DragValue::new(&mut self.settings.max_connections).range(1..=16));
        });
    }
    pub(crate) fn settings_shake(&mut self, ui: &mut egui::Ui) {
        ui.label(rich("「揺れた！」", 20.0));
        ui.add_space(12.0);
        ui.label(rich("あなたの発信地域", 14.0));
        // 本家既定は 900「地域未設定」
        let current = self.area_name(&format!("{:03}", self.settings.area_code));
        let areas = self.assets.userquake_areas.clone();
        egui::ComboBox::from_id_salt("area")
            .selected_text(rich(current, 14.0))
            .width(260.0)
            .height(320.0)
            .show_ui(ui, |ui| {
                // 本家 epsp-area.csv の先頭3件 (未設定/不明/日本以外)
                ui.selectable_value(&mut self.settings.area_code, 900, "地域未設定");
                ui.selectable_value(&mut self.settings.area_code, 901, "地域不明");
                ui.selectable_value(&mut self.settings.area_code, 905, "日本以外");
                for a in &areas {
                    let code: i32 = a.code.parse().unwrap_or(0);
                    ui.selectable_value(&mut self.settings.area_code, code, a.name.clone());
                }
            });
        ui.add_space(12.0);
        ui.label(rich("発信方法", 14.0));
        ui.add_space(4.0);
        let mut always = true;
        ui.add_enabled_ui(false, |ui| {
            ui.checkbox(&mut always, rich("ウィンドウ右上「揺れた！」ボタン", 14.0));
        });
        ui.checkbox(
            &mut self.settings.send_middle_double_click,
            rich("トレイアイコン 中ダブルクリック", 14.0),
        );
        ui.checkbox(
            &mut self.settings.send_right_double_click,
            rich("トレイアイコン 右ダブルクリック", 14.0),
        );
        ui.add_space(8.0);
        ui.label(
            egui::RichText::new("鍵が割り当てられていない場合、「揺れた！」は送信できません。")
                .size(12.0)
                .color(pal().dim),
        );
    }
    pub(crate) fn settings_notification(&mut self, ui: &mut egui::Ui) {
        let snapshot = self.settings.clone();
        // 本家 Setting.xaml: SimpleStackPanel Spacing=16 Margin=16 MaxWidth=640。
        // 余白16は呼び出し側で確保済み。ここでは最大幅と間隔を合わせる。
        ui.set_max_width(640.0);
        ui.label(rich("通知設定", 20.0));
        ui.add_space(16.0);
        ui.label(rich(
            "ウィンドウを表示しているときに通知条件を満たした場合、表示が通知対象の情報に切り替わります。",
            14.0));
        ui.add_space(16.0);
        // 本家Gridは列定義 1.2* + 1*×4 だが、SimpleStackPanel内では
        // ToggleSwitchの希望幅で決まり、実機ではラベル列約128px・各列約123px
        // (合計約620px) でほぼ均等になる。egui Gridの内容依存幅だと
        // 列ごとにばらつくため、実機寸法の固定レイアウトで描く。
        let table_w = ui.available_width().min(620.0);
        let scale = table_w / 620.0;
        let col_w = [
            128.0 * scale,
            123.0 * scale,
            123.0 * scale,
            123.0 * scale,
            123.0 * scale,
        ];
        // 行高は実機実測: 見出し44 / 有効無効96 (震度コンボ+海外地震含む) /
        // トグル行32 / 読み上げ36 / テスト36
        let row_h = [44.0, 96.0, 32.0, 32.0, 32.0, 36.0, 36.0];
        let total_h: f32 = row_h.iter().sum();
        let (table, _) = ui.allocate_exact_size(egui::vec2(table_w, total_h), egui::Sense::hover());
        let cell = |col: usize, row: usize| {
            let x = table.left() + col_w[..col].iter().sum::<f32>();
            let y = table.top() + row_h[..row].iter().sum::<f32>();
            egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(col_w[col], row_h[row]))
        };
        // セル内子UI (本家TextBlock Margin=4 相当の左上余白付き)
        macro_rules! cell_ui {
            ($col:expr, $row:expr) => {
                ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(cell($col, $row).shrink2(egui::vec2(4.0, 4.0)))
                        .layout(egui::Layout::top_down(egui::Align::LEFT)),
                )
            };
        }
        macro_rules! cell_ui_flush {
            ($col:expr, $row:expr) => {
                ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(cell($col, $row))
                        .layout(egui::Layout::top_down(egui::Align::LEFT)),
                )
            };
        }
        let cols = [
            "地震情報",
            "地震感知情報",
            "津波予報",
            "緊急地震速報\n（警報）",
        ];
        for (i, c) in cols.iter().enumerate() {
            cell_ui!(i + 1, 0)
                .add(egui::Label::new(rich(*c, 14.0)).wrap_mode(egui::TextWrapMode::Extend));
        }
        // 有効無効
        cell_ui!(0, 1)
            .add(egui::Label::new(rich("有効無効", 14.0)).wrap_mode(egui::TextWrapMode::Extend));
        {
            // 地震情報: 有効 + 震度下限 + 海外地震
            let mut c = cell_ui_flush!(1, 1);
            c.spacing_mut().item_spacing.y = 6.0;
            toggle_onoff(&mut c, &mut self.notify.enabled[0]);
            let combo_w = (115.0 * scale).min(col_w[1]);
            let eq_enabled = self.notify.enabled[0];
            c.add_enabled_ui(eq_enabled, |ui| {
                egui::ComboBox::from_id_salt("min_scale")
                    .width(combo_w)
                    .selected_text(rich(
                        format!(
                            "震度 {} 以上",
                            scale_label(&self.settings.notify_min_scale.to_string())
                        ),
                        14.0,
                    ))
                    .show_ui(ui, |ui| {
                        for v in [10, 20, 30, 40, 45, 50, 55, 60, 70] {
                            ui.selectable_value(
                                &mut self.settings.notify_min_scale,
                                v,
                                format!("震度 {} 以上", scale_label(&v.to_string())),
                            );
                        }
                    });
            });
            // 海外地震も本家通り有効無効に連動
            c.add_enabled_ui(eq_enabled, |ui| {
                ui.checkbox(&mut self.settings.notify_foreign, rich("海外地震", 14.0));
            });
        }
        for (col, enabled) in self.notify.enabled.iter_mut().enumerate().skip(1) {
            toggle_onoff(&mut cell_ui_flush!(col + 1, 1), enabled);
        }
        for (r, (row_label, row)) in [
            ("ウィンドウを表示", 0usize),
            ("通知を表示", 1),
            ("音を鳴らす", 2),
        ]
        .iter()
        .enumerate()
        {
            cell_ui!(0, r + 2).add(
                egui::Label::new(rich(*row_label, 14.0)).wrap_mode(egui::TextWrapMode::Extend),
            );
            for col in 0..4 {
                let enabled = self.notify.enabled[col];
                let v = match row {
                    0 => &mut self.settings.notif_show[col],
                    1 => &mut self.settings.notif_notice[col],
                    _ => &mut self.settings.notif_sound[col],
                };
                cell_ui_flush!(col + 1, r + 2).add_enabled_ui(enabled, |ui| {
                    toggle_onoff(ui, v);
                });
            }
        }
        {
            let mut c = cell_ui!(0, 5);
            c.spacing_mut().item_spacing.y = 0.0;
            c.add(
                egui::Label::new(rich("音声読み上げ", 14.0)).wrap_mode(egui::TextWrapMode::Extend),
            );
            c.add(
                egui::Label::new(rich("(VOICEVOX 四国めたん)", 12.0))
                    .wrap_mode(egui::TextWrapMode::Extend),
            );
        }
        for col in 0..3 {
            cell_ui!(col + 1, 5).label(rich("-", 14.0));
        }
        // 本家既定オン (EEW読み上げ音声を連結再生)
        let enabled = self.notify.enabled[3];
        cell_ui_flush!(4, 5).add_enabled_ui(enabled, |ui| {
            toggle_onoff(ui, &mut self.settings.voice_guidance);
        });
        cell_ui!(0, 6).add(
            egui::Label::new(rich("テスト表示\n（5秒後）", 14.0))
                .wrap_mode(egui::TextWrapMode::Extend),
        );
        for col in 0..4 {
            if cell_ui_flush!(col + 1, 6)
                .add_sized(
                    [48.0, 32.0],
                    egui::Button::new(rich("テスト", 14.0)).wrap_mode(egui::TextWrapMode::Extend),
                )
                .clicked()
            {
                self.demo.pending_test = Some((Instant::now() + Duration::from_secs(5), col));
                self.log.push("5秒後にテスト表示します".into());
            }
        }
        ui.add_space(16.0);
        ui.separator();
        ui.label(
            egui::RichText::new("以下はRust版追加項目 (本家に無いもの)")
                .size(12.0)
                .color(pal().dim),
        );
        ui.checkbox(
            &mut self.settings.notify_eew_test,
            rich("訓練EEWも通知を表示", 13.0),
        );
        toggle_row(
            ui,
            "EEW・津波を緊急通知にする (オフで本家通り全て通常通知)",
            &mut self.settings.urgent_notifications,
        );
        ui.label(rich(
            "通知音ファイル (空欄は本家同梱の効果音。指定時はそのファイルを再生)",
            14.0,
        ));
        ui.label(egui::RichText::new(
            "地震情報は震度別 + 海外で指定できます。チェックを外した震度・海外では音を鳴らしません (通知表の「音を鳴らす」もオンの場合)。震度5弱には「5弱以上（推定）」を含みます。")
            .size(12.0).color(pal().dim));
        let field_w = (ui.available_width() - 140.0).clamp(180.0, 460.0);
        ui.label(rich("地震情報", 13.0));
        for (cat, (_, label)) in EARTHQUAKE_SOUND_CATEGORIES.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.add_sized(
                    [128.0, 24.0],
                    egui::Checkbox::new(
                        &mut self.settings.earthquake_sound_enabled[cat],
                        rich(*label, 13.0),
                    ),
                );
                let enabled = self.settings.earthquake_sound_enabled[cat];
                ui.add_enabled_ui(enabled, |ui| {
                    ui.add_sized(
                        [field_w, 24.0],
                        egui::TextEdit::singleline(&mut self.settings.earthquake_sound_files[cat]),
                    );
                });
            });
        }
        for (label, field) in [
            ("地震感知情報", &mut self.settings.sound_userquake_file),
            ("津波予報", &mut self.settings.sound_tsunami_file),
            ("緊急地震速報", &mut self.settings.sound_eew_file),
        ] {
            ui.horizontal(|ui| {
                ui.add_sized([128.0, 24.0], egui::Label::new(rich(label, 13.0)));
                ui.add_sized([field_w, 24.0], egui::TextEdit::singleline(field));
            });
        }
        ui.add_space(12.0);
        toggle_row(
            ui,
            "イベント受信時にタイトルを点滅させる",
            &mut self.settings.flash_on_event,
        );
        toggle_row(
            ui,
            "地図に地域ピア分布を表示",
            &mut self.settings.show_area_peers,
        );
        ui.horizontal(|ui| {
            ui.label(rich("履歴保存件数", 14.0));
            ui.add(egui::DragValue::new(&mut self.settings.history_max).range(50..=5000));
        });
        // 「有効無効」トグルは保存ボタンを待たず即時反映する。
        // 通知設定の変更はその場で保存する (保存し忘れで効かない事故防止)。
        self.settings.notify_earthquake = self.notify.enabled[0];
        self.settings.notify_userquake = self.notify.enabled[1];
        self.settings.notify_tsunami = self.notify.enabled[2];
        self.settings.notify_eew = self.notify.enabled[3];
        if self.settings != snapshot {
            if let Err(e) = self.settings.save() {
                self.log.push(format!("設定保存失敗: {}", e));
            }
        }
    }
}
