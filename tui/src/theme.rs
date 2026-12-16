//! Estilos ratatui sobre o tema compartilhado do core.
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::widgets::BorderType;
pub use exoinput_core::theme::*;

/// Estilos prontos para a UI; sem papéis de cor = cores do próprio terminal.
pub struct Styles { pub base: Style, pub selected: Style, pub border: Style, pub error: Style, pub dim: Style, hi: Option<(Rgb, Rgb)> }

/// `transparent`: não pinta o fundo (o do terminal aparece; é assim que a TUI ganha transparência/blur do terminal).
pub fn styles(r: Option<&Roles>, transparent: bool) -> Styles {
    let c = |(r, g, b)| Color::Rgb(r, g, b);
    let mut s = match r {
        None => Styles { base: Style::new(), selected: Style::new().black().on_cyan(), border: Style::new(), error: Style::new().red(),
            dim: Style::new().add_modifier(Modifier::DIM), hi: None },
        Some(r) => Styles {
            base: Style::new().fg(c(r.on_surface)).bg(c(r.surface)),
            selected: Style::new().fg(c(r.on_primary)).bg(c(r.primary)),
            border: Style::new().fg(c(r.outline)).bg(c(r.surface_container)),
            error: Style::new().fg(c(r.error)).bg(c(r.surface)),
            dim: Style::new().fg(c(r.on_surface_variant)).bg(c(r.surface)),
            hi: Some((r.surface, r.highlight)),
        },
    };
    if transparent { for st in [&mut s.base, &mut s.border, &mut s.error, &mut s.dim] { *st = st.bg(Color::Reset); } }
    s
}

impl Styles {
    /// Estilo da linha de um botão do mouse: `level` 1.0 = apertado agora, some até 0.0. Mesma tinta da GUI (28%).
    pub fn pulse(&self, level: f32, selected: bool) -> Style {
        if level <= 0.0 { return if selected { self.selected } else { self.base }; }
        // apertado: sempre sobre o estilo base (texto claro). Se partisse do "selecionado" o texto escuro ficaria ilegível sobre a tinta.
        let row = self.base;
        match self.hi {
            Some((surface, hi)) => {
                let t = 0.28 * level;
                let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
                row.bg(Color::Rgb(m(surface.0, hi.0), m(surface.1, hi.1), m(surface.2, hi.2))).add_modifier(Modifier::BOLD)
            }
            None => if level > 0.2 { row.add_modifier(Modifier::REVERSED | Modifier::BOLD) } else { row },
        }
    }
}

pub fn border_type(name: &str) -> BorderType {
    match name { "plain" => BorderType::Plain, "double" => BorderType::Double, "thick" => BorderType::Thick, _ => BorderType::Rounded }
}
