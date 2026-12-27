//! A response may finish after a sign-out, a new pin, or a switch back
//! to the same group. Only the generation which issued it can consume it.
use super::*;

impl Main {
    pub(crate) fn for_account(&self, task: Task<Message>) -> Task<Message> {
        let epoch = self.account_epoch;
        task.map(move |reply| Message::AccountReply(epoch, Box::new(reply)))
    }

    pub(super) fn for_group(&self, task: Task<Message>) -> Task<Message> {
        let epoch = self.group_epoch;
        task.map(move |reply| Message::GroupReply(epoch, Box::new(reply)))
    }

    pub(super) fn profile_files(&self) -> Option<crate::dossier_cache::CommunityFiles> {
        (self.signed_in() && !self.gallery).then(|| {
            crate::dossier_cache::CommunityFiles::new(
                &crate::sources::own_root(),
                &self.settings,
                self.community_chat(),
            )
        })
    }

    pub(super) fn board_chat(&self) -> Option<i64> {
        self.community_chat()
            .or_else(|| self.community.as_ref()?.chat)
    }

    pub(super) fn forget_account(&mut self) {
        self.account_epoch = self.account_epoch.wrapping_add(1);
        self.account = None;
        self.linked_osu_name = None;
        self.avatar = None;
        self.chats.clear();
        self.chat_faces.clear();
        self.pin = None;
        self.pinning = false;
        self.settings.chat_id = None;
        self.settings.chat_title.clear();
        self.everyone.clear();
        self.everyone_tries = 0;
        self.osu_card = None;
        self.osu_asked = None;
        self.qr = None;
        self.worn.clear();
        self.sending = None;
        crate::worker::stop();
        crate::donate::allow(false);
        self.worker_running = false;
        self.worker_step = None;
        self.worker_last = None;
        self.farm = None;
        self.history_running = false;
        self.history_at = None;
        self.overlay_send = None;
        self.pools.publications.clear();
        self.pools.pub_previews.clear();
        self.pools.catalogue_loading_pools = false;
        self.pools.catalogue_loading_cols = false;
        self.pools.catalogue_error_pools = None;
        self.pools.catalogue_error_cols = None;
        self.pools.publishing = false;
        self.witness.pending = 0;
        self.reset_shared_account();
        self.settings.duel_running = None;
        self.duels = Box::default();
        self.duel_link = None;
        self.duel_cursor = None;
        self.duel_preview = None;
        self.duel_song = None;
        self.duel_sounds = None;
        self.duel_engine = None;
        self.duel_leaving = false;
        self.duel_left = false;
        if let Some(control) = &self.witness_control {
            control.stream_cursor(None);
        }
        // Roles, drafts and pending requests belong to the previous account.
        self.desk = Box::new(crate::desk_screen::State {
            folded: self.settings.desk_folded.iter().cloned().collect(),
            ..Default::default()
        });
        if self.community_section == crate::community_screen::Section::Balance {
            self.community_section = crate::community_screen::Section::Feed;
        }
        self.overlay_avatar = None;
        self.forget_group();
        self.overlay_dressed();
    }

    fn forget_group(&mut self) {
        self.group_epoch = self.group_epoch.wrapping_add(1);
        self.feed_request = self.feed_request.wrapping_add(1);
        self.community = None;
        self.community_card = None;
        self.community_person = None;
        self.community_reading = None;
        self.release_reading_pictures();
        self.kept_pictures.community.clear();
        self.person_fade = Animation::new(false);
        self.read_fade = Animation::new(false);
        self.score_pick = None;
        self.people_cards.clear();
        self.people_asked.clear();
        self.dossier_cache.clear();
        self.people_dossiers.clear();
        self.compare.clear();
        self.compare_pool.clear();

        self.map_boards.clear();
        self.map_boards_waiting.clear();
        self.map_boards_failed.clear();
        self.map_boards_fresh.clear();
        self.overlay_map.clear();
        if let Some(control) = &self.witness_control {
            control.dress(|extras| extras.places = None);
        }

        self.live_shown = LIVE_FIRST;
        self.feed_open.clear();
        self.feed_held.clear();
        self.feed_fold_at.clear();
        self.feed_arrivals = Default::default();
        self.feed_leaving = Default::default();
        self.feed_pictures = Default::default();
        self.feed_rows = crate::chronicle::FEED_PAGE;
        self.feed_offset = 0.0;
        self.people_offset = 0.0;
        self.community_fetch = crate::community_screen::Fetch::Loading;
        self.community_asked = None;
        self.friends_asked = None;
        self.card_asked = None;
        self.refresh_asked = false;
        self.refresh_answered = None;
        self.notice_kept = None;
        self.notice_fade.go_mut(false, Instant::now());
        self.remerge();
    }

    pub(super) fn group_changed(&mut self, before: Option<i64>) -> Task<Message> {
        if self.community_chat() == before {
            return Task::none();
        }
        let visible = self.community.is_some() || self.overlay == Overlay::Community;
        self.forget_group();
        self.sync_dossiers();
        if !visible || !self.signed_in() || self.gallery {
            return Task::none();
        }
        self.community = Some(self.first_community());
        Task::batch([self.community_task(true), self.community_pictures_task()])
    }
}
