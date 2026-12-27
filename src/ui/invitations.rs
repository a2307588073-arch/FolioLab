use super::*;

impl PaperApp {
    pub(super) fn invitation_bar(&mut self, ctx: &egui::Context, p: &ThemePalette, zh: bool) {
        let Some(invite) = self.lan.invitations.front().cloned() else {
            return;
        };
        egui::TopBottomPanel::top("room_invite")
            .frame(
                egui::Frame::NONE
                    .fill(p.primary_tint)
                    .inner_margin(egui::Margin::symmetric(16, 7)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(egui::vec2(20., 20.), egui::Sense::hover());
                    paint_icon(ui.painter(), r, Icon::Group, p.primary);
                    let title = if zh {
                        format!("{} 邀请你一起阅读《{}》", invite.from, invite.title)
                    } else {
                        format!("{} invited you to read “{}”", invite.from, invite.title)
                    };
                    ui.add_sized(
                        [(ui.available_width() - 205.).max(100.), 24.],
                        egui::Label::new(egui::RichText::new(&title).color(p.ink)).truncate(),
                    )
                    .on_hover_text(title);
                    let busy = self.lan.jobs.contains_key(&format!("pdf:{}", invite.room));
                    if primary_button_state(
                        ui,
                        p,
                        if zh { "加入" } else { "Join" },
                        !busy,
                        None,
                        None,
                    )
                    .clicked()
                    {
                        match self.accept_invitation(&invite) {
                            Ok(()) => {
                                self.lan.invitations.pop_front();
                            }
                            Err(e) => self.set_notice(NoticeKind::Error, e),
                        }
                    }
                    if secondary_button(ui, p, if zh { "忽略" } else { "Dismiss" }).clicked() {
                        self.lan.invitations.pop_front();
                    }
                    if self.lan.invitations.len() > 1 {
                        ui.weak(format!("+{}", self.lan.invitations.len() - 1));
                    }
                });
            });
    }
}
