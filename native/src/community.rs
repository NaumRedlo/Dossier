use iced::Color;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Rarity {
    Common,
    Uncommon,
    Rare,
    Epic,
    Legendary,
    Mythic,
    Anomaly,
}

impl Rarity {
    pub const ALL: [Rarity; 7] = [Rarity::Common, Rarity::Uncommon, Rarity::Rare, Rarity::Epic, Rarity::Legendary, Rarity::Mythic, Rarity::Anomaly];

    pub fn colour(self) -> Color {
        let (r, g, b) = match self {
            Rarity::Common => (158, 158, 158),
            Rarity::Uncommon => (76, 175, 80),
            Rarity::Rare => (66, 165, 245),
            Rarity::Epic => (171, 71, 188),
            Rarity::Legendary => (255, 179, 0),
            Rarity::Mythic => (229, 57, 53),
            Rarity::Anomaly => (38, 198, 218),
        };
        Color::from_rgb8(r, g, b)
    }

    pub fn key(self) -> &'static str {
        match self {
            Rarity::Common => "rarity-common",
            Rarity::Uncommon => "rarity-uncommon",
            Rarity::Rare => "rarity-rare",
            Rarity::Epic => "rarity-epic",
            Rarity::Legendary => "rarity-legendary",
            Rarity::Mythic => "rarity-mythic",
            Rarity::Anomaly => "rarity-anomaly",
        }
    }

    pub fn of(said: &str) -> Rarity {
        match said {
            "uncommon" => Rarity::Uncommon,
            "rare" => Rarity::Rare,
            "epic" => Rarity::Epic,
            "legendary" => Rarity::Legendary,
            "mythic" => Rarity::Mythic,
            "anomaly" | "secret" => Rarity::Anomaly,
            _ => Rarity::Common,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Title {
    pub code: String,
    pub rarity: Rarity,
    pub name: [String; 2],
    pub about: [String; 2],
    pub target: u32,
}

impl Title {
    pub fn name(&self, lang: crate::lang::Lang) -> &str {
        &self.name[usize::from(lang == crate::lang::Lang::Ru)]
    }

    pub fn about(&self, lang: crate::lang::Lang) -> &str {
        &self.about[usize::from(lang == crate::lang::Lang::Ru)]
    }
}

const STAGED_TITLES: &[(&str, Rarity, &str, &str, &str, &str)] = &[
    ("registered", Rarity::Common, "It's Nice to Meet You", "Приятно познакомиться", "Sign up with the bot.", "Зарегистрируйтесь в боте."),
    ("graveyard", Rarity::Common, "Necrotourist", "Некротурист", "Play a map with Graveyard status.", "Сыграйте карту со статусом Graveyard."),
    ("account_2y", Rarity::Common, "Citizen of Record", "Учтённый гражданин", "Have an account older than 2 years.", "Имейте аккаунт старше 2 лет."),
    ("daily_report", Rarity::Common, "Daily Report", "Ежедневный отчёт", "Play 10 ranked maps in a day.", "Сыграйте 10 Ranked-карт за день."),
    ("wysi", Rarity::Uncommon, "WYSI", "WYSI", "Get a combo containing the number 727.", "Наберите комбо, содержащее число 727."),
    ("broken_record", Rarity::Uncommon, "On repeat!", "На повторе!", "Play one map 20 times.", "Сыграйте одну карту 20 раз."),
    ("masks_5", Rarity::Uncommon, "Wardrobe of Masks", "Ведущий маскарада", "Play maps with 5 different mods.", "Сыграйте карты с 5 разными модами."),
    ("s_50", Rarity::Uncommon, "Serial Performer", "Серийный исполнитель", "Earn 50 S-ranks.", "Получите 50 рангов S."),
    ("archaeologist", Rarity::Uncommon, "Archaeologist", "Археолог", "Pass a map ranked 12 years ago or earlier.", "Пройдите карту, ставшую Ranked 12 лет назад или ранее."),
    ("ss_100", Rarity::Rare, "Five Collector", "Отличник", "Earn 100 SS ranks.", "Получите 100 рангов SS."),
    ("combo_2000", Rarity::Rare, "Hardy", "Выносливый", "Get a 2000 combo or above on one score.", "Наберите комбо 2000 и больше за одну игру."),
    ("ministry_accuracy", Rarity::Rare, "Ministry of Accuracy", "Министерство Точности", "Finish 10 maps in a row with 98%+ accuracy.", "Завершите 10 карт подряд с точностью 98% и выше."),
    ("heavy_hand", Rarity::Epic, "Heavy Hand", "Крепкая рука", "FC a map from 5* with AR 10.3 and above.", "Сделайте FC карты от 5* с AR 10.3 и выше."),
    ("fc_bpm_210", Rarity::Epic, "Rapid Fire", "Скорострел", "FC a map from 6* at 240 BPM or more.", "Сделайте FC карты от 6* при 240 BPM и больше."),
    ("archivist", Rarity::Epic, "Archivist", "Архивариус", "Hold the highest ranked score in the chat.", "Удерживайте наибольшее число рейтинговых очков в беседе."),
    ("streak_30d", Rarity::Epic, "Sleepless Watch", "Бессонная вахта", "Stay active 30 days in a row.", "Сохраняйте активность 30 дней подряд."),
    ("ss_hdfl_5", Rarity::Legendary, "Tunnel Vision", "Туннельное зрение", "Get an SS on a map from 5* with HDFL.", "Получите SS на карте от 5* с HDFL."),
    ("sr_10", Rarity::Legendary, "Double Digit Threat", "Двузначная угроза", "Pass a map of 10* or harder.", "Пройдите карту сложностью 10* или выше."),
    ("hdhr_fc7", Rarity::Legendary, "Double Sentence", "Двойной приговор", "FC a map from 7* with HDHR.", "Сделайте FC карты от 7* с HDHR."),
    ("ss_8star", Rarity::Mythic, "The Machine", "Киборг", "Get an SS on a map from 8.5*.", "Получите SS на карте от 8.5*."),
    ("ss_streak_10", Rarity::Mythic, "Idealist", "Идеалист", "Get 5 SS ranks in a row on ranked maps from 5*.", "Получите 5 рангов SS подряд на Ranked-картах от 5*."),
    ("dejavu", Rarity::Anomaly, "Déjà Vu", "Дежавю", "Get the same score on two different maps.", "Наберите одинаковый счёт на двух разных картах."),
    ("combo_1984", Rarity::Anomaly, "1984", "1984", "Get exactly a 1984x combo.", "Наберите комбо ровно 1984x."),
    ("doublethink", Rarity::Anomaly, "Doublethink", "Двоемыслие", "SS an EZ map up to 2* and pass a map from 7*.", "Получите SS на карте с EZ до 2* и пройдите карту от 7*."),
    ("choke_95", Rarity::Anomaly, "Not This Time", "Попытка не пытка", "Break a full combo in the last 5% at 99% accuracy or above.", "Сорвите комбо в последних 5% при точности 99% и выше."),
];

fn staged_target(code: &str) -> u32 {
    match code {
        "s_50" => 50,
        "broken_record" => 20,
        "masks_5" => 5,
        "ss_100" => 100,
        "streak_30d" => 30,
        "ss_streak_10" => 5,
        "daily_report" => 10,
        "ministry_accuracy" => 10,
        _ => 1,
    }
}

pub fn staged_titles() -> Vec<Title> {
    STAGED_TITLES
        .iter()
        .map(|(code, rarity, en, ru, about_en, about_ru)| Title {
            code: (*code).to_owned(),
            rarity: *rarity,
            name: [(*en).to_owned(), (*ru).to_owned()],
            about: [(*about_en).to_owned(), (*about_ru).to_owned()],
            target: staged_target(code),
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Board {
    Pp,
    Accuracy,
    Plays,
    Hours,
    Score,
    HitsPerPlay,
}

impl Board {
    pub const ALL: [Board; 6] = [Board::Pp, Board::Accuracy, Board::Plays, Board::Hours, Board::Score, Board::HitsPerPlay];

    pub fn key(self) -> &'static str {
        match self {
            Board::Pp => "board-pp",
            Board::Accuracy => "board-accuracy",
            Board::Plays => "board-plays",
            Board::Hours => "board-hours",
            Board::Score => "board-score",
            Board::HitsPerPlay => "board-hits",
        }
    }

    pub fn short_key(self) -> &'static str {
        match self {
            Board::Pp => "board-short-pp",
            Board::Accuracy => "board-short-accuracy",
            Board::Plays => "board-short-plays",
            Board::Hours => "board-short-hours",
            Board::Score => "board-short-score",
            Board::HitsPerPlay => "board-short-hits",
        }
    }

    pub fn of(said: &str) -> Option<Board> {
        match said {
            "pp" => Some(Board::Pp),
            "accuracy" => Some(Board::Accuracy),
            "play_count" => Some(Board::Plays),
            "play_time" => Some(Board::Hours),
            "ranked_score" => Some(Board::Score),
            "hits_per_play" => Some(Board::HitsPerPlay),
            _ => None,
        }
    }

    pub fn value(self, person: &Person) -> f64 {
        match self {
            Board::Pp => f64::from(person.pp),
            Board::Accuracy => f64::from(person.accuracy),
            Board::Plays => f64::from(person.plays),
            Board::Hours => f64::from(person.hours),
            Board::Score => person.score as f64,
            Board::HitsPerPlay => f64::from(person.hits_per_play),
        }
    }

    pub fn index(self) -> usize {
        Board::ALL.iter().position(|board| *board == self).unwrap_or(0)
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Play {
    pub map: usize,
    pub pp: f32,
    pub accuracy: f32,
    pub mods: Vec<String>,
    pub grade: String,
    pub at: i64,
    pub full_combo: bool,
    pub combo: Option<u32>,
    pub max_combo: Option<u32>,
    pub stars: Option<f32>,
    pub counts: [Option<u32>; 4],
    pub id: Option<u64>,
    pub score: u64,
    pub pp_if: Option<f32>,
    pub witnessed: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Person {
    pub id: i64,
    pub name: String,
    pub country: String,
    pub pp: u32,
    pub rank: u32,
    pub accuracy: f32,
    pub plays: u32,
    pub hours: u32,
    pub score: u64,
    pub hits_per_play: f32,
    pub level: u32,
    pub ss: u32,
    pub s: u32,
    pub joined: i64,
    pub supporter: bool,
    pub support_level: u8,
    pub osu_id: Option<i64>,
    pub title: Option<String>,
    pub titles: Vec<String>,
    pub streak: u32,
    pub streak_best: u32,
    pub avatar: String,
    pub cover: String,
    pub moved: [i32; 6],
    pub gained: [f64; 6],
    pub was: [u32; 6],
    pub top: Vec<Play>,
    pub you: bool,
    pub app: bool,
    pub online: bool,
    pub player: Option<i64>,
    pub outside: bool,
    pub title_dates: std::collections::HashMap<String, i64>,
}

impl Person {
    pub fn initial(&self) -> String {
        self.name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MapRef {
    pub hash: String,
    pub line: String,
    pub set: Option<u64>,
    pub stars: Option<f32>,
    pub beatmap: Option<u64>,
}

impl MapRef {
    pub fn local(hash: String, line: String) -> MapRef {
        MapRef { hash, line, set: None, stars: None, beatmap: None }
    }

    pub fn card(&self) -> Option<String> {
        self.set.map(|set| format!("https://assets.ppy.sh/beatmaps/{set}/covers/card.jpg"))
    }

    pub fn cover(&self) -> Option<String> {
        self.set.map(|set| format!("https://assets.ppy.sh/beatmaps/{set}/covers/cover.jpg"))
    }

    pub fn sharp_cover(&self) -> Option<String> {
        self.set.map(|set| format!("https://assets.ppy.sh/beatmaps/{set}/covers/cover@2x.jpg"))
    }

    pub fn poster(&self) -> Option<String> {
        self.set.map(|set| poster_key(&format!("https://assets.ppy.sh/beatmaps/{set}/covers/cover.jpg")))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Render { accuracy: f32, mods: Vec<String> },
    TopPlay { pp: f32, place: u32, mods: Vec<String>, more: Play },
    Title(String),
    Climb { board: Board, from: u32, to: u32 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Happening {
    pub who: usize,
    pub kind: Kind,
    pub map: Option<usize>,
    pub at: i64,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct LivePlay {
    pub who: usize,
    pub map: usize,
    pub accuracy: f32,
    pub pp: f32,
    pub mods: Vec<String>,
    pub grade: String,
    pub at: i64,
    pub passed: bool,
    pub more: Play,
}

pub const CREATORS: [i64; 1] = [17_397_924];

pub fn creator(osu_id: Option<i64>) -> bool {
    osu_id.is_some_and(|id| CREATORS.contains(&id))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Friend {
    pub osu_id: Option<i64>,
    pub supporter: bool,
    pub support_level: u8,
    pub name: String,
    pub country: String,
    pub pp: u32,
    pub rank: u32,
    pub online: bool,
    pub seen: Option<i64>,
    pub avatar: String,
    pub cover: String,
}

impl Friend {
    pub fn initial(&self) -> String {
        self.name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default()
    }

    pub fn minutes_away(&self, now: i64) -> u32 {
        match (self.online, self.seen) {
            (true, _) => 0,
            (false, Some(seen)) => ((now - seen).max(60) / 60) as u32,
            (false, None) => u32::MAX,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Week {
    pub at: i64,
    pub pp: f64,
    pub accuracy: f64,
    pub plays: f64,
    pub hours: f64,
    pub rank: u32,
    pub country_rank: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Me {
    pub person: Person,
    pub recent: Vec<Play>,
    pub duels: [u32; 2],
    pub points: u32,
    pub title_dates: std::collections::HashMap<String, i64>,
    pub title_progress: std::collections::HashMap<String, u32>,
    pub history: Vec<Week>,
    pub activity: Vec<(i64, u32)>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Friends {
    Staged,
    Waiting,
    Need(String),
    Failed,
    Ready,
}

fn play_into(maps: &mut Vec<MapRef>, play: &wire::Play) -> Play {
    let line = play.map.line();
    let at = match maps.iter().position(|kept| kept.set == play.map.set && kept.line == line) {
        Some(at) => at,
        None => {
            maps.push(MapRef { hash: String::new(), line, set: play.map.set, stars: play.map.stars, beatmap: play.map.beatmap });
            maps.len() - 1
        }
    };
    if maps[at].beatmap.is_none() {
        maps[at].beatmap = play.map.beatmap;
    }
    Play {
        map: at,
        pp: play.pp,
        accuracy: play.accuracy,
        mods: play.mods.clone(),
        grade: play.grade.clone(),
        at: play.at.unwrap_or(0),
        full_combo: play.full_combo,
        combo: play.combo,
        max_combo: play.max_combo,
        stars: play.map.stars,
        counts: std::array::from_fn(|at| play.counts.get(at).copied().flatten()),
        id: play.id,
        score: play.score,
        pp_if: play.pp_if,
        witnessed: play.witnessed,
    }
}

fn person_into(maps: &mut Vec<MapRef>, said: &wire::Person) -> Person {
    Person {
    id: said.id,
    name: said.name.clone(),
    country: said.country.clone(),
    pp: said.pp,
    rank: said.rank,
    accuracy: said.accuracy,
    plays: said.plays,
    hours: said.hours,
    score: said.score,
    hits_per_play: said.hits_per_play,
    level: said.level,
    ss: said.ss,
    s: said.s,
    joined: said.joined.unwrap_or(0),
    supporter: said.supporter,
    support_level: said.support_level,
    osu_id: said.osu_id,
    title: said.title.clone().filter(|code| !code.is_empty()),
    titles: said.titles.clone(),
    streak: said.streak,
    streak_best: said.streak_best,
    avatar: said.avatar.clone(),
    cover: said.cover.clone(),
    moved: std::array::from_fn(|at| said.moved.get(at).copied().unwrap_or(0)),
    gained: std::array::from_fn(|at| said.gained.get(at).copied().unwrap_or(0.0)),
    was: std::array::from_fn(|at| said.was.get(at).copied().unwrap_or(0)),
    top: said.top.iter().map(|play| play_into(maps, play)).collect(),
    you: said.you,
    app: said.app,
    online: said.online,
    player: said.player,
    outside: said.outside,
    title_dates: said.earned.iter().filter_map(|(code, at)| at.map(|at| (code.clone(), at))).collect(),
    }
}

fn me_into(maps: &mut Vec<MapRef>, me: &wire::Me) -> Me {
    let title_dates: std::collections::HashMap<String, i64> = me.title_dates.iter().filter_map(|(code, at)| at.map(|at| (code.clone(), at))).collect();
    let mut person = person_into(maps, &me.person);
    person.title_dates = title_dates.clone();
    Me {
        person,
        recent: me.recent.iter().map(|play| play_into(maps, &play.play)).collect(),
        duels: [me.duels.first().copied().unwrap_or(0), me.duels.get(1).copied().unwrap_or(0)],
        points: me.points,
        title_dates,
        title_progress: me.title_progress.clone(),
        history: me.history.iter().map(|week| Week {
            at: week.at.unwrap_or(0),
            pp: week.pp,
            accuracy: week.accuracy,
            plays: week.plays,
            hours: week.hours,
            rank: week.rank,
            country_rank: week.country_rank,
        }).collect(),
        activity: me.activity.iter().filter_map(|day| crate::news::unix_of(&format!("{}T00:00:00Z", day.day)).map(|at| (at, day.n))).collect(),
    }
}

pub const BACKDROP: u32 = 720;
pub const COVER: u32 = 1400;
pub const POSTER: u32 = 721;
pub const POSTER_SHAPE: f32 = 1.45;

pub fn poster_key(url: &str) -> String {
    format!("poster:{url}")
}

pub fn fetched(key: &str) -> &str {
    key.strip_prefix("poster:").unwrap_or(key)
}

pub fn moscow_monday(now: i64) -> i64 {
    let day = (now + 3 * 3600).div_euclid(86_400);
    (day - (day + 3).rem_euclid(7)) * 86_400 - 3 * 3600
}

#[derive(Debug, Clone, PartialEq)]
pub struct Catalog {
    pub chat: Option<i64>,
    pub group: String,
    pub week: u32,
    pub week_began: i64,
    pub collecting: bool,
    pub people: Vec<Person>,
    pub base_people: usize,
    pub maps: Vec<MapRef>,
    pub feed: Vec<Happening>,
    pub live: Vec<LivePlay>,
    pub friends: Vec<Friend>,
    pub friends_state: Friends,
    pub titles: Vec<Title>,
    pub held: std::collections::HashMap<String, u32>,
    pub players: u32,
    pub me: Option<Me>,
    pub staged: bool,
}

impl Catalog {
    pub fn ranked(&self, board: Board) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.people.len()).collect();
        order.sort_by(|a, b| board.value(&self.people[*b]).total_cmp(&board.value(&self.people[*a])));
        order
    }

    pub fn in_group(&self, person: &Person) -> bool {
        !person.outside && (self.chat.is_some() || self.staged)
    }

    pub fn member_in_group(&self, at: usize) -> bool {
        self.people.get(at).is_some_and(|person| self.in_group(person))
    }

    /// One player's position without allocating or sorting an entire leaderboard.
    /// Equal values keep their input order, exactly like the stable sort in ranked.
    #[cfg(test)]
    pub(crate) fn position_on(&self, board: Board, at: usize) -> Option<usize> {
        let value = board.value(self.people.get(at)?);
        let ahead = self.people.iter().enumerate().filter(|(index, person)| {
            value.total_cmp(&board.value(person)).then_with(|| index.cmp(&at)).is_lt()
        }).count();
        Some(ahead + 1)
    }

    /// One group member's standing and group size, excluding server-only outsiders.
    pub(crate) fn group_position_on(&self, board: Board, at: usize) -> Option<(usize, usize)> {
        if !self.member_in_group(at) {
            return None;
        }
        let target = self.people.get(at)?;
        let value = board.value(target);
        let mut ahead = 0usize;
        let mut total = 0usize;
        for (index, person) in self.people.iter().enumerate() {
            if person.outside {
                continue;
            }
            total += 1;
            if value.total_cmp(&board.value(person)).then_with(|| index.cmp(&at)).is_lt() {
                ahead += 1;
            }
        }
        Some((ahead + 1, total))
    }

    pub fn marked(&mut self, everyone: &[wire::Person]) {
        for person in &mut self.people {
            let said = everyone.iter().find(|said| match (person.player, said.player) {
                (Some(ours), Some(theirs)) => ours == theirs,
                _ => person.name.trim().eq_ignore_ascii_case(said.name.trim()),
            });
            if let Some(said) = said {
                person.app = said.app;
                person.online = said.online;
            }
        }
    }

    pub fn welcome(&mut self, everyone: &[wire::Person]) {
        self.people.truncate(self.base_people);
        self.marked(everyone);
        let here = |said: &wire::Person| {
            self.people.iter().any(|person| match (person.player, said.player) {
                (Some(ours), Some(theirs)) => ours == theirs,
                _ => person.name.trim().eq_ignore_ascii_case(said.name.trim()),
            })
        };
        let joining: Vec<wire::Person> = everyone.iter().filter(|said| !here(said)).cloned().collect();
        for said in &joining {
            let mut person = person_into(&mut self.maps, said);
            person.outside = true;
            self.people.push(person);
        }
    }

    pub fn strangers(&self, everyone: &[wire::Person]) -> Vec<Person> {
        let mut maps = Vec::new();
        everyone
            .iter()
            .filter(|said| {
                !self.people.iter().any(|person| match (person.player, said.player) {
                    (Some(ours), Some(theirs)) => ours == theirs,
                    _ => person.name.trim().eq_ignore_ascii_case(said.name.trim()),
                })
            })
            .map(|said| Person { top: Vec::new(), outside: true, ..person_into(&mut maps, said) })
            .collect()
    }

    pub fn farewell(&mut self) {
        self.people.truncate(self.base_people);
    }

    pub fn holders(&self, code: &str) -> Vec<usize> {
        self.people.iter().enumerate().filter(|(_, person)| person.titles.iter().any(|held| held == code)).map(|(at, _)| at).collect()
    }

    pub fn map(&self, at: Option<usize>) -> Option<&MapRef> {
        at.and_then(|at| self.maps.get(at))
    }

    pub fn title_of(&self, code: &str) -> Option<&Title> {
        self.titles.iter().find(|title| title.code == code)
    }

    pub fn locked_title_progress(&self, title: &Title) -> Option<u32> {
        let me = self.me.as_ref()?;
        if title.target <= 1 || me.person.titles.contains(&title.code)
            || self.people.iter().any(|person| person.you && person.titles.contains(&title.code))
        {
            return None;
        }
        let current = me.title_progress.get(&title.code).copied().unwrap_or_default();
        Some(current.min(title.target))
    }

    pub fn shown_title(&self, person: &Person) -> Option<&Title> {
        person.title.as_deref().and_then(|code| self.title_of(code))
    }

    pub fn you(&self) -> Option<&Person> {
        self.me.as_ref().map(|me| &me.person).or_else(|| self.people.iter().find(|person| person.you))
    }

    pub fn staged(maps: Vec<MapRef>, you: &str, now: i64) -> Catalog {
        let maps = if maps.is_empty() { vec![MapRef::local(String::new(), "Y&Co. — Daisuke [moph's Expert]".to_owned())] } else { maps };
        let spot = |n: usize| n % maps.len();
        let owned = |list: &[&str]| list.iter().map(|m| (*m).to_owned()).collect::<Vec<String>>();
        let play = |map: usize, pp: f32, accuracy: f32, mods: &[&str], grade: &str| Play {
            map: spot(map),
            pp,
            accuracy,
            mods: owned(mods),
            grade: grade.to_owned(),
            combo: Some(1_400 + (pp as u32 % 600)),
            max_combo: Some(2_000),
            stars: Some(6.1 + pp / 400.0),
            counts: [Some(1_600 + (pp as u32 % 300)), Some(20 + (pp as u32 % 60)), Some(pp as u32 % 5), Some(u32::from(grade != "SS" && grade != "S"))],
            ..Play::default()
        };
        let person = |name: &str, country: &str, pp: u32, rank: u32, accuracy: f32, plays: u32, hours: u32, score: u64, hits_per_play: f32| Person {
            name: name.to_owned(),
            country: country.to_owned(),
            pp,
            rank,
            accuracy,
            plays,
            hours,
            score,
            hits_per_play,
            titles: vec!["registered".to_owned()],
            ..Person::default()
        };
        let you = if you.trim().is_empty() { "NaumRedlo" } else { you.trim_start_matches('@') };
        let mut people = vec![
            person(you, "RU", 9_870, 11_402, 97.84, 38_120, 1_204, 61_880_412_330, 612.4),
            person("kotofey", "RU", 12_480, 3_402, 98.61, 52_904, 1_880, 98_120_553_870, 704.9),
            person("Mirrorwave", "KZ", 11_215, 5_127, 96.92, 44_701, 1_512, 83_411_020_117, 655.2),
            person("ssnowy", "BY", 8_402, 18_966, 98.95, 21_330, 702, 40_227_985_004, 588.0),
            person("d1ce", "RU", 7_655, 26_310, 95.71, 61_008, 2_104, 71_906_338_201, 431.6),
            person("Aurelian", "UA", 6_120, 44_871, 97.12, 17_455, 540, 22_004_117_530, 520.3),
            person("tarakan_3000", "RU", 4_890, 78_224, 93.48, 29_870, 966, 18_550_402_876, 377.1),
            person("lumen", "RU", 3_402, 131_560, 96.40, 9_805, 311, 7_120_993_445, 402.8),
        ];
        for (at, person) in people.iter_mut().enumerate() {
            person.id = at as i64 + 1;
        }
        people[0].you = true;
        people[0].osu_id = Some(CREATORS[0]);
        people[0].supporter = true;
        people[0].support_level = 3;
        people[1].supporter = true;
        people[1].support_level = 1;
        people[0].level = 101;
        people[0].ss = 214;
        people[0].s = 1_388;
        people[0].streak_best = 27;
        let equip = |person: &mut Person, title: Option<&str>, titles: &[&str], streak: u32, moved: [i32; 6]| {
            person.title = title.map(str::to_owned);
            person.titles.extend(titles.iter().map(|code| (*code).to_owned()));
            person.streak = streak;
            person.moved = moved;
        };
        equip(&mut people[0], Some("wysi"), &["wysi", "masks_5", "graveyard", "s_50", "combo_2000", "doublethink"], 12, [1, 0, 0, -1, 0, 2]);
        equip(&mut people[1], Some("hdhr_fc7"), &["hdhr_fc7", "archivist", "ss_hdfl_5", "fc_bpm_210", "ss_100", "account_2y", "s_50", "heavy_hand"], 41, [0, 1, 0, 0, 0, -1]);
        equip(&mut people[2], Some("fc_bpm_210"), &["fc_bpm_210", "combo_2000", "broken_record", "account_2y", "s_50"], 6, [0, -1, 1, 0, 0, 0]);
        equip(&mut people[3], Some("ss_streak_10"), &["ss_streak_10", "ss_100", "archaeologist", "s_50"], 30, [2, 0, -2, 0, 1, 0]);
        equip(&mut people[4], Some("streak_30d"), &["streak_30d", "broken_record", "graveyard", "account_2y"], 33, [-2, 0, 1, 1, -1, 0]);
        equip(&mut people[5], None, &["masks_5", "dejavu"], 2, [0, 0, 0, 0, 0, 1]);
        equip(&mut people[6], Some("broken_record"), &["broken_record", "graveyard", "choke_95"], 0, [-1, 0, -1, 0, 0, 0]);
        equip(&mut people[7], Some("registered"), &[], 4, [0, 0, 1, -1, 0, -2]);
        let weekly: [([f64; 6], [u32; 6]); 8] = [
            ([74.0, 0.12, 412.0, 21.0, 96_300_120.0, 612.8], [3, 4, 2, 2, 3, 2]),
            ([118.0, 0.04, 655.0, 30.0, 184_770_020.0, 701.2], [1, 6, 1, 1, 1, 1]),
            ([41.0, 0.0, 300.0, 12.0, 58_410_900.0, 644.0], [2, 0, 4, 4, 2, 3]),
            ([96.0, 0.21, 120.0, 5.0, 20_100_400.0, 590.5], [0, 1, 6, 6, 5, 4]),
            ([12.0, 0.0, 510.0, 26.0, 70_402_000.0, 433.9], [5, 0, 3, 3, 4, 6]),
            ([0.0, 0.0, 0.0, 0.0, 0.0, 0.0], [0, 0, 0, 0, 0, 0]),
            ([3.0, 0.09, 88.0, 4.0, 9_900_300.0, 379.4], [0, 2, 5, 5, 6, 5]),
            ([0.0, 0.0, 0.0, 0.0, 0.0, 0.0], [4, 3, 0, 0, 0, 0]),
        ];
        for (person, (gained, was)) in people.iter_mut().zip(weekly) {
            person.gained = gained;
            person.was = was;
        }
        let tops: [Vec<Play>; 8] = [
            vec![play(0, 412.6, 98.34, &["HD"], "S"), play(1, 398.1, 97.02, &["HD", "DT"], "A"), play(2, 377.9, 99.10, &[], "S")],
            vec![play(3, 611.2, 99.21, &["HD", "HR"], "S"), play(0, 588.7, 98.44, &["DT"], "S"), play(4, 571.0, 97.66, &["HD", "DT"], "A")],
            vec![play(1, 540.3, 97.80, &["HD", "DT"], "S"), play(5, 522.8, 96.31, &["DT"], "A"), play(2, 501.4, 98.96, &["HD"], "S")],
            vec![play(2, 402.2, 100.0, &["HD"], "SS"), play(6, 377.5, 99.87, &[], "SS"), play(3, 360.0, 99.40, &["HR"], "S")],
            vec![play(4, 356.9, 95.12, &["DT"], "A"), play(0, 341.3, 96.40, &["HD", "DT"], "A"), play(1, 330.8, 94.72, &[], "B")],
            vec![play(5, 288.0, 97.90, &["HD"], "S"), play(3, 271.4, 96.55, &[], "A"), play(6, 255.2, 98.01, &["HD"], "S")],
            vec![play(6, 231.7, 92.30, &["DT"], "B"), play(4, 219.9, 93.85, &[], "A"), play(0, 201.6, 91.02, &["HD"], "B")],
            vec![play(1, 164.0, 96.12, &[], "A"), play(2, 151.8, 97.40, &["HD"], "S"), play(5, 140.5, 95.03, &[], "A")],
        ];
        for (person, top) in people.iter_mut().zip(tops) {
            person.top = top;
        }
        let minutes = |m: i64| now - m * 60;
        let feed = vec![
            Happening { who: 1, kind: Kind::Render { accuracy: 99.21, mods: owned(&["HD", "HR"]) }, map: Some(spot(3)), at: minutes(18) },
            Happening { who: 0, kind: Kind::TopPlay { pp: 412.6, place: 1, mods: owned(&["HD"]), more: people[0].top[0].clone() }, map: Some(spot(0)), at: minutes(52) },
            Happening { who: 3, kind: Kind::Title("ss_streak_10".to_owned()), map: None, at: minutes(95) },
            Happening { who: 2, kind: Kind::Climb { board: Board::Pp, from: 4, to: 2 }, map: None, at: minutes(240) },
            Happening { who: 0, kind: Kind::Render { accuracy: 98.34, mods: owned(&["HD"]) }, map: Some(spot(0)), at: minutes(300) },
            Happening { who: 4, kind: Kind::Title("streak_30d".to_owned()), map: None, at: minutes(26 * 60) },
            Happening { who: 2, kind: Kind::TopPlay { pp: 540.3, place: 1, mods: owned(&["HD", "DT"]), more: people[2].top[0].clone() }, map: Some(spot(1)), at: minutes(27 * 60 + 12) },
            Happening { who: 6, kind: Kind::Render { accuracy: 92.30, mods: owned(&["DT"]) }, map: Some(spot(6)), at: minutes(30 * 60) },
            Happening { who: 3, kind: Kind::Climb { board: Board::Accuracy, from: 2, to: 1 }, map: None, at: minutes(50 * 60) },
            Happening { who: 1, kind: Kind::Title("archivist".to_owned()), map: None, at: minutes(52 * 60) },
        ];
        let live_play = |who: usize, map: usize, accuracy: f32, pp: f32, mods: &[&str], grade: &str| {
            let more = Play { map: spot(map), pp, accuracy, mods: owned(mods), grade: grade.to_owned(), at: now, combo: Some(1_480 - 97 * who as u32), max_combo: Some(1_480), counts: [Some(980 + 37 * who as u32), Some(14), Some(1), Some(2)], id: Some(9_000 + who as u64), score: 412_000 + 96_000 * who as u64, ..Play::default() };
            LivePlay { who, map: spot(map), accuracy, pp, mods: owned(mods), grade: grade.to_owned(), at: now, passed: true, more }
        };
        let live = vec![
            live_play(4, 2, 94.12, 188.0, &["DT"], "A"),
            live_play(7, 5, 97.80, 64.2, &[], "S"),
            live_play(2, 1, 98.02, 402.7, &["HD"], "S"),
            live_play(6, 3, 91.44, 120.5, &[], "B"),
            live_play(0, 0, 96.71, 311.9, &["HD", "DT"], "A"),
            live_play(1, 4, 99.40, 530.0, &["HD", "HR"], "S"),
            live_play(3, 6, 100.0, 288.4, &["HD"], "SS"),
            live_play(5, 2, 95.55, 142.1, &["DT"], "A"),
            live_play(4, 1, 92.87, 205.3, &[], "B"),
            live_play(2, 0, 97.13, 377.6, &["HD", "DT"], "S"),
            live_play(0, 3, 98.61, 280.8, &["HD"], "S"),
            live_play(7, 6, 93.30, 51.4, &[], "B"),
            live_play(1, 5, 98.88, 498.2, &["DT"], "S"),
            live_play(6, 4, 89.90, 97.3, &["HD"], "C"),
        ];
        let mut live = live;
        let pool = live.len() as i64;
        for (at, play) in live.iter_mut().enumerate() {
            play.at = now - (pool - at as i64) * 180;
        }
        let friend = |name: &str, country: &str, pp: u32, rank: u32, online: bool, away: i64| Friend {
            cover: String::new(),
            osu_id: None,
            supporter: name == "Riv3r",
            support_level: if name == "Riv3r" { 2 } else { 0 },
            name: name.to_owned(),
            country: country.to_owned(),
            pp,
            rank,
            online,
            seen: (!online).then_some(now - away * 60),
            avatar: String::new(),
        };
        let friends = vec![
            friend("quietstorm", "PL", 13_902, 1_988, true, 0),
            friend("Riv3r", "DE", 10_440, 7_310, true, 0),
            friend("moonlit", "JP", 9_120, 12_840, false, 35),
            friend("tsubasa_", "RU", 8_015, 20_117, true, 0),
            friend("Kest", "US", 7_402, 27_604, false, 180),
            friend("pixelfox", "FI", 5_660, 51_230, false, 2_880),
            friend("hanabi", "KR", 4_210, 88_902, false, 60),
        ];
        let day = 86_400;
        let history = (0..13)
            .map(|week| {
                let t = f64::from(week) / 12.0;
                Week {
                    at: now - i64::from(12 - week) * 7 * day,
                    pp: 9_130.0 + 740.0 * (1.0 - (1.0 - t).powf(1.2)),
                    accuracy: 97.53 + 0.31 * t,
                    plays: 36_016.0 + 2_104.0 * t,
                    hours: 1_118.0 + 86.0 * t,
                    rank: 0,
                    country_rank: 0,
                }
            })
            .collect();
        let today = now - now.rem_euclid(day);
        let activity = (0..91)
            .filter_map(|back: i64| {
                let n = ((back * 37 + 11) % 23) as u32;
                (n > 4).then(|| (today - back * day, n - 4))
            })
            .collect();
        let title_dates = [("wysi", 77), ("masks_5", 114), ("graveyard", 134), ("s_50", 204), ("combo_2000", 66), ("doublethink", 52), ("registered", 900)]
            .into_iter()
            .map(|(code, back)| (code.to_owned(), now - back * day))
            .collect();
        let title_progress = [("ss_100", 45), ("broken_record", 13), ("streak_30d", 12), ("ss_streak_10", 4)].into_iter().map(|(code, value)| (code.to_owned(), value)).collect();
        let me = Me { person: people[0].clone(), recent: Vec::new(), duels: [3, 1], points: 120, title_dates, title_progress, history, activity };
        Catalog {
            chat: None,
            group: "osu! RU".to_owned(),
            week: 39,
            week_began: moscow_monday(now),
            collecting: false,
            base_people: people.len(),
            people,
            maps,
            feed,
            live,
            friends,
            friends_state: Friends::Staged,
            titles: staged_titles(),
            held: [("registered", 43), ("graveyard", 17), ("account_2y", 31), ("s_50", 26), ("wysi", 9), ("broken_record", 14), ("masks_5", 19), ("ss_100", 6), ("dejavu", 3), ("archaeologist", 5), ("combo_2000", 8), ("heavy_hand", 4), ("fc_bpm_210", 3), ("ss_hdfl_5", 1), ("sr_10", 2), ("archivist", 1), ("streak_30d", 2), ("hdhr_fc7", 1), ("ss_8star", 1), ("ss_streak_10", 1), ("doublethink", 2), ("choke_95", 4)]
                .into_iter()
                .map(|(code, held)| (code.to_owned(), held))
                .collect(),
            players: 43,
            me: Some(me),
            staged: true,
        }
    }

    pub fn from_wire(said: wire::Community) -> Catalog {
        let mut maps: Vec<MapRef> = Vec::new();
        let people: Vec<Person> = said.people.iter().map(|person| person_into(&mut maps, person)).collect();
        let index = |id: i64| people.iter().position(|person| person.id == id);
        let mut live: Vec<LivePlay> = said
            .live
            .iter()
            .filter_map(|play| {
                let who = index(play.who)?;
                let made = play_into(&mut maps, &play.play);
                Some(LivePlay { who, map: made.map, accuracy: made.accuracy, pp: made.pp, mods: made.mods.clone(), grade: made.grade.clone(), at: made.at, passed: play.passed, more: made })
            })
            .collect();
        live.sort_by_key(|play| play.at);
        let feed: Vec<Happening> = said
            .happened
            .iter()
            .filter_map(|happened| {
                let who = index(happened.who)?;
                let at = happened.at.unwrap_or(0);
                match happened.kind.as_str() {
                    "top_play" => {
                        let play = happened.play.as_ref().map(|play| play_into(&mut maps, play))?;
                        Some(Happening { who, kind: Kind::TopPlay { pp: play.pp, place: happened.place.unwrap_or(0), mods: play.mods.clone(), more: play.clone() }, map: Some(play.map), at })
                    }
                    "title" => Some(Happening { who, kind: Kind::Title(happened.title.clone()?), map: None, at }),
                    "climb" => Some(Happening {
                        who,
                        kind: Kind::Climb { board: Board::of(happened.board.as_deref().unwrap_or("pp"))?, from: happened.from.unwrap_or(0), to: happened.to.unwrap_or(0) },
                        map: None,
                        at,
                    }),
                    _ => None,
                }
            })
            .collect();
        let me = said.me.as_ref().map(|me| me_into(&mut maps, me));
        let titles = said
            .titles
            .iter()
            .map(|title| Title {
                code: title.code.clone(),
                rarity: Rarity::of(&title.rarity),
                name: [title.name.clone(), if title.name_ru.is_empty() { title.name.clone() } else { title.name_ru.clone() }],
                about: [title.about.clone(), if title.about_ru.is_empty() { title.about.clone() } else { title.about_ru.clone() }],
                target: title.target.unwrap_or(0),
            })
            .collect();
        Catalog {
            chat: said.chat,
            group: said.group,
            week: said.week,
            week_began: said.week_began.filter(|at| *at > 0).unwrap_or_else(|| moscow_monday(said.at.unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64)))),
            collecting: said.collecting,
            base_people: people.len(),
            people,
            maps,
            feed,
            live,
            friends: Vec::new(),
            friends_state: Friends::Waiting,
            titles,
            held: said.title_holders.held,
            players: said.title_holders.players,
            me,
            staged: false,
        }
    }

    pub fn take_someone(&mut self, said: &wire::Me) -> Me {
        me_into(&mut self.maps, said)
    }

    pub fn take_friends(&mut self, listed: Vec<wire::Friend>) {
        self.friends = listed
            .into_iter()
            .map(|friend| Friend { cover: friend.cover.clone(), osu_id: friend.osu_id, supporter: friend.supporter, support_level: friend.support_level, name: friend.name, country: friend.country, pp: friend.pp, rank: friend.rank, online: friend.online, seen: friend.seen, avatar: friend.avatar })
            .collect();
        self.friends_state = Friends::Ready;
    }

    pub fn card_of(&self) -> Option<wire::Card> {
        let you = self.you()?;
        let top_scores = you
            .top
            .iter()
            .map(|play| {
                let map = self.maps.get(play.map);
                wire::Score {
                    rank: play.grade.clone(),
                    title: map.map(|map| map.line.clone()).unwrap_or_default(),
                    pp: f64::from(play.pp),
                    accuracy: f64::from(play.accuracy),
                    mods: play.mods.join(","),
                    beatmapset_id: map.and_then(|map| map.set).unwrap_or(0) as f64,
                    hash: map.map(|map| map.hash.clone()).unwrap_or_default(),
                    ..wire::Score::default()
                }
            })
            .collect();
        let mut card = wire::Card {
            username: you.name.clone(),
            pp: f64::from(you.pp),
            global_rank: f64::from(you.rank),
            country: you.country.clone(),
            accuracy: f64::from(you.accuracy),
            play_count: f64::from(you.plays),
            play_seconds: f64::from(you.hours) * 3600.0,
            ranked_score: you.score as f64,
            total_hits: f64::from(you.hits_per_play) * f64::from(you.plays),
            total_score: you.score as f64,
            level: f64::from(you.level),
            grade_counts: wire::Grades { ss: f64::from(you.ss), s: f64::from(you.s), ..wire::Grades::default() },
            is_supporter: you.supporter,
            avatar_url: you.avatar.clone(),
            cover_url: you.cover.clone(),
            top_scores,
            title_code: you.title.clone().unwrap_or_default(),
            ..wire::Card::default()
        };
        if self.staged {
            card.handle = format!("@{}", you.name.to_lowercase());
            card.country_rank = 412.0;
            card.country_rank_history = (0..90).map(|day| (610.0 - 198.0 * day as f64 / 89.0).round()).collect();
            card.level_progress = 45.0;
            card.maximum_combo = 3_421.0;
            card.replays_watched = 234.0;
            card.total_score = you.score as f64 * 1.62;
            card.grade_counts = wire::Grades { a: 1_120.0, s: 1_388.0, sh: 402.0, ss: 214.0, ssh: 57.0 };
            card.total_maps = 3_181.0;
            card.join_date = "2016-03-11T00:00:00+00:00".to_owned();
            card.last_visit = String::new();
            card.is_online = true;
            card.rank_history = (0..90).map(|day| {
                let t = f64::from(day) / 89.0;
                let wobble = (f64::from(day) * 0.61).sin() * 140.0 + (f64::from(day) * 0.23).cos() * 90.0;
                (15_400.0 - (15_400.0 - f64::from(you.rank)) * t.powf(1.3) + wobble * (1.0 - t)).round()
            }).collect();
            if let Some(last) = card.rank_history.last_mut() {
                *last = f64::from(you.rank);
            }
        }
        Some(card)
    }

    pub fn pictures(&self) -> Vec<(String, u32)> {
        self.pictures_with(crate::chronicle::FEED_PAGE)
    }

    pub fn front_pictures(&self, rows: usize) -> Vec<(String, u32)> {
        self.collect_pictures(rows, true)
    }

    pub fn pictures_with(&self, rows: usize) -> Vec<(String, u32)> {
        self.collect_pictures(rows, false)
    }

    fn collect_pictures<'a>(&'a self, rows: usize, front_only: bool) -> Vec<(String, u32)> {
        use std::collections::HashSet;
        let mut wanted = Vec::new();
        // First request wins, including the larger portrait of the signed-in user.
        let mut profiles = HashSet::new();
        let mut want = |url: &'a str, side: u32| {
            if !url.is_empty() && profiles.insert(url) {
                wanted.push((url.to_owned(), side));
            }
        };
        if let Some(me) = &self.me {
            want(&me.person.avatar, 256);
            want(&me.person.cover, COVER);
        }
        for person in &self.people {
            want(&person.avatar, 128);
        }
        if !front_only {
            for person in &self.people {
                want(&person.cover, BACKDROP);
            }
        }
        for friend in &self.friends {
            want(&friend.avatar, 128);
        }
        if !front_only {
            for friend in &self.friends {
                want(&friend.cover, BACKDROP);
            }
        }

        // Several scores and difficulties can refer to one set. Deduplicate
        // before formatting URLs, keeping feed order independent of hash order.
        let mut sets = HashSet::new();
        let mut want_map = |map: &MapRef, side: u32| {
            let Some(set) = map.set else { return };
            if !sets.insert((set, side)) { return; }
            let url = if side == POSTER { map.poster() } else { map.card() };
            if let Some(url) = url.filter(|url| !profiles.contains(url.as_str())) {
                wanted.push((url, side));
            }
        };
        let mut newest: Vec<_> = self.live.iter().collect();
        newest.sort_by_key(|play| std::cmp::Reverse(play.at));
        for play in newest.iter().take(rows) {
            if let Some(map) = self.maps.get(play.map) {
                want_map(map, 400);
            }
        }
        if !front_only {
            let later: HashSet<_> = newest.iter().skip(rows).map(|play| play.map).collect();
            for (at, map) in self.maps.iter().enumerate() {
                if !later.contains(&at) { want_map(map, 400); }
            }
            for play in self.people.iter().filter(|person| person.you).flat_map(|person| &person.top) {
                if let Some(map) = self.maps.get(play.map) {
                    want_map(map, POSTER);
                }
            }
        }
        wanted
    }
}

pub mod wire {
    use serde::{Deserialize, Serialize};

    #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
    pub struct Map {
        #[serde(default)]
        pub beatmap: Option<u64>,
        #[serde(default)]
        pub set: Option<u64>,
        #[serde(default)]
        pub artist: String,
        #[serde(default)]
        pub title: String,
        #[serde(default)]
        pub version: String,
        #[serde(default)]
        pub creator: String,
        #[serde(default)]
        pub stars: Option<f32>,
    }

    impl Map {
        pub fn line(&self) -> String {
            match (self.artist.is_empty(), self.version.is_empty()) {
                (false, false) => format!("{} — {} [{}]", self.artist, self.title, self.version),
                (false, true) => format!("{} — {}", self.artist, self.title),
                (true, false) => format!("{} [{}]", self.title, self.version),
                (true, true) => self.title.clone(),
            }
        }
    }

    #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
    pub struct Play {
        #[serde(default)]
        pub id: Option<u64>,
        #[serde(default)]
        pub score: u64,
        #[serde(default)]
        pub pp_if: Option<f32>,
        #[serde(default)]
        pub map: Map,
        #[serde(default)]
        pub pp: f32,
        #[serde(default)]
        pub accuracy: f32,
        #[serde(default)]
        pub mods: Vec<String>,
        #[serde(default)]
        pub grade: String,
        #[serde(default)]
        pub combo: Option<u32>,
        #[serde(default)]
        pub max_combo: Option<u32>,
        #[serde(default)]
        pub full_combo: bool,
        #[serde(default)]
        pub counts: Vec<Option<u32>>,
        #[serde(default)]
        pub at: Option<i64>,
        #[serde(default)]
        pub witnessed: bool,
    }

    #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
    pub struct Week {
        #[serde(default)]
        pub at: Option<i64>,
        #[serde(default)]
        pub pp: f64,
        #[serde(default)]
        pub accuracy: f64,
        #[serde(default)]
        pub plays: f64,
        #[serde(default)]
        pub hours: f64,
        #[serde(default)]
        pub rank: u32,
        #[serde(default)]
        pub country_rank: u32,
    }

    #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
    pub struct Day {
        #[serde(default)]
        pub day: String,
        #[serde(default)]
        pub n: u32,
    }

    #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
    pub struct Person {
        #[serde(default)]
        pub id: i64,
        #[serde(default)]
        pub osu_id: Option<i64>,
        #[serde(default)]
        pub player: Option<i64>,
        #[serde(default)]
        pub name: String,
        #[serde(default)]
        pub country: String,
        #[serde(default)]
        pub pp: u32,
        #[serde(default)]
        pub rank: u32,
        #[serde(default)]
        pub accuracy: f32,
        #[serde(default)]
        pub plays: u32,
        #[serde(default)]
        pub hours: u32,
        #[serde(default)]
        pub score: u64,
        #[serde(default)]
        pub hits_per_play: f32,
        #[serde(default)]
        pub level: u32,
        #[serde(default)]
        pub ss: u32,
        #[serde(default)]
        pub s: u32,
        #[serde(default)]
        pub joined: Option<i64>,
        #[serde(default)]
        pub supporter: bool,
        #[serde(default)]
        pub support_level: u8,
        #[serde(default)]
        pub title: Option<String>,
        #[serde(default)]
        pub titles: Vec<String>,
        #[serde(default)]
        pub streak: u32,
        #[serde(default)]
        pub streak_best: u32,
        #[serde(default)]
        pub avatar: String,
        #[serde(default)]
        pub cover: String,
        #[serde(default)]
        pub moved: Vec<i32>,
        #[serde(default)]
        pub gained: Vec<f64>,
        #[serde(default)]
        pub was: Vec<u32>,
        #[serde(default)]
        pub top: Vec<Play>,
        #[serde(default)]
        pub you: bool,
        #[serde(default)]
        pub app: bool,
        #[serde(default)]
        pub online: bool,
        #[serde(default)]
        pub outside: bool,
        #[serde(default)]
        pub earned: std::collections::HashMap<String, Option<i64>>,
    }

    fn passed() -> bool {
        true
    }

    #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
    pub struct Live {
        pub who: i64,
        #[serde(default = "passed")]
        pub passed: bool,
        #[serde(flatten)]
        pub play: Play,
    }

    #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
    pub struct Happened {
        pub who: i64,
        pub kind: String,
        #[serde(default)]
        pub at: Option<i64>,
        #[serde(default)]
        pub place: Option<u32>,
        #[serde(default)]
        pub play: Option<Play>,
        #[serde(default)]
        pub title: Option<String>,
        #[serde(default)]
        pub board: Option<String>,
        #[serde(default)]
        pub from: Option<u32>,
        #[serde(default)]
        pub to: Option<u32>,
    }

    #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
    pub struct Title {
        pub code: String,
        #[serde(default)]
        pub rarity: String,
        #[serde(default)]
        pub name: String,
        #[serde(default)]
        pub name_ru: String,
        #[serde(default)]
        pub about: String,
        #[serde(default)]
        pub about_ru: String,
        #[serde(default)]
        pub target: Option<u32>,
    }

    #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
    pub struct Recent {
        #[serde(default = "passed")]
        pub passed: bool,
        #[serde(flatten)]
        pub play: Play,
    }

    #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
    pub struct Me {
        #[serde(flatten)]
        pub person: Person,
        #[serde(default)]
        pub recent: Vec<Recent>,
        #[serde(default)]
        pub duels: Vec<u32>,
        #[serde(default)]
        pub points: u32,
        #[serde(default)]
        pub title_dates: std::collections::HashMap<String, Option<i64>>,
        #[serde(default)]
        pub title_progress: std::collections::HashMap<String, u32>,
        #[serde(default)]
        pub history: Vec<Week>,
        #[serde(default)]
        pub activity: Vec<Day>,
        #[serde(default)]
        pub card: Option<Card>,
        #[serde(default)]
        pub card_at: Option<i64>,
    }

    #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
    pub struct Community {
        #[serde(default)]
        pub chat: Option<i64>,
        #[serde(default)]
        pub group: String,
        #[serde(default)]
        pub week: u32,
        #[serde(default)]
        pub week_began: Option<i64>,
        #[serde(default)]
        pub collecting: bool,
        #[serde(default)]
        pub people: Vec<Person>,
        #[serde(default)]
        pub live: Vec<Live>,
        #[serde(default)]
        pub happened: Vec<Happened>,
        #[serde(default)]
        pub titles: Vec<Title>,
        #[serde(default)]
        pub title_holders: TitleHolders,
        #[serde(default)]
        pub me: Option<Me>,
        #[serde(default)]
        pub at: Option<i64>,
    }

    #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
    pub struct TitleHolders {
        #[serde(default)]
        pub players: u32,
        #[serde(default)]
        pub held: std::collections::HashMap<String, u32>,
    }

    #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
    pub struct MapAbout {
        #[serde(flatten)]
        pub map: Map,
        #[serde(default)]
        pub creator_id: Option<u64>,
        #[serde(default)]
        pub bpm: Option<f32>,
        #[serde(default)]
        pub length: Option<u32>,
        #[serde(default)]
        pub max_combo: Option<u32>,
        #[serde(default)]
        pub status: String,
    }

    #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
    pub struct BoardRow {
        #[serde(default)]
        pub who: i64,
        #[serde(default)]
        pub name: String,
        #[serde(default)]
        pub country: String,
        #[serde(default)]
        pub avatar: String,
        #[serde(default)]
        pub place: u32,
        #[serde(default)]
        pub you: bool,
        #[serde(flatten)]
        pub play: Play,
    }

    #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
    pub struct Record {
        #[serde(default)]
        pub name: String,
        #[serde(default)]
        pub pp: f32,
        #[serde(default)]
        pub score: u64,
        #[serde(default)]
        pub at: Option<i64>,
    }

    #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
    pub struct MapBoard {
        #[serde(default)]
        pub beatmap: u64,
        #[serde(default)]
        pub metric: String,
        #[serde(default)]
        pub map: Option<MapAbout>,
        #[serde(default)]
        pub plays: u32,
        #[serde(default)]
        pub players: u32,
        #[serde(default)]
        pub rows: Vec<BoardRow>,
        #[serde(default)]
        pub records: Vec<Record>,
        #[serde(default)]
        pub at: Option<i64>,
    }

    impl MapBoard {
        pub fn by_score(&self) -> bool {
            self.metric == "score"
        }

        pub fn mapper_face(&self) -> Option<String> {
            self.map.as_ref().and_then(|about| about.creator_id).map(|id| format!("https://a.ppy.sh/{id}"))
        }

        pub fn faces(&self) -> Vec<String> {
            self.rows.iter().map(|row| row.avatar.clone()).filter(|avatar| !avatar.is_empty()).chain(self.mapper_face()).collect()
        }
    }

    #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
    pub struct Everyone {
        #[serde(default)]
        pub people: Vec<Person>,
        #[serde(default)]
        pub at: Option<i64>,
    }

    #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
    pub struct Pin {
        #[serde(default)]
        pub chat: Option<i64>,
        #[serde(default)]
        pub since: Option<i64>,
        #[serde(default)]
        pub free_at: Option<i64>,
        #[serde(default)]
        pub error: String,
    }

    #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
    pub struct Friend {
        #[serde(default)]
        pub osu_id: Option<i64>,
        #[serde(default)]
        pub name: String,
        #[serde(default)]
        pub country: String,
        #[serde(default)]
        pub pp: u32,
        #[serde(default)]
        pub rank: u32,
        #[serde(default)]
        pub online: bool,
        #[serde(default)]
        pub seen: Option<i64>,
        #[serde(default)]
        pub avatar: String,
        #[serde(default)]
        pub cover: String,
        #[serde(default)]
        pub supporter: bool,
        #[serde(default)]
        pub support_level: u8,
    }

    #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
    pub struct Friends {
        #[serde(default)]
        pub friends: Vec<Friend>,
    }

    fn number<'de, D: serde::Deserializer<'de>>(said: D) -> Result<f64, D::Error> {
        let value = Option::<serde_json::Value>::deserialize(said)?;
        Ok(match value {
            Some(serde_json::Value::Number(n)) => n.as_f64().unwrap_or(0.0),
            Some(serde_json::Value::String(s)) => s.trim().parse().unwrap_or(0.0),
            Some(serde_json::Value::Bool(b)) => f64::from(u8::from(b)),
            _ => 0.0,
        })
    }

    fn words<'de, D: serde::Deserializer<'de>>(said: D) -> Result<String, D::Error> {
        let value = Option::<serde_json::Value>::deserialize(said)?;
        Ok(match value {
            Some(serde_json::Value::String(s)) => s,
            Some(serde_json::Value::Number(n)) => n.to_string(),
            _ => String::new(),
        })
    }

    fn numbers<'de, D: serde::Deserializer<'de>>(said: D) -> Result<Vec<f64>, D::Error> {
        let value = Option::<Vec<serde_json::Value>>::deserialize(said)?;
        Ok(value.unwrap_or_default().into_iter().filter_map(|item| item.as_f64()).filter(|n| *n > 0.0).collect())
    }

    #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
    pub struct Grades {
        #[serde(default, deserialize_with = "number")]
        pub a: f64,
        #[serde(default, deserialize_with = "number")]
        pub s: f64,
        #[serde(default, deserialize_with = "number")]
        pub sh: f64,
        #[serde(default, deserialize_with = "number")]
        pub ss: f64,
        #[serde(default, deserialize_with = "number")]
        pub ssh: f64,
    }

    #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
    pub struct Score {
        #[serde(default, deserialize_with = "words")]
        pub rank: String,
        #[serde(default, deserialize_with = "words")]
        pub artist: String,
        #[serde(default, deserialize_with = "words")]
        pub title: String,
        #[serde(default, deserialize_with = "words")]
        pub version: String,
        #[serde(default, deserialize_with = "number")]
        pub pp: f64,
        #[serde(default, deserialize_with = "number")]
        pub accuracy: f64,
        #[serde(default, deserialize_with = "number")]
        pub max_combo: f64,
        #[serde(default, deserialize_with = "words")]
        pub mods: String,
        #[serde(default, deserialize_with = "number")]
        pub beatmap_id: f64,
        #[serde(default, deserialize_with = "number")]
        pub beatmapset_id: f64,
        #[serde(default, deserialize_with = "words")]
        pub creator: String,
        #[serde(default, deserialize_with = "number")]
        pub great: f64,
        #[serde(default, deserialize_with = "number")]
        pub ok: f64,
        #[serde(default, deserialize_with = "number")]
        pub meh: f64,
        #[serde(default, deserialize_with = "number")]
        pub miss: f64,
        #[serde(default, deserialize_with = "number")]
        pub stars: f64,
        #[serde(default, deserialize_with = "number")]
        pub map_max_combo: f64,
        #[serde(default, deserialize_with = "number")]
        pub bpm: f64,
        #[serde(default, deserialize_with = "number")]
        pub length: f64,
        #[serde(default, deserialize_with = "words")]
        pub played: String,
        #[serde(skip)]
        pub hash: String,
    }

    pub fn enriched(bot: Option<&Card>, osu: Option<&Card>) -> Option<Card> {
        let (bot, osu) = match (bot, osu) {
            (Some(bot), Some(osu)) => (bot, osu),
            (Some(bot), None) => return Some(bot.clone()),
            (None, osu) => return osu.cloned(),
        };
        let mut made = bot.clone();
        if (bot.osu_id > 0.0 && osu.osu_id > 0.0 && bot.osu_id != osu.osu_id)
            || ((bot.osu_id <= 0.0 || osu.osu_id <= 0.0) && !bot.username.is_empty() && !osu.username.is_empty() && !bot.username.eq_ignore_ascii_case(&osu.username)) {
            return Some(made);
        }
        if made.top_scores.is_empty() {
            made.top_scores = osu.top_scores.clone();
        }
        for score in &mut made.top_scores {
            let same = osu.top_scores.iter().find(|other| {
                (score.beatmap_id > 0.0 && other.beatmap_id == score.beatmap_id)
                    || (other.title.eq_ignore_ascii_case(&score.title) && other.version.eq_ignore_ascii_case(&score.version))
            });
            let Some(other) = same else {
                continue;
            };
            let fill = |mine: &mut f64, theirs: f64| {
                if *mine <= 0.0 {
                    *mine = theirs;
                }
            };
            if score.great <= 0.0 && other.great > 0.0 {
                score.great = other.great;
                score.ok = other.ok;
                score.meh = other.meh;
                score.miss = other.miss;
            }
            fill(&mut score.stars, other.stars);
            fill(&mut score.bpm, other.bpm);
            fill(&mut score.length, other.length);
            fill(&mut score.map_max_combo, other.map_max_combo);
            fill(&mut score.max_combo, other.max_combo);
            fill(&mut score.beatmapset_id, other.beatmapset_id);
            fill(&mut score.beatmap_id, other.beatmap_id);
            if score.played.is_empty() {
                score.played = other.played.clone();
            }
            if score.creator.is_empty() {
                score.creator = other.creator.clone();
            }
            if score.artist.is_empty() {
                score.artist = other.artist.clone();
            }
        }
        if made.rank_history.is_empty() {
            made.rank_history = osu.rank_history.clone();
        }
        if !made.country.is_empty() && !osu.country.is_empty() && !made.country.eq_ignore_ascii_case(&osu.country) {
            made.country_rank_history.clear();
            made.country_rank_samples.clear();
        }
        if !osu.country_rank_history.is_empty() { made.country_rank_history = osu.country_rank_history.clone(); }
        if !osu.country_rank_samples.is_empty() { made.country_rank_samples = osu.country_rank_samples.clone(); }
        if !osu.country.is_empty() {
            made.country_rank = osu.country_rank;
            made.country = osu.country.clone();
            made.country_name = osu.country_name.clone();
        }
        made.is_online = osu.is_online;
        made.last_visit = osu.last_visit.clone();
        if made.level_progress <= 0.0 {
            made.level_progress = osu.level_progress;
        }
        if made.avatar_url.is_empty() {
            made.avatar_url = osu.avatar_url.clone();
        }
        if made.cover_url.is_empty() {
            made.cover_url = osu.cover_url.clone();
        }
        Some(made)
    }

    impl Score {
        pub fn cover(&self) -> Option<String> {
            (self.beatmapset_id > 0.0).then(|| format!("https://assets.ppy.sh/beatmaps/{}/covers/cover.jpg", self.beatmapset_id as u64))
        }

        pub fn page(&self) -> Option<String> {
            (self.beatmap_id > 0.0).then(|| format!("https://osu.ppy.sh/b/{}", self.beatmap_id as u64))
        }
    }

    #[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
    pub struct Card {
        #[serde(default, deserialize_with = "words")]
        pub username: String,
        #[serde(default, deserialize_with = "words")]
        pub handle: String,
        #[serde(default, deserialize_with = "number")]
        pub osu_id: f64,
        #[serde(default, deserialize_with = "number")]
        pub pp: f64,
        #[serde(default, deserialize_with = "number")]
        pub global_rank: f64,
        #[serde(default, deserialize_with = "words")]
        pub country: String,
        #[serde(default, deserialize_with = "words")]
        pub country_name: String,
        #[serde(default, deserialize_with = "number")]
        pub country_rank: f64,
        #[serde(default, deserialize_with = "number")]
        pub accuracy: f64,
        #[serde(default, deserialize_with = "number")]
        pub play_count: f64,
        #[serde(default, deserialize_with = "number")]
        pub play_seconds: f64,
        #[serde(default, deserialize_with = "number")]
        pub ranked_score: f64,
        #[serde(default, deserialize_with = "number")]
        pub total_hits: f64,
        #[serde(default, deserialize_with = "number")]
        pub total_score: f64,
        #[serde(default, deserialize_with = "number")]
        pub level: f64,
        #[serde(default, deserialize_with = "number")]
        pub level_progress: f64,
        #[serde(default, deserialize_with = "number")]
        pub maximum_combo: f64,
        #[serde(default, deserialize_with = "number")]
        pub replays_watched: f64,
        #[serde(default)]
        pub grade_counts: Grades,
        #[serde(default, deserialize_with = "number")]
        pub total_maps: f64,
        #[serde(default)]
        pub is_online: bool,
        #[serde(default)]
        pub is_supporter: bool,
        #[serde(default, deserialize_with = "words")]
        pub join_date: String,
        #[serde(default, deserialize_with = "words")]
        pub last_visit: String,
        #[serde(default, deserialize_with = "words")]
        pub avatar_url: String,
        #[serde(default, deserialize_with = "words")]
        pub cover_url: String,
        #[serde(default, deserialize_with = "numbers")]
        pub rank_history: Vec<f64>,
        #[serde(default, deserialize_with = "numbers")]
        pub country_rank_history: Vec<f64>,
        #[serde(default)]
        pub country_rank_samples: Vec<(i64, f64)>,
        #[serde(default)]
        pub top_scores: Vec<Score>,
        #[serde(default, deserialize_with = "words")]
        pub title_code: String,
    }

    impl Card {
        pub fn remember_country_rank(&mut self, previous: Option<&Card>, now: i64) {
            if let Some(previous) = previous {
                let same_person = if self.osu_id > 0.0 && previous.osu_id > 0.0 {
                    self.osu_id == previous.osu_id
                } else {
                    !self.username.is_empty() && self.username.eq_ignore_ascii_case(&previous.username)
                };
                if same_person && !self.country.is_empty() && self.country.eq_ignore_ascii_case(&previous.country) {
                    self.country_rank_samples.extend(previous.country_rank_samples.iter().copied());
                }
            }
            self.country_rank_samples.retain(|(at, rank)| *at >= now - 90 * 86_400 && *at <= now && rank.is_finite() && *rank > 0.0);
            self.country_rank_samples.sort_by_key(|(at, _)| *at);
            self.country_rank_samples.dedup_by_key(|(at, _)| *at);
            if self.country_rank.is_finite() && self.country_rank > 0.0 && !self.country.is_empty() {
                let day = now.div_euclid(86_400);
                self.country_rank_samples.retain(|(at, _)| at.div_euclid(86_400) != day);
                self.country_rank_samples.push((now, self.country_rank));
            }
        }

        pub fn pictures(&self) -> Vec<(String, u32)> {
            let mut wanted = Vec::new();
            if !self.avatar_url.is_empty() {
                wanted.push((self.avatar_url.clone(), 256));
            }
            if !self.cover_url.is_empty() {
                wanted.push((self.cover_url.clone(), super::COVER));
            }
            wanted.extend(self.top_scores.iter().filter_map(Score::cover).map(|url| (url, 400)));
            wanted.extend(self.top_scores.iter().filter_map(Score::cover).map(|url| (super::poster_key(&url), super::POSTER)));
            wanted
        }
    }

    pub fn flag_url(country: &str) -> Option<String> {
        let code = country.trim();
        if code.len() != 2 || !code.chars().all(|c| c.is_ascii_alphabetic()) {
            return None;
        }
        let points: Vec<String> = code.to_ascii_uppercase().chars().map(|c| format!("{:x}", 0x1f1e6 + (c as u32 - 'A' as u32))).collect();
        Some(format!("https://osu.ppy.sh/assets/images/flags/{}.svg", points.join("-")))
    }

}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_plays_get_their_map_pictures_first_whatever_order_they_came_in() {
        let shape = MapRef { hash: String::new(), line: String::new(), set: Some(1), stars: None, beatmap: None };
        let mut catalog = Catalog::staged(vec![shape.clone()], "someone", 2000);
        catalog.maps = (0..4).map(|set| MapRef { set: Some(set), ..shape.clone() }).collect();
        let play = catalog.live[0].clone();
        catalog.live = (0..4).map(|at| LivePlay { map: at, at: 1000 + at as i64, ..play.clone() }).collect();
        catalog.people.clear();
        catalog.friends.clear();
        catalog.me = None;
        let wanted: Vec<String> = catalog.pictures_with(1).into_iter().map(|(url, _)| url).collect();
        assert_eq!(wanted, [catalog.maps[3].card().expect("a picture")], "the feed opens on the newest play");
        let wanted: Vec<String> = catalog.pictures_with(2).into_iter().map(|(url, _)| url).collect();
        assert_eq!(wanted, [catalog.maps[3].card().expect("a picture"), catalog.maps[2].card().expect("a picture")]);
        assert_eq!(catalog.front_pictures(1), [(catalog.maps[3].card().expect("a picture"), 400)], "before the feed is opened only its first rows are fetched");
        catalog.people = Catalog::staged(vec![shape.clone()], "someone", 2000).people;
        for (at, person) in catalog.people.iter_mut().enumerate() {
            person.avatar = format!("https://a.ppy.sh/{at}");
            person.cover = format!("https://assets.ppy.sh/user-profile-covers/{at}.jpg");
        }
        let front = catalog.front_pictures(0);
        assert!(!front.is_empty() && front.len() == catalog.people.len() && front.iter().all(|(url, side)| *side == 128 && url.starts_with("https://a.ppy.sh/")), "faces are fetched for everyone, covers wait until they are drawn: {front:?}");
        assert!(catalog.pictures_with(0).iter().any(|(url, side)| *side == BACKDROP && url.contains("user-profile-covers")));
        let every: Vec<String> = catalog.pictures_with(usize::MAX).into_iter().map(|(url, _)| url).collect();
        assert!(front.iter().all(|(url, _)| every.contains(url)), "the front is a part of what the catalogue knows the size of");
    }

    #[test]
    fn the_bot_card_borrows_what_osu_says_of_its_plays() {
        let bot = wire::Card {
            username: "NaumRedlo".into(),
            top_scores: vec![wire::Score { title: "Bluenation".into(), version: "Grace".into(), pp: 386.0, max_combo: 1705.0, ..wire::Score::default() }],
            ..wire::Card::default()
        };
        let osu = wire::Card {
            rank_history: vec![52_555.0, 52_567.0],
            top_scores: vec![wire::Score { title: "Bluenation".into(), version: "grace".into(), great: 1695.0, ok: 9.0, stars: 6.67, bpm: 180.0, length: 320.0, played: "2026-05-11T13:10:05Z".into(), beatmapset_id: 707_032.0, ..wire::Score::default() }],
            ..wire::Card::default()
        };
        let made = wire::enriched(Some(&bot), Some(&osu)).expect("a card");
        let score = &made.top_scores[0];
        assert_eq!((score.great, score.ok, score.stars, score.bpm, score.length), (1695.0, 9.0, 6.67, 180.0, 320.0));
        assert_eq!(score.max_combo, 1705.0, "what the bot knew stays");
        assert_eq!(score.cover().as_deref(), Some("https://assets.ppy.sh/beatmaps/707032/covers/cover.jpg"));
        assert_eq!(made.rank_history, vec![52_555.0, 52_567.0]);
        assert_eq!(wire::enriched(None, Some(&osu)).map(|card| card.top_scores.len()), Some(1));
        assert_eq!(wire::enriched(None, None), None);
    }

    #[test]
    fn a_week_starts_on_a_moscow_monday() {
        assert_eq!(moscow_monday(1_790_215_719), 1_789_938_000);
        assert_eq!(moscow_monday(1_789_938_000), 1_789_938_000);
        assert_eq!(moscow_monday(1_789_937_999), 1_789_938_000 - 7 * 86_400);
    }

    #[test]
    fn country_rank_observations_survive_updates_without_mixing_players_or_countries() {
        let day = 20_000 * 86_400;
        let mut previous = wire::Card { osu_id: 1.0, username: "Player".into(), country: "RU".into(), country_rank: 500.0, ..wire::Card::default() };
        previous.remember_country_rank(None, day);
        let mut fresh = wire::Card { country_rank: 480.0, country_rank_samples: Vec::new(), ..previous.clone() };
        fresh.remember_country_rank(Some(&previous), day + 60);
        assert_eq!(fresh.country_rank_samples, vec![(day + 60, 480.0)]);
        let mut next = wire::Card { country_rank: 450.0, country_rank_samples: Vec::new(), ..fresh.clone() };
        next.remember_country_rank(Some(&fresh), day + 86_400);
        assert_eq!(next.country_rank_samples, vec![(day + 60, 480.0), (day + 86_400, 450.0)]);
        let encoded = serde_json::to_vec(&next).unwrap();
        let decoded: wire::Card = serde_json::from_slice(&encoded).unwrap();
        assert_eq!(decoded.country_rank_samples, next.country_rank_samples);
        for (id, country) in [(2.0, "RU"), (1.0, "FR")] {
            let mut other = wire::Card { osu_id: id, country: country.into(), country_rank_samples: Vec::new(), ..next.clone() };
            other.remember_country_rank(Some(&next), day + 2 * 86_400);
            assert_eq!(other.country_rank_samples.len(), 1);
        }
        next.remember_country_rank(None, day + 100 * 86_400);
        assert_eq!(next.country_rank_samples.len(), 1);
    }

    #[test]
    fn live_profile_updates_presence_and_keeps_country_history_separate_from_world_rank() {
        let mut bot = wire::Card { username: "Player".into(), country: "RU".into(), country_rank_history: vec![500.0, 450.0], ..wire::Card::default() };
        let mut osu = wire::Card { username: "Player".into(), country: "RU".into(), country_rank: 412.0, is_online: true, rank_history: vec![15_000.0, 14_000.0], ..wire::Card::default() };
        let online = wire::enriched(Some(&bot), Some(&osu)).unwrap();
        assert!(online.is_online);
        assert_eq!(online.country_rank_history, vec![500.0, 450.0]);
        assert_eq!(online.rank_history, vec![15_000.0, 14_000.0]);
        bot.is_online = true;
        osu.is_online = false;
        assert!(!wire::enriched(Some(&bot), Some(&osu)).unwrap().is_online);
        osu.username = "Someone else".into();
        assert_eq!(wire::enriched(Some(&bot), Some(&osu)).unwrap(), bot);
    }

    #[test]
    fn every_title_the_catalogue_names_is_known() {
        let catalog = Catalog::staged(Vec::new(), "", 0);
        for person in &catalog.people {
            for code in person.titles.iter().chain(person.title.iter()) {
                assert!(catalog.title_of(code).is_some(), "{} holds an unknown title {code}", person.name);
            }
            if let Some(worn) = &person.title {
                assert!(person.titles.contains(worn), "{} wears a title they do not hold", person.name);
            }
        }
        for happening in &catalog.feed {
            if let Kind::Title(code) = &happening.kind {
                assert!(catalog.people[happening.who].titles.contains(code));
            }
        }
    }

    #[test]
    fn a_single_position_matches_every_leaderboard_including_ties() {
        let mut catalog = Catalog::staged(Vec::new(), "", 0);
        catalog.people.push(catalog.people[0].clone());
        catalog.people.push(catalog.people[1].clone());
        for board in Board::ALL {
            for (index, player) in catalog.ranked(board).into_iter().enumerate() {
                assert_eq!(catalog.position_on(board, player), Some(index + 1), "{board:?} / {player}");
            }
            assert_eq!(catalog.position_on(board, catalog.people.len()), None);
        }
    }

    #[test]
    fn group_standing_is_hidden_without_a_bot_group_and_ignores_outsiders() {
        let said: wire::Community = serde_json::from_str(ANSWER).expect("the answer reads");
        let mut catalog = Catalog::from_wire(said);
        assert_eq!(catalog.group_position_on(Board::Pp, 0), Some((1, 2)));
        assert_eq!(catalog.group_position_on(Board::Pp, 1), Some((2, 2)));
        catalog.people.push(Person { name: "Outsider".into(), pp: 99_999, outside: true, ..Person::default() });
        assert_eq!(catalog.group_position_on(Board::Pp, 0), Some((1, 2)), "outsiders never shift group places");
        assert_eq!(catalog.group_position_on(Board::Pp, 2), None, "outsiders have no group place");
        catalog.chat = None;
        assert_eq!(catalog.group_position_on(Board::Pp, 0), None, "unlinked accounts without a group have no group place");
    }

    #[test]
    fn a_board_ranks_from_the_top() {
        let catalog = Catalog::staged(Vec::new(), "", 0);
        let by_pp = catalog.ranked(Board::Pp);
        assert_eq!(catalog.people[by_pp[0]].name, "kotofey");
        let values: Vec<f64> = by_pp.iter().map(|at| Board::Pp.value(&catalog.people[*at])).collect();
        assert!(values.windows(2).all(|pair| pair[0] >= pair[1]));
    }

    #[test]
    fn every_live_play_is_by_someone_on_some_map() {
        let catalog = Catalog::staged(Vec::new(), "", 0);
        assert!(catalog.live.len() > 6);
        assert!(catalog.live.iter().all(|play| play.who < catalog.people.len() && play.map < catalog.maps.len()));
    }

    #[test]
    fn the_person_opening_the_catalogue_is_in_it() {
        let catalog = Catalog::staged(Vec::new(), "@someone", 0);
        assert_eq!(catalog.you().map(|you| you.name.as_str()), Some("someone"));
    }

    const ANSWER: &str = r#"{
        "chat": -1001, "group": "Osu Squad", "week": 39, "at": 1790157600,
        "people": [
            {"id": 8, "name": "kotofey", "country": "RU", "pp": 12480, "rank": 3402, "accuracy": 98.61, "titles": ["hdhr_fc7"], "title": "hdhr_fc7",
             "avatar": "https://a.ppy.sh/80", "moved": [0, 1, 0, 0, 0, 0], "gained": [12.5, 0, 0, 0, 0, 0],
             "top": [{"map": {"beatmap": 3, "set": 4, "artist": "xi", "title": "FREEDOM DiVE", "version": "FOUR DIMENSIONS", "stars": 7.2}, "pp": 611.2, "accuracy": 99.21, "mods": ["HD", "HR"], "grade": "SS", "at": 1790000000}]},
            {"id": 7, "name": "NaumRedlo", "country": "RU", "pp": 9870, "rank": 11402, "you": true, "titles": ["wysi"], "title": "wysi"}
        ],
        "live": [
            {"who": 8, "passed": true, "map": {"set": 9, "artist": "Phoneboy", "title": "Nevermind", "version": "Insane"}, "pp": 530.0, "accuracy": 99.4, "mods": ["HD", "HR"], "grade": "S", "at": 1790157500},
            {"who": 7, "map": {"set": 4, "artist": "xi", "title": "FREEDOM DiVE", "version": "FOUR DIMENSIONS"}, "pp": 312.0, "accuracy": 96.7, "mods": [], "grade": "A", "at": 1790157000},
            {"who": 99, "map": {}, "pp": 1.0, "accuracy": 1.0, "grade": "D", "at": 1}
        ],
        "happened": [
            {"who": 7, "kind": "title", "title": "wysi", "at": 1790150000},
            {"who": 7, "kind": "climb", "board": "pp", "from": 3, "to": 2, "at": 1790100000},
            {"who": 8, "kind": "top_play", "place": 1, "at": 1790000000, "play": {"map": {"set": 4, "artist": "xi", "title": "FREEDOM DiVE", "version": "FOUR DIMENSIONS"}, "pp": 611.2, "accuracy": 99.21, "mods": ["HD", "HR"], "grade": "SS"}},
            {"who": 7, "kind": "something new", "at": 1}
        ],
        "titles": [{"code": "wysi", "rarity": "uncommon", "name": "WYSI", "name_ru": "WYSI", "about": "727", "about_ru": "727"},
                   {"code": "hdhr_fc7", "rarity": "legendary", "name": "Double Sentence", "name_ru": "Двойной приговор", "about": "a", "about_ru": "б"}],
        "me": {"id": 7, "name": "NaumRedlo", "pp": 9870, "you": true, "cover": "https://assets.ppy.sh/user-profile-covers/7/c.jpg",
               "recent": [{"passed": false, "map": {"set": 9, "artist": "Phoneboy", "title": "Nevermind", "version": "Insane"}, "pp": 0, "accuracy": 80.0, "grade": "F", "at": 1790157400}],
               "duels": [3, 1], "points": 120}
    }"#;

    #[test]
    fn a_top_play_brings_its_whole_result_even_when_it_is_not_among_the_best_five() {
        let said: wire::Community = serde_json::from_str(
            r#"{"people": [{"id": 7, "name": "NaumRedlo", "you": true}],
                "happened": [{"who": 7, "kind": "top_play", "place": 37, "at": 1790000000,
                    "play": {"id": 5, "map": {"beatmap": 3, "set": 4, "artist": "xi", "title": "FREEDOM DiVE", "version": "FOUR DIMENSIONS"}, "score": 912345, "pp": 211.4, "accuracy": 97.3,
                             "mods": ["HD"], "grade": "A", "combo": 1204, "counts": [1500, 30, 2, 4], "at": 1790000000}}]}"#,
        )
        .expect("the answer reads");
        let catalog = Catalog::from_wire(said);
        assert!(catalog.people[0].top.is_empty());
        let Kind::TopPlay { place, more, .. } = &catalog.feed[0].kind else {
            panic!("not a top play: {:?}", catalog.feed[0].kind);
        };
        assert_eq!((*place, more.combo, more.counts, more.score), (37, Some(1204), [Some(1500), Some(30), Some(2), Some(4)], 912_345));
        let scored = crate::community_screen::Scored::of(&catalog, catalog.feed[0].who, more, true).expect("a result to open");
        assert_eq!((scored.name.as_str(), scored.map.beatmap, scored.map.line.as_str()), ("NaumRedlo", Some(3), "xi — FREEDOM DiVE [FOUR DIMENSIONS]"));
    }

    #[test]
    fn every_player_joins_the_chat_after_its_own_people_and_leaves_them_as_they_were() {
        let said: wire::Community = serde_json::from_str(ANSWER).expect("the answer reads");
        let mut catalog = Catalog::from_wire(said);
        catalog.people[0].player = Some(80);
        catalog.people[1].player = Some(70);
        let before: Vec<(i64, String)> = catalog.people.iter().map(|person| (person.id, person.name.clone())).collect();
        let feed_before: Vec<usize> = catalog.feed.iter().map(|happened| happened.who).collect();
        let everyone: Vec<wire::Person> = serde_json::from_str(r#"[
            {"id": 81, "player": 80, "name": "kotofey", "pp": 12480},
            {"id": 71, "player": 70, "name": "NaumRedlo", "pp": 9870, "you": true},
            {"id": 300, "player": 30, "name": "Mirrorwave", "pp": 11215, "gained": [0, 0, 0, 0, 0, 0]},
            {"id": 400, "name": "lumen", "pp": 3402}
        ]"#).expect("the list reads");
        catalog.welcome(&everyone);
        let names: Vec<&str> = catalog.people.iter().map(|person| person.name.as_str()).collect();
        assert_eq!(names, ["kotofey", "NaumRedlo", "Mirrorwave", "lumen"], "someone came twice or the chat's own people moved");
        assert!(!catalog.people[0].outside && !catalog.people[1].outside);
        assert!(catalog.people[2].outside && catalog.people[3].outside);
        assert_eq!(catalog.feed.iter().map(|happened| happened.who).collect::<Vec<_>>(), feed_before, "the feed now points at other people");
        let weekly = crate::community_screen::standings(&catalog, Board::Pp, crate::community_screen::Standing::Adaptive);
        assert!(weekly.order.iter().all(|(who, _)| !catalog.people[*who].outside), "a player without a week in this chat is ranked for the week");
        let general = crate::community_screen::standings(&catalog, Board::Pp, crate::community_screen::Standing::General);
        assert_eq!(catalog.people[general.order[0].0].name, "kotofey");
        assert!(general.order.iter().all(|(who, _)| !catalog.people[*who].outside), "the chat ranking must exclude server-only players");

        catalog.welcome(&everyone);
        assert_eq!(catalog.people.len(), 4, "welcoming twice doubled the outsiders");
        catalog.farewell();
        assert_eq!(catalog.people.iter().map(|person| (person.id, person.name.clone())).collect::<Vec<_>>(), before);
    }

    #[test]
    fn the_bots_answer_becomes_a_catalogue() {
        let said: wire::Community = serde_json::from_str(ANSWER).expect("the answer reads");
        let catalog = Catalog::from_wire(said);
        assert!(!catalog.staged);
        assert_eq!(catalog.group, "Osu Squad");
        assert_eq!(catalog.people.len(), 2);
        assert_eq!(catalog.you().map(|you| you.name.as_str()), Some("NaumRedlo"));
        assert_eq!(catalog.live.len(), 2, "a play by someone unknown is left out");
        assert!(catalog.live[0].at < catalog.live[1].at, "the pool runs oldest first, the newest last");
        assert_eq!(catalog.people[catalog.live[1].who].name, "kotofey");
        assert_eq!(catalog.maps.iter().filter(|map| map.line == "xi — FREEDOM DiVE [FOUR DIMENSIONS]").count(), 1, "one map, one entry");
        assert_eq!(catalog.feed.len(), 3);
        assert!(matches!(catalog.feed[1].kind, Kind::Climb { board: Board::Pp, from: 3, to: 2 }));
        assert_eq!(catalog.title_of("hdhr_fc7").map(|title| title.name(crate::lang::Lang::Ru)), Some("Двойной приговор"));
        let me = catalog.me.as_ref().expect("the person");
        assert_eq!(me.duels, [3, 1]);
        assert_eq!(me.recent.len(), 1);
        let wanted: Vec<String> = catalog.pictures().into_iter().map(|(url, _)| url).collect();
        assert!(wanted.contains(&"https://a.ppy.sh/80".to_owned()));
        assert!(wanted.contains(&"https://assets.ppy.sh/beatmaps/4/covers/card.jpg".to_owned()));
    }

    #[test]
    fn a_country_names_its_flag_the_way_osu_files_it() {
        assert_eq!(wire::flag_url("ru").as_deref(), Some("https://osu.ppy.sh/assets/images/flags/1f1f7-1f1fa.svg"));
        assert_eq!(wire::flag_url("—"), None);
    }

    #[test]
    fn friends_arrive_into_the_catalogue() {
        let said: wire::Friends = serde_json::from_str(r#"{"friends": [{"name": "Riv3r", "country": "DE", "pp": 10440, "rank": 7310, "online": true}]}"#).unwrap();
        let mut catalog = Catalog::from_wire(wire::Community::default());
        assert_eq!(catalog.friends_state, Friends::Waiting);
        catalog.take_friends(said.friends);
        assert_eq!(catalog.friends_state, Friends::Ready);
        assert_eq!(catalog.friends[0].minutes_away(0), 0);
    }

    #[test]
    fn server_outsiders_from_wire_survive_welcome_and_farewell() {
        let mut said: wire::Community = serde_json::from_str(ANSWER).expect("the answer reads");
        said.people.push(wire::Person { id: -55, player: Some(55), name: "ServerOnly".into(), pp: 7777, outside: true, ..wire::Person::default() });
        said.live.push(wire::Live { who: -55, passed: true, play: wire::Play { pp: 300.0, accuracy: 99.0, grade: "S".into(), at: Some(2_000_000_000), ..wire::Play::default() } });
        let mut catalog = Catalog::from_wire(said);
        assert_eq!(catalog.people.len(), 3);
        assert!(catalog.people[2].outside);
        let live_who = catalog.live.last().expect("live").who;
        assert_eq!(catalog.people[live_who].name, "ServerOnly");
        catalog.welcome(&[wire::Person { id: 999, player: Some(99), name: "Extra".into(), pp: 1000, ..wire::Person::default() }]);
        assert_eq!(catalog.people.len(), 4);
        assert_eq!(catalog.people[live_who].name, "ServerOnly");
        catalog.farewell();
        assert_eq!(catalog.people.len(), 3);
        assert_eq!(catalog.people[live_who].name, "ServerOnly");
    }
}
