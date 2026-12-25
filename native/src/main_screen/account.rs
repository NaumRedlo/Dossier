use super::*;
use iced::widget::column;

impl Main {
    pub(super) fn linked_osu_username(&self) -> Option<&str> {
        let me = self.account.as_ref()?;
        // /render/me switches to the Telegram display name once Telegram is linked.
        if !me.telegram {
            return Some(me.name.trim()).filter(|name| !name.is_empty());
        }
        let player = me.player?;
        let profile = self.community.as_ref().and_then(|catalog| catalog.you())
            .filter(|person| person.player == Some(player)).map(|person| person.name.as_str());
        let fetched = self.linked_osu_name.as_ref().filter(|(id, _)| *id == player).map(|(_, name)| name.as_str());
        profile.into_iter().chain(fetched).map(str::trim).find(|name| !name.is_empty())
    }

    pub(super) fn linked_osu_task(&self) -> Task<Message> {
        if self.gallery || !self.signed_in() || self.overlay != Overlay::Settings || self.linked_osu_username().is_some() {
            return Task::none();
        }
        let Some(id) = self.account.as_ref().and_then(|me| me.player) else {
            return Task::none();
        };
        let (server, token, device) = (self.settings.server.clone(), self.settings.token.clone(), self.settings.device.clone());
        self.for_account(ui::in_thread(move || {
            let name = bot::player(&server, &token, &device, id).ok()
                .filter(|profile| profile.person.player == Some(id))
                .map(|profile| profile.person.name).unwrap_or_default();
            Message::LinkedOsuName(id, name)
        }))
    }

    pub(super) fn ask_who(&self) -> Task<Message> {
        if self.settings.token.is_empty() {
            return Task::none();
        }
        let (server, token, name) = (self.settings.server.clone(), self.settings.token.clone(), self.settings.device.clone());
        self.for_account(ui::in_thread(move || Message::Known(bot::me(&server, &token, &name))))
    }

    pub(super) fn drop_events(&mut self) {
        self.events_link = None;
        self.events_for = None;
        self.events_on = false;
        self.events_turn += 1;
    }

    pub(super) fn hear_events(&mut self) -> Task<Message> {
        let wanted = (self.settings.server.clone(), self.settings.token.clone());
        if self.events_for.as_ref() == Some(&wanted) {
            return Task::none();
        }
        self.drop_events();
        let (link, stopping) = crate::events::link();
        self.events_link = Some(std::sync::Arc::new(link));
        self.events_for = Some(wanted);
        let turn = self.events_turn;
        let account = crate::duels::Account { server: self.settings.server.clone(), token: self.settings.token.clone(), device: self.settings.device.clone() };
        ui::streamed(move |push: &mut dyn FnMut(Message) -> bool| {
            crate::events::run(&account, &stopping, &mut |heard| push(Message::Events(turn, heard)));
        })
    }

    pub fn signed_in(&self) -> bool {
        !self.settings.token.is_empty()
    }

    pub fn has_telegram(&self) -> bool {
        self.signed_in() && self.account.as_ref().is_some_and(|me| me.telegram)
    }

    pub(super) fn sign_in_layer(&self) -> Element<'_, Message> {
        if matches!(self.pairing, Pairing::Idle) {
            return Space::new().width(Length::Fill).height(Length::Fill).into();
        }
        let w = &self.words;
        let linking = self.signed_in();
        let (title, how) = if linking { ("link-telegram", "link-telegram-how") } else { ("sign-in", "sign-in-how") };
        let mut left = column![ui::title(w.t(title)), ui::why(w.t(how))].spacing(6).width(Length::Fill);
        match &self.pairing {
            Pairing::Linking { code, .. } => {
                left = left.push(container(text(code.clone()).font(theme::MONO_BOLD).size(26.0).color(ui::faded(INK))).padding(Padding::ZERO.top(12.0)));
                left = left.push(container(ui::mono_small(w.t("waiting-confirm"), MUTED)).padding(Padding::ZERO.top(10.0)));
            }
            Pairing::Waiting { .. } => {}
            Pairing::Unavailable => {
                left = left.push(container(ui::cap(w.t("no-pairing-yet"))).padding(Padding::ZERO.top(12.0)));
            }
            _ => {
                left = left.push(container(ui::mono_small(w.t("asking-bot"), MUTED)).padding(Padding::ZERO.top(12.0)));
            }
        }
        let mut sides = row![left].spacing(24).align_y(iced::Top);
        if let (Some(qr), Pairing::Linking { .. }) = (&self.qr, &self.pairing) {
            sides = sides.push(ui::qr(qr));
        }
        let waiting = matches!(self.pairing, Pairing::Linking { .. });
        let bottom = if linking {
            row![ui::primary(w.t("open-telegram"), waiting.then_some(Message::OpenTelegram)),
                 ui::quiet(w.t("copy-link"), waiting.then_some(Message::CopyLink))]
        } else {
            row![ui::primary(w.t("sign-in-osu"), (!matches!(self.pairing, Pairing::Opening)).then_some(Message::OpenOsu))]
        }.spacing(4).align_y(iced::Center);
        let bottom = bottom
            .push(ui::grow())
            .push(ui::quiet(w.t(if linking { "later-word" } else { "later" }), Some(Message::LaterSignIn)));
        let card = ui::sheet(sides.into(), Some(bottom.into()));
        stack![
            mouse_area(ui::veil(theme::SCRIM)).on_press(Message::LaterSignIn),
            container(container(card).width(theme::COLUMN).padding(Padding::ZERO.top(180.0)))
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill),
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    pub(super) fn chats_task(&self) -> Task<Message> {
        if self.settings.token.is_empty() || !self.chats.is_empty() {
            return Task::none();
        }
        let (server, token, name) = (self.settings.server.clone(), self.settings.token.clone(), self.settings.device.clone());
        let chats = ui::in_thread(move || Message::Chats(crate::bot::chats(&server, &token, &name).unwrap_or_default()));
        Task::batch([self.for_account(chats), self.pin_task()])
    }

    pub(super) fn community_chat(&self) -> Option<i64> {
        self.pin.as_ref().and_then(|pin| pin.chat).or(self.settings.chat_id).filter(|id| *id < 0)
    }

    pub(super) fn menu_head(&self) -> Element<'_, Message> {
        use crate::billing;
        let w = &self.words;
        let animate_badge = self.menu_open.value() && !self.billing.shown && self.can_animate_badge();
        let name = self.account.as_ref().map(|a| a.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| self.settings.linked_as.trim_start_matches('@').to_owned());
        let handle = self.account.as_ref().map(|a| a.username.clone()).filter(|u| !u.is_empty()).map(|u| format!("@{u}"));
        let (title, under) = if self.signed_in() {
            let chat = self.chat_name();
            let mut under = handle.unwrap_or(if chat == "—" { w.t("linked-status") } else { chat });
            if let Some(me) = self.account.as_ref().filter(|me| me.telegram && me.telegram_id != 0) {
                under = format!("{under}  ID {}", me.telegram_id);
            }
            (if name.is_empty() { w.t("signed-in") } else { name }, under)
        } else {
            (w.t("not-signed-in"), w.t("stays-here"))
        };
        let mut top = row![
            self.circle(48.0, false),
            {
                let worn = self.billing.badge().filter(|_| self.signed_in());
                let name_ink = worn
                    .filter(|badge| badge.show_badge && badge.tier.rank.is_some())
                    .map_or(INK, |badge| crate::badge::name_colour(badge.tier.rank, badge.stage));
                let mut named = row![text(title).font(theme::SANS_SEMI).size(17.0).wrapping(text::Wrapping::None).color(ui::faded(name_ink))].spacing(5).align_y(iced::Center);
                if let Some(badge) = worn.filter(|badge| badge.active && badge.show_badge) {
                    named = named.push(crate::badge::shimmering(badge.tier.rank, badge.stage, 20.0, animate_badge));
                }
                let mut lines = column![named].spacing(3).width(Length::Fill);
                if let Some(badge) = worn.filter(|badge| badge.active && badge.show_title && !badge.title.name.is_empty()) {
                    lines = lines.push(text(billing::tier_name(&badge.title.name, w)).font(theme::SANS_SEMI).size(12.5).wrapping(text::Wrapping::None).color(ui::faded(crate::badge::title_colour(badge.title.rank, badge.stage))));
                }
                let lines = lines.push(ui::mono_small(under, MUTED));
                match self.online.filter(|_| self.signed_in()) {
                    Some(online) => lines.push(ui::mono_small(w.n("online-now", u64::from(online)), MUTED)),
                    None => lines,
                }
            },
        ]
        .spacing(14)
        .align_y(iced::Center);
        let donate = || -> Element<'_, Message> {
            let k = ui::fade();
            let rule = container(Space::new().width(Length::Fill).height(1.0)).style(move |_| container::Style {
                background: Some(iced::Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.06 * k))),
                ..container::Style::default()
            });
            let line = row![
                crate::glyphs::glyph(crate::glyphs::Icon::Heart, 14.0, ACCENT),
                container(text(w.t("donate-title")).font(theme::SANS).size(14.0).color(ui::faded(MUTED))).width(Length::Fill),
                billing::outlined(w.t("donate-action"), Some(Message::OpenDonate)),
            ]
            .spacing(10)
            .align_y(iced::Center);
            column![rule, line].spacing(14).into()
        };
        if !self.signed_in() {
            top = top.push(ui::primary(w.t("sign-in"), Some(Message::SignIn)));
            return container(column![top, donate()].spacing(16)).padding(22).into();
        }
        top = top.push(ui::link(w.t("sign-out"), Message::SignOut));
        let open = Message::Billing(billing::Message::Open);
        let mut lines = column![top].spacing(16);
        match self.billing.subscription() {
            Some(held) if held.access => {
                let (said, ink, fill) = billing::badge(held, w);
                let k = ui::fade();
                let badge = container(text(said).font(theme::SANS_SEMI).size(12.5).color(ui::faded(ink)))
                    .padding([3, 10])
                    .style(move |_| container::Style { background: Some(iced::Background::Color(Color { a: fill.a * k, ..fill })), border: iced::Border { radius: 12.0.into(), ..iced::Border::default() }, ..container::Style::default() });
                let mut head = row![crate::badge::shimmering(Some(self.billing.rank_of(&held.plan)), self.billing.stage(), 22.0, animate_badge), text(billing::plan_name_for(&held.plan, w)).font(theme::SANS_SEMI).size(20.0).color(ui::faded(INK)), badge, ui::grow()].spacing(10).align_y(iced::Center);
                let left = billing::left(held, self.now_unix);
                if let Some((days, _)) = left {
                    head = head.push(text(w.n("billing-days", days as u64)).font(theme::MONO_BOLD).size(13.0).color(ui::faded(INK)));
                }
                lines = lines.push(head);
                if let Some((_, fraction)) = left {
                    lines = lines.push(billing::bar(fraction, if held.state == "active" { theme::NOTICE_SUCCESS } else { theme::NOTICE_INFO }));
                }
                let date = billing::until(held, w, self.now_unix);
                let lifetime = held.plan.periodicity == "LIFETIME" && date.is_empty();
                let told = match (held.state == "active", date.is_empty(), lifetime) {
                    (true, true, true) => w.t("billing-lifetime"),
                    (true, true, false) => w.t("billing-renews-plain"),
                    (false, true, _) => w.t("billing-ends-plain"),
                    (active, false, _) => w.with(if active { "billing-paid-until" } else { "billing-ends" }, &[("date", date)]),
                };
                lines = lines.push(row![container(text(told).font(theme::SANS).size(14.0).color(ui::faded(INK))).width(Length::Fill), billing::outlined(w.t("billing-manage"), Some(open))].spacing(10).align_y(iced::Center));
            }
            _ => {
                let (said, tone) = billing::line(&self.billing, w, self.now_unix);
                let action = if self.billing.waiting() { billing::outlined(w.t("billing-manage"), Some(open)) } else { ui::primary(w.t("billing-subscribe"), Some(open)) };
                lines = lines.push(row![container(text(said).font(theme::SANS_SEMI).size(16.0).color(ui::faded(if tone == billing::Tone::Bad { ACCENT } else { INK }))).width(Length::Fill), action].spacing(10).align_y(iced::Center));
            }
        }
        lines = lines.push(donate());
        container(lines).padding(22).into()
    }

    pub(super) fn handle_account(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::SignIn => {
                self.menu = None;
                self.menu_open = Animation::new(false).duration(MENU_OPEN).easing(crate::motion::CURVE);
                if self.signed_in() || matches!(self.pairing, Pairing::Asking | Pairing::Waiting { .. }) {
                    return Task::none();
                }
                self.pairing = Pairing::Asking;
                let server = self.settings.server.clone();
                let name = self.settings.device.clone();
                self.for_account(ui::in_thread(move || Message::PairAsked(bot::pair(&server, &name).map(|p| (p.code, p.osu)))))
            }
            Message::PairAsked(_) if !matches!(self.pairing, Pairing::Asking | Pairing::Opening) => Task::none(),
            Message::TelegramAsked(_) if !matches!(self.pairing, Pairing::Asking) => Task::none(),
            Message::PairAsked(Ok((code, osu))) => {
                let open = matches!(self.pairing, Pairing::Opening);
                self.pairing = if osu && !code.is_empty() { Pairing::Waiting { code } } else { Pairing::Unavailable };
                if open && matches!(self.pairing, Pairing::Waiting { .. }) {
                    Task::done(Message::OpenOsu)
                } else {
                    Task::none()
                }
            }
            Message::OpenOsu => match &self.pairing {
                Pairing::Asking => {
                    self.pairing = Pairing::Opening;
                    Task::none()
                }
                Pairing::Unavailable => {
                    let task = self.update(Message::SignIn);
                    self.pairing = Pairing::Opening;
                    task
                }
                Pairing::Waiting { code } => {
                    if !crate::links::open(&bot::osu_link(&self.settings.server, code)) {
                        self.pairing = Pairing::Unavailable;
                    }
                    Task::none()
                }
                _ => Task::none(),
            },
            Message::LinkTelegram => {
                self.menu = None;
                if !self.signed_in() {
                    return self.update(Message::SignIn);
                }
                if self.has_telegram() || !matches!(self.pairing, Pairing::Idle) {
                    return Task::none();
                }
                self.pairing = Pairing::Asking;
                let (server, token, name) = (self.settings.server.clone(), self.settings.token.clone(), self.settings.device.clone());
                self.for_account(ui::in_thread(move || Message::TelegramAsked(bot::link_telegram(&server, &token, &name).map(|p| (p.code, p.link)).map_err(|e| e.to_string()))))
            }
            Message::TelegramAsked(Ok((code, link))) => {
                self.qr = crate::first_run::qr_for(&link);
                self.pairing = Pairing::Linking { code: bot::pretty(&code), link };
                Task::none()
            }
            Message::TelegramAsked(Err(_)) => {
                self.pairing = Pairing::Unavailable;
                Task::none()
            }
            Message::PairAsked(Err(_)) => {
                self.pairing = Pairing::Unavailable;
                Task::none()
            }
            Message::PresenceTick => {
                if self.settings.token.is_empty() || self.gallery {
                    return Task::none();
                }
                let events = self.hear_events();
                if self.presence_pending || self.events_on {
                    return events;
                }
                self.presence_pending = true;
                let (server, token, name) = (self.settings.server.clone(), self.settings.token.clone(), self.settings.device.clone());
                Task::batch([events, ui::in_thread(move || Message::PresenceAnswered(bot::presence(&server, &token, &name)))])
            }
            Message::Events(turn, _) if turn != self.events_turn => Task::none(),
            Message::Events(_, heard) => {
                use crate::events::{Heard, Topic};
                let home = self.overlay == Overlay::Community && self.community_section == crate::community_screen::Section::Duels && self.duels.duel.is_none();
                let mut tasks = Vec::new();
                let changed = match heard {
                    Heard::Connected(online) => {
                        self.events_on = true;
                        self.online = Some(online);
                        true
                    }
                    Heard::Lost(_) => {
                        self.events_on = false;
                        false
                    }
                    Heard::Online(online) => {
                        self.online = Some(online);
                        false
                    }
                    Heard::Changed(Topic::Duels) => true,
                    Heard::Changed(Topic::Live) => {
                        if self.overlay == Overlay::Community && self.community_section != crate::community_screen::Section::Duels {
                            tasks.push(self.community_task_live());
                        }
                        home
                    }
                };
                if changed {
                    tasks.push(self.update(Message::Community(crate::community_screen::Message::Duels(crate::duels_screen::Message::Changed))));
                }
                Task::batch(tasks)
            }
            Message::PresenceAnswered(result) => {
                self.presence_pending = false;
                if let Ok(Some(online)) = result {
                    self.online = Some(online);
                }
                Task::none()
            }
            Message::Poll => match &self.pairing {
                Pairing::Waiting { code, .. } => {
                    let server = self.settings.server.clone();
                    let code = bot::tidy(code);
                    self.for_account(ui::in_thread(move || Message::Polled(bot::paired(&server, &code))))
                }
                Pairing::Linking { .. } => self.ask_who(),
                _ => Task::none(),
            },
            Message::Polled(_) if !matches!(self.pairing, Pairing::Waiting { .. }) => Task::none(),
            Message::Polled(Ok(Paired::Linked { token, who })) => {
                self.reset_billing();
                self.forget_account();
                self.settings.token = token;
                self.sync_dossiers();
                self.settings.linked_as = who;
                let _ = self.settings.save();
                self.pairing = Pairing::Idle;
                Task::batch([self.ask_who(), self.billing_asks(false)])
            }
            Message::Polled(Ok(Paired::Gone)) | Message::Polled(Err(Refused::NotThere)) => {
                self.pairing = Pairing::Idle;
                self.update(Message::SignIn)
            }
            Message::Polled(_) => Task::none(),
            Message::OpenTelegram => {
                if let Pairing::Linking { link, .. } = &self.pairing {
                    crate::links::open(link);
                }
                Task::none()
            }
            Message::CopyLink => match &self.pairing {
                Pairing::Linking { link, .. } => iced::clipboard::write(link.clone()),
                _ => Task::none(),
            },
            Message::OpenDonate => {
                self.menu_open = self.menu_open.clone().go(false, self.now);
                let _ = crate::links::open("https://app.lava.top/naumredlo?tabId=donate");
                Task::none()
            }
            Message::LaterSignIn => {
                if !self.signed_in() { self.account_epoch = self.account_epoch.wrapping_add(1); }
                self.pairing = Pairing::Idle;
                Task::none()
            }
            Message::SignOut => {
                self.reset_billing();
                self.settings.token.clear();
                self.drop_events();
                self.pairing = Pairing::Idle;
                self.forget_account();
                self.settings.linked_as.clear();
                if !self.gallery { let _ = self.settings.save(); }
                self.menu = None;
                self.menu_open = Animation::new(false).duration(MENU_OPEN).easing(crate::motion::CURVE);
                if self.overlay == Overlay::Community && !self.gallery {
                    return self.update(Message::Show(Overlay::None));
                }
                Task::none()
            }
            Message::LinkedOsuName(id, name) => {
                if self.signed_in() && self.account.as_ref().and_then(|me| me.player) == Some(id) && !name.trim().is_empty() {
                    self.linked_osu_name = Some((id, name));
                }
                Task::none()
            }
            Message::Known(Ok(me)) => {
                let wants_avatar = me.avatar;
                let said = if me.username.is_empty() { me.name.clone() } else { format!("@{}", me.username) };
                if !said.is_empty() && self.settings.linked_as != said {
                    self.settings.linked_as = said;
                    let _ = self.settings.save();
                }
                if matches!(self.pairing, Pairing::Linking { .. }) && me.telegram {
                    self.pairing = Pairing::Idle;
                    self.chats.clear();
                    let words = self.words.t("telegram-linked");
                    self.say(words);
                }
                let no_telegram = !me.telegram;
                let chats = if me.telegram { self.chats_task() } else { Task::none() };
                if !wants_avatar { self.avatar = None; }
                self.account = Some(me);
                self.offer_shared_source();
                let feed = if no_telegram && self.overlay == Overlay::Community { self.community_task(true) } else { Task::none() };
                let inbox = Task::batch([self.inbox_task(true), self.replays_state_task(), self.replays_sync_task(true), chats, feed, self.linked_osu_task()]);
                if !wants_avatar {
                    return inbox;
                }
                let (server, token, name) = (self.settings.server.clone(), self.settings.token.clone(), self.settings.device.clone());
                Task::batch([
                    inbox,
                    self.for_account(ui::in_thread(move || {
                        let bytes = bot::avatar(&server, &token, &name).ok();
                        Message::Avatar(bytes.and_then(|b| decoded_bytes(&b, AVATAR_SIDE)))
                    })),
                ])
            }
            Message::Known(Err(_)) => Task::none(),
            Message::Avatar(handle) => {
                self.avatar = handle;
                Task::none()
            }
            Message::Chats(chats) => {
                let wanted: Vec<i64> = chats.iter().filter(|chat| chat.photo && !self.chat_faces.contains_key(&chat.id)).map(|chat| chat.id).collect();
                self.chats = chats;
                let named = self.settings.chat_id.and_then(|id| self.chats.iter().find(|chat| chat.id == id)).map(|chat| chat.title.clone());
                if let Some(title) = named.filter(|title| *title != self.settings.chat_title) {
                    self.settings.chat_title = title;
                    let _ = self.settings.save();
                }
                if wanted.is_empty() {
                    return Task::none();
                }
                let (server, token, name) = (self.settings.server.clone(), self.settings.token.clone(), self.settings.device.clone());
                self.for_account(ui::streamed(move |push| {
                    for id in wanted {
                        let handle = crate::bot::chat_avatar(&server, &token, &name, id)
                            .ok()
                            .and_then(|bytes| decoded_bytes(&bytes, AVATAR_SIDE));
                        if !push(Message::ChatFace(id, handle)) {
                            return;
                        }
                    }
                }))
            }
            Message::ChatFace(id, handle) => {
                if let Some(handle) = handle {
                    self.chat_faces.insert(id, handle);
                }
                Task::none()
            }
            _ => unreachable!("message routed to the wrong main screen handler"),
        }
    }
}
