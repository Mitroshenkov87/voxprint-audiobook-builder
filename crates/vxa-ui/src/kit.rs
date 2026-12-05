//! Shared building blocks of the Fluent-style screens, all on craft-ui:
//! page header, card, card grid, status badge. Sizes and colours come from
//! the theme tokens; screens do not invent their own.

use craft_theme::TypeRole;
use craft_theme::variant::{Emphasis, Tone};
use craft_ui::contract::{Gap, Pad, Props as _, Show as _, ShowContainer as _};
use craft_ui::display::{Badge, Shade, Text};
use craft_ui::layout_components::{Row, Stack};
use craft_ui::style::{SurfaceKind, Variant};
use egui::Ui;

/// The large page title with its one-line muted subtitle.
pub fn page_header(ui: &mut Ui, title: &str, subtitle: &str) {
    Text::new(title.to_string())
        .role(TypeRole::Display)
        .show(ui);
    if !subtitle.is_empty() {
        Text::new(subtitle.to_string()).shade(Shade::Muted).show(ui);
    }
}

/// A card: the raised surface with regular padding, its children stacked.
pub fn card<R>(
    ui: &mut Ui,
    salt: impl std::hash::Hash + std::fmt::Debug,
    body: impl FnOnce(&mut Ui) -> R,
) -> R {
    let mut body = Some(body);
    let mut out = None;
    Stack::new()
        .id_salt(salt)
        .surface(SurfaceKind::Raised)
        .pad(Pad::Roomy)
        .gap(Gap::Item)
        .fill_width()
        .show(ui, |ui, _| {
            if let Some(body) = body.take() {
                out = Some(body(ui));
            }
        });
    out.expect("the card body ran")
}

/// A card title.
pub fn card_title(ui: &mut Ui, text: &str) {
    Text::new(text.to_string()).role(TypeRole::Heading).show(ui);
}

/// A section caption between card groups.
pub fn section(ui: &mut Ui, text: &str) {
    Text::new(text.to_string())
        .role(TypeRole::BodyStrong)
        .show(ui);
}

/// Muted helper text.
pub fn hint(ui: &mut Ui, text: &str) {
    Text::new(text.to_string()).shade(Shade::Muted).show(ui);
}

/// A soft badge in a tone (state, licence, size).
pub fn badge(ui: &mut Ui, text: &str, tone: Tone) {
    Badge::new(text.to_string())
        .variant(Variant::look(Emphasis::Soft, tone))
        .show(ui);
}

/// Children side by side, wrapping when the room is short.
pub fn row(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    let mut body = Some(body);
    Row::new().wrap(true).show(ui, |ui, _| {
        if let Some(body) = body.take() {
            body(ui);
        }
    });
}

/// How many card columns fit in `width` for cards at least `least` wide.
pub fn columns_for(width: f32, least: f32, most: usize) -> usize {
    ((width / least).floor() as usize).clamp(1, most)
}

/// Lay `items` out as a card grid of as many columns as fit.
pub fn grid<T>(
    ui: &mut Ui,
    items: &[T],
    least: f32,
    most: usize,
    mut cell: impl FnMut(&mut Ui, usize, &T),
) {
    let cols = columns_for(ui.available_width(), least, most);
    for (chunk_index, chunk) in items.chunks(cols).enumerate() {
        ui.columns(cols, |columns| {
            for (i, item) in chunk.iter().enumerate() {
                cell(&mut columns[i], chunk_index * cols + i, item);
            }
        });
        ui.add_space(8.0);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn columns_shrink_with_the_window_and_never_reach_zero() {
        assert!(super::columns_for(1200.0, 320.0, 3) > super::columns_for(700.0, 320.0, 3));
        assert_eq!(super::columns_for(100.0, 320.0, 3), 1);
    }
}
