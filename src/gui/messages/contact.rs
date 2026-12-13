//! Render contact labels as plain text. A name is not authority to open a profile.
use super::*;

pub(super) fn visible(msg: &ChatMessage) -> bool {
    !crate::chat::is_location_tombstone_text(&msg.text)
        && !(msg.is_outgoing && msg.text.trim().starts_with("[Đã thu hồi]"))
        && (msg.kind == crate::message_model::MessageKind::Contact
            || strip_recall_prefix(&msg.text).starts_with("[Danh thiếp]"))
}

pub(super) fn show(ui: &mut egui::Ui, msg: &ChatMessage, pal: &ThemePalette, max_width: f32) {
    let legacy = strip_recall_prefix(&msg.text)
        .strip_prefix("[Danh thiếp]")
        .map(str::trim);
    let title = msg
        .link_title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or(legacy.filter(|s| Some(*s) != msg.link_desc.as_deref()))
        .filter(|s| !s.is_empty());
    let detail = msg
        .link_desc
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && Some(*s) != title);
    let width = ui.available_width().min(max_width).min(282.0).max(1.0);
    ui.vertical(|ui| {
        ui.set_width(width);
        ui.spacing_mut().item_spacing.y = 4.0;
        ui.label(
            RichText::new("Danh thiếp Zalo")
                .size(12.0)
                .color(pal.text_secondary),
        );
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if width >= 145.0 {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
                ui.painter()
                    .circle_filled(rect.center(), 18.0, pal.soft_tint(pal.primary));
                let initials = title
                    .map(avatar_initials)
                    .unwrap_or_else(|| lucide::USER.to_owned());
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    initials,
                    FontId::proportional(14.0),
                    pal.primary_hover,
                );
            }
            ui.vertical(|ui| {
                ui.set_max_width(ui.available_width().max(1.0));
                ui.add(
                    egui::Label::new(
                        RichText::new(title.unwrap_or("Chưa có tên liên hệ"))
                            .size(14.5)
                            .strong()
                            .color(pal.text_primary),
                    )
                    .wrap(),
                );
                if let Some(detail) = detail {
                    ui.add(
                        egui::Label::new(
                            RichText::new(detail).size(12.5).color(pal.text_secondary),
                        )
                        .wrap(),
                    );
                }
            });
        });
        if let Some(name) = title {
            if ui
                .link(
                    RichText::new("Sao chép tên")
                        .color(pal.link_text)
                        .size(12.5),
                )
                .clicked()
            {
                ui.ctx().copy_text(name.to_owned());
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contact_cards_fit_and_show_only_supported_actions() {
        for pal in [ThemePalette::light(), ThemePalette::dark()] {
            for width in [110.0, 180.0, 282.0] {
                for name in [None, Some("Tên dài Nguyễn Minh Anh".repeat(3))] {
                    let msg = ChatMessage {
                        kind: crate::message_model::MessageKind::Contact,
                        text: "[Danh thiếp] Nhóm thiết kế".into(),
                        link_title: name.clone(),
                        link_desc: Some("Nhóm thiết kế".into()),
                        ..Default::default()
                    };
                    let ctx = egui::Context::default();
                    let output = ctx.run(egui::RawInput::default(), |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            let result = ui.allocate_ui(Vec2::new(width, 0.0), |ui| {
                                show(ui, &msg, &pal, width);
                            });
                            assert!(
                                result.response.rect.width() <= width + 1.0,
                                "width {width}, actual {}",
                                result.response.rect.width()
                            );
                        });
                    });
                    let labels: Vec<_> = output
                        .shapes
                        .iter()
                        .filter_map(|item| match &item.shape {
                            egui::Shape::Text(text) => Some(text.galley.text()),
                            _ => None,
                        })
                        .collect();
                    assert!(labels.contains(&"Danh thiếp Zalo"));
                    assert!(labels.contains(&name.as_deref().unwrap_or("Chưa có tên liên hệ")));
                    assert!(labels.contains(&"Nhóm thiết kế"));
                    assert_eq!(labels.contains(&"Sao chép tên"), name.is_some());
                    assert!(!visible(&ChatMessage {
                        text: "[Tin nhắn đã thu hồi]".into(),
                        ..msg
                    }));
                }
            }
        }
    }
}
