use super::*;

fn payment_url(value: &str) -> bool {
    crate::net::clean_url(value).is_some_and(|url| {
        url.scheme() == "https" && url.port().is_none()
            && matches!(url.host_str(), Some("app.lava.top" | "pay.lava.top" | "lava.top"))
    })
}

#[test]
fn only_checkout_pages_at_the_payment_provider_can_open() {
    assert!(payment_url("https://app.lava.top/checkout?token=123"));
    for bad in ["http://app.lava.top/", "https://app.lava.top.bad/", "https://app.lava.top@bad/",
                "https://x@app.lava.top", "https://app.lava.top:9443", "https://127.0.0.1"] {
        assert!(!payment_url(bad));
    }
}


impl Main {
    pub(super) fn can_animate_badge(&self) -> bool {
        !self.minimized && self.focus_lost.is_none() && !self.resting.value()
    }

    pub(super) fn billing_layer(&self) -> Element<'_, Message> {
        if !self.billing.shown {
            return Space::new().width(Length::Fill).height(Length::Fill).into();
        }
        let k = self.billing.fade.interpolate(0.0, 1.0, self.now);
        let eased = 1.0 - (1.0 - k).powi(3);
        ui::fading(k, || {
            let animate_badge = self.billing.fade.value() && self.can_animate_badge();
            let wide = crate::billing::wide(&self.billing, self.signed_in());
            let width = if wide { (self.width - 80.0).clamp(theme::COLUMN, BILLING_SHEET) } else { theme::COLUMN };
            let scale = (self.width / BILLING_WIDE).clamp(1.0, BILLING_GROWTH);
            let card = crate::billing::sheet(&self.billing, &self.words, self.signed_in(), self.now_unix, animate_badge, wide && width < 960.0).map(Message::Billing);
            let card = iced::widget::scrollable(card).style(ui::thin_scroll());
            let window = iced::Size::new(self.width, self.height);
            let panel = if crate::billing::warm(&self.billing, self.signed_in()) {
                ui::glass_warm(card, self.glass_picture(), window)
            } else {
                ui::glass_deep(card, self.glass_picture(), window)
            };
            let top = (self.height - 540.0 * scale).clamp(12.0, 120.0);
            stack![
                iced::widget::opaque(mouse_area(ui::veil(theme::SCRIM)).on_press(Message::Billing(crate::billing::Message::Close))),
                ui::grown(container(ui::scaled(container(iced::widget::opaque(panel)).width(width), scale))
                    .padding(Padding::ZERO.top(top).bottom(12))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill), Point::new(0.5, 0.5), 0.0, 0.92 + 0.08 * eased),
            ]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
        })
    }

    pub(super) fn invalidate_billing_requests(&mut self) {
        self.billing_epoch = self.billing_epoch.wrapping_add(1);
        self.billing_status_pending = false;
        self.billing_plans_pending = false;
        self.worn_pending = false;
        self.worn_asked = None;
    }

    pub(super) fn reset_billing(&mut self) {
        self.invalidate_billing_requests();
        self.title_pending = false;
        self.worn.clear();
        self.billing = crate::billing::State::new(String::new(), &self.billing.currency);
        self.settings.billing_email.clear();
    }

    pub(super) fn billing_asks(&mut self, plans: bool) -> Task<Message> {
        if self.settings.token.is_empty() || (!plans && (self.title_pending || self.billing.paying || self.billing.cancelling)) {
            return Task::none();
        }
        let pending = if plans { &mut self.billing_plans_pending } else { &mut self.billing_status_pending };
        if *pending { return Task::none(); }
        *pending = true;
        let epoch = self.billing_epoch;
        let (server, token, device) = (self.settings.server.clone(), self.settings.token.clone(), self.settings.device.clone());
        if plans {
            ui::in_thread(move || Message::BillingReply(epoch, crate::billing::Message::Plans(crate::bot::plans(&server, &token, &device).map_err(|e| e.to_string()))))
        } else {
            ui::in_thread(move || Message::BillingReply(epoch, crate::billing::Message::Status(crate::bot::subscription(&server, &token, &device).map_err(|e| e.to_string()))))
        }
    }

    pub(super) fn can_change_title(&self) -> bool {
        !self.settings.token.is_empty() && !self.title_pending && !self.billing.paying && !self.billing.cancelling
    }

    pub(super) fn sync_own_worn(&mut self) {
        let Some(pid) = self.community.as_ref().filter(|catalog| !catalog.staged)
            .and_then(|catalog| catalog.you()).and_then(|person| person.player) else {
            return;
        };
        let Some(badge) = self.billing.badge().cloned() else {
            return;
        };
        let entry = self.worn.entry(pid).or_default();
        entry.rank = if badge.active && badge.show_badge { badge.tier.rank } else { None };
        entry.name_rank = if badge.show_badge { badge.tier.rank } else { None };
        entry.stage = badge.stage;
        entry.title = if badge.active && badge.show_title && !badge.title.name.is_empty() { Some(badge.title) } else { None };
    }

    pub(super) fn billing_step(&mut self, message: crate::billing::Message) -> Task<Message> {
        use crate::billing::{Effect as E, Message as B};
        if (matches!(message, B::Wear(..)) && !self.can_change_title())
            || (self.title_pending && matches!(message, B::Pay | B::Cancel))
        {
            return Task::none();
        }
        let waited = self.billing.waiting();
        let opened = matches!(message, B::Open);
        let sign_in = matches!(message, B::SignIn);
        let changed = matches!(&message, B::Status(Ok(_)) | B::Worn(Ok(_)));
        let before = self.billing.badge().map(|badge| (badge.show_badge, badge.show_title));
        if let B::Worn(Err(why)) = &message {
            self.announce(notices::Mark::Bad, self.words.t("title-not-worn"), String::new(), why.clone(), String::new(), notices::Link::None);
        }
        let effects = self.billing.update(message, Instant::now());
        if changed {
            self.sync_own_worn();
            if let (Some((old_badge, old_title)), Some(badge)) = (before, self.billing.badge()) {
                let (show_badge, show_title) = (badge.show_badge, badge.show_title);
                if old_badge != show_badge {
                    self.remember_mark("show-badge", show_badge);
                }
                if old_title != show_title {
                    self.remember_mark("show-title", show_title);
                }
            }
        }
        if effects.iter().any(|effect| matches!(effect, E::Checkout(..) | E::Cancel | E::Wear(..))) {
            self.invalidate_billing_requests();
        }
        let online = !self.settings.token.is_empty();
        let (server, token, device) = (self.settings.server.clone(), self.settings.token.clone(), self.settings.device.clone());
        let mut tasks = Vec::new();
        if opened && self.menu.is_some() {
            tasks.push(self.update(Message::MenuClose));
        }
        if sign_in {
            tasks.push(self.update(Message::SignIn));
        }
        for effect in effects {
            match effect {
                E::Plans if online => tasks.push(self.billing_asks(true)),
                E::Status if online => tasks.push(self.billing_asks(false)),
                E::Checkout(plan, email, change) if online => {
                    let epoch = self.billing_epoch;
                    let (server, token, device) = (server.clone(), token.clone(), device.clone());
                    tasks.push(ui::in_thread(move || Message::BillingReply(epoch, B::Paid(crate::bot::checkout(&server, &token, &device, &plan, &email, change)))));
                }
                E::Checkout(..) => {
                    let epoch = self.billing_epoch;
                    tasks.push(Task::done(Message::BillingReply(epoch, B::Paid(Err(crate::bot::Trouble { status: 0, reason: "offline".into(), subscription: None })))));
                }
                E::Wear(show_badge, show_title, title) if online => {
                    self.title_pending = true;
                    let epoch = self.billing_epoch;
                    let (server, token, device) = (server.clone(), token.clone(), device.clone());
                    tasks.push(ui::in_thread(move || Message::BillingReply(epoch, B::Worn(crate::bot::wear(&server, &token, &device, show_badge, show_title, title).map_err(|e| e.to_string())))));
                }
                E::Wear(..) => {
                    let epoch = self.billing_epoch;
                    tasks.push(Task::done(Message::BillingReply(epoch, B::Worn(Err("offline".into())))));
                }
                E::Cancel if online => {
                    let epoch = self.billing_epoch;
                    let (server, token, device) = (server.clone(), token.clone(), device.clone());
                    tasks.push(ui::in_thread(move || Message::BillingReply(epoch, B::Cancelled(crate::bot::cancel(&server, &token, &device)))));
                }
                E::Cancel => {
                    let epoch = self.billing_epoch;
                    tasks.push(Task::done(Message::BillingReply(epoch, B::Cancelled(Err(crate::bot::Trouble { status: 0, reason: "offline".into(), subscription: None })))));
                }
                E::Browse(url) => {
                    if payment_url(&url) {
                        crate::links::open(&url);
                    }
                }
                E::Remember(email) => {
                    self.settings.billing_email = email;
                    let _ = self.settings.save();
                }
                _ => {}
            }
        }
        if waited && !self.billing.waiting() && self.billing.subscription().is_some_and(|held| held.access) {
            let done = self.words.t("billing-thanks");
            self.announce(notices::Mark::Done, done, String::new(), String::new(), String::new(), notices::Link::None);
        }
        Task::batch(tasks)
    }

    pub(super) fn donate_task(&self) -> Task<Message> {
        if !self.settings.donate_replays || self.settings.token.is_empty() {
            return Task::none();
        }
        let plays: Vec<crate::donate::Play> = self
            .entries()
            .iter()
            .filter(|entry| !crate::mixed::is_shared(&entry.path))
            .map(|entry| crate::donate::Play { path: entry.path.clone(), hash: entry.replay_hash.clone() })
            .collect();
        if plays.is_empty() {
            return Task::none();
        }
        let (server, token, device) = (self.settings.server.clone(), self.settings.token.clone(), self.settings.device.clone());
        let task = ui::streamed(move |push| {
            let _ = crate::donate::give(&server, &token, &device, &plays, &crate::donate::ledger(), |count| {
                push(count);
            });
        })
        .map(Message::Donated);
        self.for_account(task)
    }

    pub(super) fn handle_billing(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Billing(message) => return self.billing_step(message),
            Message::BillingReply(epoch, message) => {
                if epoch != self.billing_epoch || self.settings.token.is_empty() {
                    return Task::none();
                }
                match &message {
                    crate::billing::Message::Status(_) => self.billing_status_pending = false,
                    crate::billing::Message::Plans(_) => self.billing_plans_pending = false,
                    crate::billing::Message::Worn(_) => self.title_pending = false,
                    _ => {}
                }
                return self.billing_step(message);
            }
            _ => unreachable!("message routed to the wrong main screen handler"),
        }
    }
}
