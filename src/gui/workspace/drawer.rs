//! Group drawer layout shared by compact and wide windows.
use super::*;

/// Keep all three actions inside the scroll area's content width, including both gaps.
pub(super) fn action_width(available: f32, gap: f32) -> f32 {
    ((available - 2.0 * gap) / 3.0).floor().max(1.0)
}

/// Leave room for the two trailing icon buttons even when a name fills its column.
pub(super) fn member_label(ui: &mut egui::Ui, pal: &ThemePalette, name: &str, role: &str) {
    let width = (ui.available_width() - 48.0).max(1.0);
    ui.allocate_ui_with_layout(
        Vec2::new(width, 26.0),
        Layout::top_down(Align::Min),
        |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.add(egui::Label::new(RichText::new(name).size(12.0).color(pal.text_primary).strong()).truncate())
                .on_hover_text(name);
            let role_text = match role {
                "creator" => "Trưởng nhóm",
                "admin" => "Phó nhóm",
                _ => return,
            };
            ui.add(egui::Label::new(RichText::new(role_text).size(10.5).color(pal.primary_hover)).truncate());
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_actions_fit_inside_scrollbar_and_margins() {
        for drawer in [240.0, 276.0, 340.0] {
            let available = drawer - 16.0 - 28.0;
            let used = 3.0 * action_width(available, 6.0) + 12.0;
            assert!(used <= available && used >= available - 3.0);
        }
    }

    #[test]
    fn long_member_names_reserve_action_space_and_separate_roles() {
        for (role, label) in [("creator", "Trưởng nhóm"), ("admin", "Phó nhóm")] {
            for width in [240.0, 276.0, 340.0] {
                let ctx = egui::Context::default();
                let output = ctx.run(egui::RawInput::default(), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        ui.set_width(width - 16.0 - 32.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            ui.add_space(30.0);
                            member_label(ui, &ThemePalette::dark(), "Thành viên thử nghiệm rất dài", role);
                            assert!(ui.available_width() >= 47.0);
                        });
                    });
                });
                let text: Vec<_> = output.shapes.iter().filter_map(|shape| match &shape.shape {
                    egui::Shape::Text(t) => Some(t),
                    _ => None,
                }).collect();
                assert_eq!(text.len(), 2);
                assert_eq!(text[1].galley.text(), label);
                assert!(text[0].pos.y + text[0].galley.size().y <= text[1].pos.y);
            }
        }
    }
}
