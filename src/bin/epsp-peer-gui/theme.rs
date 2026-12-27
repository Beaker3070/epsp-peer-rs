use super::*;

pub(crate) static LIGHT_THEME: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
pub(crate) fn is_light() -> bool {
    LIGHT_THEME.load(std::sync::atomic::Ordering::Relaxed)
}
pub(crate) fn set_light(v: bool) {
    LIGHT_THEME.store(v, std::sync::atomic::Ordering::Relaxed);
}

#[derive(Clone, Copy)]
pub(crate) struct Pal {
    pub(crate) bg: egui::Color32,
    pub(crate) nav: egui::Color32,
    pub(crate) panel: egui::Color32,
    pub(crate) select: egui::Color32,
    pub(crate) hover: egui::Color32,
    pub(crate) text: egui::Color32,
    pub(crate) dim: egui::Color32,
    pub(crate) accent: egui::Color32,
    pub(crate) underline: egui::Color32,
    pub(crate) link: egui::Color32,
    pub(crate) error: egui::Color32, // SystemControlErrorTextForegroundBrush
    pub(crate) band: egui::Color32,
    pub(crate) panel_alpha: egui::Color32,
    pub(crate) badge_bg: egui::Color32,
    pub(crate) badge_text: egui::Color32,
    pub(crate) settings_nav: egui::Color32,
    pub(crate) settings_select: egui::Color32,
    pub(crate) widget_bg: egui::Color32,
    pub(crate) widget_hover: egui::Color32,
}
pub(crate) fn pal() -> Pal {
    use egui::Color32 as C;
    if is_light() {
        Pal {
            bg: C::WHITE,
            nav: C::from_rgb(242, 242, 242),
            panel: C::WHITE,
            select: C::from_rgb(153, 201, 239),
            hover: C::from_rgb(242, 242, 242),
            text: C::BLACK,
            dim: C::from_rgb(102, 102, 102),
            accent: C::from_rgb(0, 120, 215),
            underline: C::from_rgb(0, 120, 215),
            link: C::from_rgb(0, 102, 204),
            error: C::from_rgb(197, 5, 0),
            band: C::from_rgba_unmultiplied(255, 255, 255, 170),
            panel_alpha: C::from_rgba_unmultiplied(255, 255, 255, 225),
            badge_bg: C::from_rgb(204, 204, 204),
            badge_text: C::from_rgb(102, 102, 102),
            settings_nav: C::from_rgb(230, 230, 230),
            settings_select: C::from_rgb(207, 207, 207),
            widget_bg: C::from_rgb(230, 230, 230),
            widget_hover: C::from_rgb(214, 214, 214),
        }
    } else {
        Pal {
            bg: C::BLACK,
            nav: C::from_rgb(43, 43, 43),
            panel: C::from_rgb(31, 31, 31),
            select: C::from_rgb(0, 72, 129),
            hover: C::from_rgb(31, 31, 31),
            text: C::WHITE,
            dim: C::from_rgb(200, 200, 200),
            accent: C::from_rgb(0, 120, 212),
            underline: C::from_rgb(76, 194, 255),
            link: C::from_rgb(76, 194, 255),
            error: C::from_rgb(255, 235, 0),
            band: C::from_rgba_unmultiplied(0, 0, 0, 165),
            panel_alpha: C::from_rgba_unmultiplied(0, 0, 0, 215),
            badge_bg: C::from_rgb(51, 51, 51),
            badge_text: C::from_rgb(204, 204, 204),
            settings_nav: C::from_rgb(31, 31, 31),
            settings_select: C::from_rgb(51, 51, 51),
            widget_bg: C::from_rgb(45, 45, 45),
            widget_hover: C::from_rgb(62, 62, 62),
        }
    }
}
pub(crate) const SHAKE_BLUE: egui::Color32 = egui::Color32::from_rgb(0, 120, 215);
pub(crate) const WHITE: egui::Color32 = egui::Color32::WHITE;

pub(crate) fn font(size: f32) -> egui::FontId {
    egui::FontId::proportional(size)
}
pub(crate) fn rich(s: impl Into<String>, size: f32) -> egui::RichText {
    egui::RichText::new(s).size(size).color(pal().text)
}

pub(crate) fn detect_os_light() -> bool {
    for key in ["color-scheme", "gtk-theme"] {
        if let Ok(out) = std::process::Command::new("gsettings")
            .args(["get", "org.gnome.desktop.interface", key])
            .output()
        {
            let v = String::from_utf8_lossy(&out.stdout).to_lowercase();
            if v.contains("dark") {
                return false;
            }
            if v.contains("light") || v.contains("prefer-light") {
                return true;
            }
        }
    }
    if let Ok(v) = std::env::var("GTK_THEME") {
        if v.to_lowercase().contains("dark") {
            return false;
        }
    }
    true
}
/// ModernWPF 相当のカスタム Visuals (egui既定テーマは使わない)
pub(crate) fn apply_theme(ctx: &egui::Context) {
    let mut visuals = if is_light() {
        egui::Visuals::light()
    } else {
        egui::Visuals::dark()
    };
    visuals.panel_fill = pal().bg;
    visuals.window_fill = pal().panel;
    visuals.extreme_bg_color = pal().bg;
    visuals.faint_bg_color = pal().panel;
    visuals.override_text_color = Some(pal().text);
    visuals.hyperlink_color = pal().link;
    visuals.selection.bg_fill = pal().select;
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, pal().text);
    for w in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        w.fg_stroke = egui::Stroke::new(1.0_f32, pal().text);
        w.rounding = egui::Rounding::same(4.0);
    }
    visuals.widgets.inactive.bg_fill = pal().widget_bg;
    visuals.widgets.hovered.bg_fill = pal().widget_hover;
    visuals.widgets.active.bg_fill = pal().accent;
    visuals.widgets.noninteractive.bg_fill = pal().panel;
    ctx.set_visuals(visuals);
    let mut style = (*ctx.style()).clone();
    style.text_styles = [
        (egui::TextStyle::Small, font(12.0)), // Caption
        (egui::TextStyle::Body, font(14.0)),  // Body
        (egui::TextStyle::Button, font(14.0)),
        (egui::TextStyle::Heading, font(20.0)), // Subtitle
        (egui::TextStyle::Monospace, egui::FontId::monospace(13.0)),
    ]
    .into_iter()
    .collect();
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    // 本家 ListView の細いスクロールバー相当 (常時見える非フローティング)
    style.spacing.scroll.floating = false;
    style.spacing.scroll.bar_width = 5.0;
    style.spacing.scroll.dormant_handle_opacity = 0.30;
    style.spacing.scroll.dormant_background_opacity = 0.0;
    style.spacing.scroll.active_background_opacity = 0.0;
    style.spacing.scroll.active_handle_opacity = 0.8;
    ctx.set_style(style);
}

pub(crate) fn setup_japanese_font(ctx: &egui::Context) -> Option<String> {
    let candidates = [
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/opentype/noto/NotoSerifCJK-Regular.ttc",
        "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
        "/usr/share/fonts/opentype/unifont/unifont_jp.otf",
        "/usr/share/fonts/truetype/fonts-japanese-gothic.ttf",
        "/usr/share/fonts/truetype/ipafont-gothic/ipag.ttf",
        "/usr/share/fonts/truetype/takao-gothic/TakaoGothic.ttf",
    ];
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            let mut fonts = egui::FontDefinitions::default();
            fonts
                .font_data
                .insert("jp".to_owned(), egui::FontData::from_owned(bytes));
            for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                fonts
                    .families
                    .entry(family)
                    .or_default()
                    .insert(0, "jp".to_owned());
            }
            ctx.set_fonts(fonts);
            eprintln!("[gui] Japanese font: {}", path);
            return Some(path.to_string());
        }
    }
    eprintln!("[gui] WARNING: no Japanese font found. Install fonts-noto-cjk.");
    None
}
