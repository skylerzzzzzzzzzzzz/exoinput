//! Abas Scrolling e Options e o painel "Informações do perfil" (as telas do XMBC que faltavam).
//! O que um daemon evdev não consegue fazer aparece desabilitado, com dica, em vez de sumir: o usuário do XMBC vê onde estava.
use eframe::egui::{self, Ui};
use crate::note;
use exoinput_core::edit;
use exoinput_core::theme::Lang;
use exoinput_core::Profile;

/// Caixa desabilitada para o que ainda não existe no Linux.
fn unsupported(ui: &mut Ui, label: &str, l: Lang) {
    ui.add_enabled_ui(false, |ui| ui.checkbox(&mut false, label))
        .response.on_disabled_hover_text(l.t("Ainda não disponível no Linux (o daemon só enxerga o mouse, não a janela/cursor)", "Not available on Linux yet (the daemon only sees the mouse, not the window/cursor)"));
}

/// Caixa + valor: ligada = `Some(v)`, desligada = `None`.
fn opt_u32(ui: &mut Ui, label: &str, v: &mut Option<u32>, default: u32, unit: &str) {
    ui.horizontal(|ui| {
        let mut on = v.is_some();
        if ui.checkbox(&mut on, label).changed() { *v = on.then_some(default); }
        if let Some(n) = v { ui.add(egui::DragValue::new(n).range(0..=10_000).speed(10)); ui.label(unit); }
    });
}

pub fn scrolling(ui: &mut Ui, p: &mut Profile, l: Lang) {
    ui.checkbox(&mut p.scroll.invert, l.t("Inverter a rolagem da roda", "Invert mouse wheel scrolling"));
    ui.checkbox(&mut p.scroll.invert_h, l.t("Inverter a rolagem horizontal (tilt)", "Invert mouse horizontal (tilt) scrolling"));
    unsupported(ui, l.t("A roda rola páginas em vez de linhas", "Wheel scrolls in pages instead of lines"), l);
    ui.horizontal(|ui| {
        ui.add(egui::DragValue::new(&mut p.scroll.lines).range(1..=100));
        ui.label(l.t("Linhas por giro da roda (3 = o do sistema)", "Lines to scroll using the scroll wheel (3 = system)"));
    });
    unsupported(ui, l.t("Forçar rolagem de páginas/linhas (se o app não respeitar)", "Force Scroll Pages/Lines (if the application does not respond to the setting)"), l);
    ui.add_space(6.0);
    ui.group(|ui| {
        ui.label(egui::RichText::new(l.t("Rolagem avançada por janela", "Advanced Window Scrolling")).family(egui::FontFamily::Name("bold".into())));
        ui.add_enabled_ui(false, |ui| {
            egui::Grid::new("adv_scroll").num_columns(2).show(ui, |ui| {
                ui.label(l.t("Método", "Scroll Method")); ui.label(l.t("Padrão", "Default")); ui.end_row();
                ui.label(l.t("Linhas verticais", "Vertical Lines")); ui.add(egui::DragValue::new(&mut 0)); ui.end_row();
                ui.label(l.t("Caracteres horizontais", "Horizontal characters")); ui.add(egui::DragValue::new(&mut 0)); ui.end_row();
            });
        }).response.on_disabled_hover_text(l.t("Ainda não disponível no Linux", "Not available on Linux yet"));
    });
    ui.add_space(6.0);
    note(ui, l.t("Inverter e linhas valem para a roda sem mapeamento. Uma roda com ação mapeada faz só a ação.", "Invert and lines apply to the unmapped wheel. A wheel with a mapped action does only the action."));
}

pub fn options(ui: &mut Ui, p: &mut Profile, l: Lang) {
    unsupported(ui, l.t("Desativar a rolagem da janela sob o cursor", "Disable Scroll Window Under Cursor"), l);
    ui.horizontal(|ui| {
        let mut on = p.opts.mouse_speed.is_some();
        if ui.checkbox(&mut on, l.t("Sobrescrever a velocidade do mouse", "Override Mouse Speed")).changed() { p.opts.mouse_speed = on.then_some(10); }
        if let Some(v) = &mut p.opts.mouse_speed { ui.add(egui::Slider::new(v, 1..=20)); }
    });
    ui.indent("enh", |ui| unsupported(ui, l.t("Aprimorar precisão do ponteiro", "Enhance pointer precision"), l));
    unsupported(ui, l.t("Ativar a janela ao passar o mouse", "Active window on hover"), l);
    unsupported(ui, l.t("Prender o cursor na janela ativa", "Clip (lock) mouse cursor to active window"), l);
    opt_u32(ui, l.t("Ignorar rolagem vertical remapeada repetida por", "Ignore repeated remapped vertical scroll for"), &mut p.opts.ignore_v_ms, 200, "ms");
    opt_u32(ui, l.t("Ignorar rolagem horizontal remapeada repetida por", "Ignore repeated remapped horizontal scroll for"), &mut p.opts.ignore_h_ms, 400, "ms");
    opt_u32(ui, l.t("Ignorar cliques repetidos do mesmo botão por", "Ignore repeated clicks of the same button for"), &mut p.opts.debounce_ms, 50, "ms");
    ui.horizontal(|ui| {
        ui.label(l.t("Trocar botões primário e secundário", "Switch primary and secondary mouse buttons"));
        crate::bare_combo(ui, |ui| { egui::ComboBox::from_id_salt("swap").selected_text(if p.opts.swap_buttons { l.t("Trocados", "Switched") } else { l.t("Padrão", "Default") }).show_ui(ui, |ui| {
            ui.selectable_value(&mut p.opts.swap_buttons, false, l.t("Padrão", "Default"));
            ui.selectable_value(&mut p.opts.swap_buttons, true, l.t("Trocados", "Switched"));
        }); });
    });
    unsupported(ui, l.t("Ativar teclas modificadoras de trava de eixo", "Enable axis locking modifier keys"), l);
    unsupported(ui, l.t("Desativar teclas modificadoras de camada neste perfil", "Disable layer modifier keys for this profile"), l);
    unsupported(ui, l.t("Não trocar de perfil ao mover o mouse", "Disable profile switching on mouse move for this profile"), l);
    unsupported(ui, l.t("Trocar o cursor do mouse quando o perfil está ativo", "Change mouse cursor when profile is active"), l);
    ui.horizontal(|ui| {
        let mut on = p.opts.run_command.is_some();
        if ui.checkbox(&mut on, l.t("Executar comando ao ativar o perfil", "Run command when profile is activated")).changed() { p.opts.run_command = on.then(String::new); }
        if let Some(c) = &mut p.opts.run_command { ui.add(egui::TextEdit::singleline(c).desired_width(320.0).hint_text("sh -c …")); }
    });
}

/// Painel "Informações do perfil" (descrição + o que o perfil casa).
pub fn info(ui: &mut Ui, p: &Profile, is_default: bool, l: Lang) {
    let all = l.t("Todos", "All");
    let v = |o: &Option<String>| o.as_deref().filter(|s| !s.is_empty()).unwrap_or(all).to_string();
    let desc = if is_default { l.t("Padrão: todas as janelas que não casam com nenhum perfil.", "Default: All windows that do not match any profile.").to_string() }
        else { format!("{}: {}", p.name, edit::matcher_summary(&p.matcher, false, l)) };
    ui.label(desc);
    ui.horizontal_wrapped(|ui| {
        for (k, val) in [(l.t("Título da janela", "Window Caption"), &p.matcher.title), (l.t("Processo", "Process"), &p.matcher.process), (l.t("Classe da janela", "Window Class"), &p.matcher.class)] {
            ui.label(egui::RichText::new(format!("{k}:")).weak());
            ui.label(v(val));
            ui.add_space(12.0);
        }
    });
}
