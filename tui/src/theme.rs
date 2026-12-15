//! Estilos ratatui sobre o tema compartilhado do core.
use ratatui::style::{Color, Style, Stylize};
pub use xmbc_core::theme::*;

/// Estilos prontos para a UI; sem tema = estilos do terminal.
pub struct Styles { pub base: Style, pub selected: Style, pub border: Style, pub error: Style }
pub fn styles(r: Option<&Roles>) -> Styles {
    let c = |(r, g, b)| Color::Rgb(r, g, b);
    match r {
        None => Styles { base: Style::new(), selected: Style::new().black().on_cyan(), border: Style::new(), error: Style::new().red() },
        Some(r) => Styles {
            base: Style::new().fg(c(r.on_surface)).bg(c(r.surface)),
            selected: Style::new().fg(c(r.on_primary)).bg(c(r.primary)),
            border: Style::new().fg(c(r.outline)).bg(c(r.surface_container)),
            error: Style::new().fg(c(r.error)).bg(c(r.surface)),
        },
    }
}
