//! Plain data structs shared between the GUI and the backend trait.
//! No network, no login, no platform code lives here.

use std::time::{Duration, Instant};

use crate::backend::{BackendResult, StreamBackend};
use std::sync::{mpsc, Arc, Mutex};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Live,
    Chat,
    Stats,
    Audience,
    Safety,
}

impl Tab {
    pub const ALL: &'static [Tab] = &[Tab::Live, Tab::Chat, Tab::Stats, Tab::Audience, Tab::Safety];

    pub fn label(self) -> &'static str {
        match self {
            Tab::Live => "LIVE",
            Tab::Chat => "Chat",
            Tab::Stats => "Stats",
            Tab::Audience => "Audience",
            Tab::Safety => "Safety",
        }
    }
}

macro_rules! labelled_enum {
    ($name:ident, $default:ident, $(($variant:ident, $label:expr)),+ $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name {
            $($variant),+
        }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),+];

            pub fn label(self) -> &'static str {
                match self {
                    $($name::$variant => $label),+
                }
            }
        }

        impl Default for $name {
            fn default() -> Self {
                $name::$default
            }
        }
    };
}

labelled_enum!(
    Topic,
    Gaming,
    (Gaming, "Gaming"),
    (JustChatting, "Just chatting"),
    (Music, "Music"),
    (Sports, "Sports"),
    (Education, "Education"),
    (Other, "Other"),
);

labelled_enum!(
    Game,
    LeMansUltimate,
    (LeMansUltimate, "Le Mans Ultimate"),
    (AssettoCorsaCompetizione, "Assetto Corsa Competizione"),
    (IRacing, "iRacing"),
    (ApexLegends, "Apex Legends"),
    (Valorant, "VALORANT"),
    (Minecraft, "Minecraft"),
    (Other, "Other game"),
);

/// Which external encoder will push the RTMP feed. This app never encodes.
labelled_enum!(
    ClientMode,
    Obs,
    (Obs, "OBS Studio"),
    (Streamlabs, "Streamlabs Desktop"),
    (CustomRtmp, "Custom RTMP client"),
);

labelled_enum!(
    Region,
    Auto,
    (Auto, "Auto"),
    (Japan, "Japan (Tokyo)"),
    (Singapore, "Singapore"),
    (UsWest, "US West"),
    (EuWest, "EU West"),
);

/// The stream-setup form on the LIVE tab. Also the request object handed to
/// `StreamBackend::generate_stream_key`.
#[derive(Debug, Clone, PartialEq)]
pub struct StreamSetupForm {
    pub title: String,
    pub topic: Topic,
    pub game: Game,
    pub client_mode: ClientMode,
    pub region: Region,
    pub replay: bool,
    pub category_id: String,
    pub category_name: String,
    pub mature: bool,
}

impl Default for StreamSetupForm {
    fn default() -> Self {
        Self {
            title: "Le Mans Ultimate endurance".to_owned(),
            topic: Topic::Gaming,
            game: Game::LeMansUltimate,
            client_mode: ClientMode::Obs,
            region: Region::Auto,
            replay: true,
            category_id: String::new(),
            category_name: "Other".to_owned(),
            mature: false,
        }
    }
}

impl StreamSetupForm {
    pub fn title_valid(&self) -> bool {
        !self.title.trim().is_empty() && self.title.chars().count() <= 100
    }
}

/// What the backend hands back for OBS: paste `stream_url` + `stream_key`
/// into OBS → Settings → Stream. `share_url` is the public watch link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamCredentials {
    pub stream_url: String,
    pub stream_key: String,
    pub share_url: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveStatus {
    Offline,
    /// Key generated, not yet live.
    Ready,
    Live,
    Paused,
}

impl LiveStatus {
    pub fn label(self) -> &'static str {
        match self {
            LiveStatus::Offline => "Offline",
            LiveStatus::Ready => "Ready to go live",
            LiveStatus::Live => "LIVE",
            LiveStatus::Paused => "Paused",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountInfo {
    pub handle: String,
    pub display_name: String,
    pub logged_in: bool,
    pub can_be_live: bool,
    pub application_status: String,
}
impl Default for AccountInfo {
    fn default() -> Self {
        Self {
            handle: "Not logged in".into(),
            display_name: String::new(),
            logged_in: false,
            can_be_live: false,
            application_status: String::new(),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    pub name: String,
    pub game_mask_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProxyStatus {
    pub connected: bool,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatMessage {
    pub user: String,
    pub text: String,
    pub is_moderator: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StatsSnapshot {
    pub viewers: u64,
    pub peak_viewers: u64,
    pub likes: u64,
    pub comments: u64,
    pub new_followers: u64,
    pub diamonds: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NamedShare {
    pub label: String,
    /// 0.0..=1.0
    pub share: f32,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AudienceSnapshot {
    pub regions: Vec<NamedShare>,
    pub age_groups: Vec<NamedShare>,
    pub gender: Vec<NamedShare>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafetySettings {
    pub comment_filter: bool,
    pub follower_only_chat: bool,
    pub mute_spam_accounts: bool,
    /// One blocked keyword per line.
    pub blocked_keywords: String,
}

impl Default for SafetySettings {
    fn default() -> Self {
        Self {
            comment_filter: true,
            follower_only_chat: false,
            mute_spam_accounts: true,
            blocked_keywords: String::new(),
        }
    }
}

/// Whole GUI state. Panels mutate this; the backend is only touched through
/// the `StreamBackend` trait object.
enum PendingResult {
    Login(BackendResult<AccountInfo>),
    Search(BackendResult<Vec<Category>>),
    Generate(BackendResult<StreamCredentials>),
    End(BackendResult<()>),
}
pub struct AppState {
    pub tab: Tab,
    pub form: StreamSetupForm,
    pub credentials: Option<StreamCredentials>,
    pub show_key: bool,
    pub status: LiveStatus,
    pub account: AccountInfo,
    pub proxy: ProxyStatus,
    pub chat: Vec<ChatMessage>,
    pub chat_input: String,
    pub pinned_message: Option<String>,
    pub stats: StatsSnapshot,
    pub audience: AudienceSnapshot,
    pub safety: SafetySettings,
    /// Transient feedback line ("Copied stream key", backend errors, ...).
    pub notice: Option<String>,
    live_since: Option<Instant>,
    paused_at: Option<Instant>,
    pub backend: Arc<Mutex<Box<dyn StreamBackend>>>,
    pub category_query: String,
    pub categories: Vec<Category>,
    pub busy: Option<String>,
    pending: Option<mpsc::Receiver<PendingResult>>,
}

impl AppState {
    pub fn new(backend: Box<dyn StreamBackend>) -> Self {
        let backend = Arc::new(Mutex::new(backend));
        let (account, proxy, chat, stats, audience, safety) = {
            let mut b = backend.lock().unwrap();
            (
                b.account(),
                b.proxy_status(),
                b.chat_messages(),
                b.stats(),
                b.audience(),
                b.safety_settings(),
            )
        };
        Self {
            tab: Tab::Live,
            form: StreamSetupForm::default(),
            credentials: None,
            show_key: false,
            status: LiveStatus::Offline,
            account,
            proxy,
            chat,
            chat_input: String::new(),
            pinned_message: None,
            stats,
            audience,
            safety,
            notice: None,
            live_since: None,
            paused_at: None,
            backend,
            category_query: "Le Mans Ultimate".to_owned(),
            categories: Vec::new(),
            busy: None,
            pending: None,
        }
    }

    fn spawn(
        &mut self,
        label: &str,
        f: impl FnOnce(&mut Box<dyn StreamBackend>) -> PendingResult + Send + 'static,
    ) {
        if self.busy.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let backend = Arc::clone(&self.backend);
        self.busy = Some(label.to_owned());
        self.pending = Some(rx);
        std::thread::spawn(move || {
            let result = {
                let mut b = backend.lock().unwrap();
                f(&mut b)
            };
            let _ = tx.send(result);
        });
    }
    pub fn login(&mut self) {
        self.notice = Some("Browser opened — log in to Streamlabs/TikTok there.".into());
        self.spawn("Logging in…", |b| PendingResult::Login(b.login()));
    }
    pub fn search_categories(&mut self) {
        let q = self.category_query.clone();
        self.spawn("Searching games…", move |b| {
            PendingResult::Search(b.search_categories(&q))
        });
    }
    pub fn generate_key(&mut self) {
        if !self.account.logged_in {
            self.notice = Some("Login first.".into());
            return;
        }
        if !self.form.title_valid() {
            self.notice = Some("Give the stream a title first (max 100 characters).".into());
            return;
        }
        let form = self.form.clone();
        self.spawn("Creating LIVE room…", move |b| {
            PendingResult::Generate(b.generate_stream_key(&form))
        });
    }
    pub fn end_stream(&mut self) {
        self.spawn("Ending stream…", |b| PendingResult::End(b.end_stream()));
    }
    pub fn poll(&mut self) {
        let Some(rx) = &self.pending else { return };
        match rx.try_recv() {
            Ok(result) => {
                self.pending = None;
                self.busy = None;
                match result {
                    PendingResult::Login(Ok(account)) => {
                        self.notice = Some(if account.can_be_live {
                            format!("Logged in as {} — can go live.", account.handle)
                        } else {
                            format!(
                                "Logged in as {} (can_be_live=false, status: {}) — Go Live still enabled, TikTok decides.",
                                account.handle, account.application_status
                            )
                        });
                        self.account = account;
                        self.proxy = self.backend.lock().unwrap().proxy_status();
                        self.search_categories();
                    }
                    PendingResult::Login(Err(e)) => {
                        self.notice = Some(format!("Login failed: {e}"))
                    }
                    PendingResult::Search(Ok(cats)) => {
                        let found_lmu = cats
                            .iter()
                            .any(|c| c.name.eq_ignore_ascii_case("Le Mans Ultimate"));
                        self.categories = cats;
                        self.notice = Some(if found_lmu {
                            "Le Mans Ultimate found — select it below.".into()
                        } else {
                            "Le Mans Ultimate not in TikTok catalogue — category stays Other; keep it in the title.".into()
                        });
                    }
                    PendingResult::Search(Err(e)) => {
                        self.notice = Some(format!("Game search failed: {e}"))
                    }
                    PendingResult::Generate(Ok(creds)) => {
                        self.credentials = Some(creds);
                        self.show_key = false;
                        self.status = LiveStatus::Live;
                        self.live_since = Some(Instant::now());
                        self.paused_at = None;
                        self.notice = Some(
                            "LIVE room created — paste URL+key into OBS and Start Streaming now."
                                .into(),
                        );
                    }
                    PendingResult::Generate(Err(e)) => {
                        self.notice = Some(format!("Could not go live: {e}"))
                    }
                    PendingResult::End(Ok(())) => {
                        self.credentials = None;
                        self.status = LiveStatus::Offline;
                        self.live_since = None;
                        self.paused_at = None;
                        self.notice = Some("Stream ended. Stop OBS streaming too.".into());
                    }
                    PendingResult::End(Err(e)) => self.notice = Some(format!("{e}")),
                }
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => {
                self.pending = None;
                self.busy = None;
            }
        }
    }
    pub fn save_safety(&mut self) {
        let settings = self.safety.clone();
        match self.backend.lock().unwrap().save_safety_settings(&settings) {
            Ok(()) => self.notice = Some("Safety settings saved (local only).".into()),
            Err(err) => self.notice = Some(format!("Could not save safety settings: {err}")),
        }
    }
    pub fn send_chat(&mut self) {
        let text = self.chat_input.trim().to_owned();
        if text.is_empty() {
            return;
        }
        match self.backend.lock().unwrap().send_chat_message(&text) {
            Ok(message) => {
                self.chat.push(message);
                self.chat_input.clear();
            }
            Err(err) => self.notice = Some(format!("{err}")),
        }
    }
    /// Time spent live, excluding pauses. `None` when not live/paused.
    pub fn elapsed(&self) -> Option<Duration> {
        let since = self.live_since?;
        match self.paused_at {
            Some(paused_at) => Some(paused_at.duration_since(since)),
            None => Some(since.elapsed()),
        }
    }
}

pub fn fmt_duration(duration: Duration) -> String {
    let secs = duration.as_secs();
    format!(
        "{:02}:{:02}:{:02}",
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}
