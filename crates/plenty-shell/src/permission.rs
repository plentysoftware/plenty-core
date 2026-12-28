//! Permissions (docs/SHELL.md "Permissions"; Plenty Core 0.34.0, plan 3.1): one at a time, each to its own switch, and
//! back to the app by itself.
//!
//! - A [`Need`] is one thing the app can't do without: a runtime permission (the camera), a special switch (All files
//!   access, exact alarms), or a default-app role.
//! - [`state`] says whether it's allowed, whether Android will still ask, or whether only Settings can change it now.
//! - [`fix`] asks for one, the closest way Android allows ([`route`]: Android's own question, else the exact switch's
//!   page, else App info with a one-line guide, [`guide`]), and answers once with the result. While a Settings page is
//!   in front, the shell's `PlentyPermissionWatch` checks every half second for two minutes; when it's allowed, the
//!   page closes and the app comes back by itself, or, where Android won't let it, a quiet notification "Allowed. Back
//!   to <App>" does. Back always returns, and answers with what the phone says then.
//! - [`Needs::next`] is the first of an app's needs that isn't allowed: the app shows that one, and only that one, in a
//!   `NeedCard` (plenty-ui), then the next after it's fixed.
//! - The needs an app asks for during setup and those asked at first use are in Core's family list
//!   (`crates/plenty-model/family.toml`, plan 3.2): [`setup_needs`], [`first_use_needs`], and [`SetupNeeds`] for the
//!   setup step with its "Not now".
//!
//! Which route a need takes on each Android version is plain Rust, tested on the computer:
//!
//! ```
//! use plenty_shell::permission::{route, Need, Page, Route, State};
//! assert_eq!(
//!     route(Need::Camera, 34, State::CanAsk),
//!     Route::Ask { permissions: vec!["android.permission.CAMERA"], after: vec![] }
//! );
//! match route(Need::AllFiles, 34, State::CanAsk) {
//!     Route::Page { action, data, .. } => {
//!         assert_eq!(action, "android.settings.MANAGE_APP_ALL_FILES_ACCESS_PERMISSION");
//!         assert_eq!(data, Page::Package);
//!     }
//!     other => panic!("{other:?}"),
//! }
//! assert_eq!(route(Need::ExactAlarms, 30, State::Granted), Route::Nothing);
//! ```
//!
//! Before 0.34.0 apps asked with [`ask`] (several at once, no answer) and checked again with [`has`]; both stay.

use crate::telecom::Role;
use plenty_ui::words::{fill, word};

/// Notifications, from Android 13.
pub const NOTIFICATIONS: &str = "android.permission.POST_NOTIFICATIONS";
/// The camera (scanning a code).
pub const CAMERA: &str = "android.permission.CAMERA";

const MICROPHONE: &str = "android.permission.RECORD_AUDIO";
const FINE: &str = "android.permission.ACCESS_FINE_LOCATION";
const COARSE: &str = "android.permission.ACCESS_COARSE_LOCATION";
const BACKGROUND: &str = "android.permission.ACCESS_BACKGROUND_LOCATION";
const IMAGES: &str = "android.permission.READ_MEDIA_IMAGES";
const VIDEO: &str = "android.permission.READ_MEDIA_VIDEO";
const READ_STORAGE: &str = "android.permission.READ_EXTERNAL_STORAGE";
const WRITE_STORAGE: &str = "android.permission.WRITE_EXTERNAL_STORAGE";
const CONTACTS: [&str; 2] = [
    "android.permission.READ_CONTACTS",
    "android.permission.WRITE_CONTACTS",
];
const CALENDAR: [&str; 2] = [
    "android.permission.READ_CALENDAR",
    "android.permission.WRITE_CALENDAR",
];
const PHONE: [&str; 6] = [
    "android.permission.READ_PHONE_STATE",
    "android.permission.READ_PHONE_NUMBERS",
    "android.permission.CALL_PHONE",
    "android.permission.ANSWER_PHONE_CALLS",
    "android.permission.READ_CALL_LOG",
    "android.permission.WRITE_CALL_LOG",
];
const SMS: [&str; 5] = [
    "android.permission.READ_SMS",
    "android.permission.SEND_SMS",
    "android.permission.RECEIVE_SMS",
    "android.permission.RECEIVE_MMS",
    "android.permission.RECEIVE_WAP_PUSH",
];
const BLUETOOTH: [&str; 2] = [
    "android.permission.BLUETOOTH_SCAN",
    "android.permission.BLUETOOTH_CONNECT",
];
const NEARBY_WIFI: &str = "android.permission.NEARBY_WIFI_DEVICES";
const ACTIVITY: &str = "android.permission.ACTIVITY_RECOGNITION";
/// Asking to leave battery optimisation needs this in the app's manifest (only apps that need it declare it, 5.4).
pub const BATTERY_ASK: &str = "android.permission.REQUEST_IGNORE_BATTERY_OPTIMIZATIONS";

const APP_INFO: &str = "android.settings.APPLICATION_DETAILS_SETTINGS";

/// One thing an app can't do without, asked for one at a time.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Need {
    /// Notifications (asked from Android 13; a switch in the app's notification settings on any Android).
    Notifications,
    /// The camera.
    Camera,
    /// The microphone.
    Microphone,
    /// Location while the app is open (precise where the app declares it, else rough).
    Location,
    /// Location all the time ("Allow all the time"), after [`Need::Location`].
    LocationAlways,
    /// Photos.
    Photos,
    /// Photos and videos.
    PhotosAndVideos,
    /// All files access (Android 11 and newer; reading and writing storage before).
    AllFiles,
    /// Manage media: moving photos to the bin without asking each time (Android 12 and newer).
    ManageMedia,
    /// Contacts.
    Contacts,
    /// The phone's calendars.
    Calendar,
    /// Calls and the call log.
    Phone,
    /// Texts.
    Sms,
    /// Nearby devices (Bluetooth and Wi-Fi devices, Android 12 and newer).
    NearbyDevices,
    /// Physical activity (steps, Android 10 and newer).
    Activity,
    /// Alarms and reminders at the exact minute (Android 12 and newer).
    ExactAlarms,
    /// Full-screen alarms over the lock screen (Android 14 and newer).
    FullScreen,
    /// Running in the background without battery limits.
    Battery,
    /// Showing over other apps.
    Overlay,
    /// Health Connect (its own permission screen).
    HealthConnect,
    /// Being the phone's default app for a role (phone, texting).
    DefaultRole(Role),
}

impl Need {
    /// Every need, in the family's order of how bad it is to go without (the order the Standard's table lists them).
    pub const ALL: [Need; 22] = [
        Need::DefaultRole(Role::Dialer),
        Need::DefaultRole(Role::Sms),
        Need::Contacts,
        Need::Phone,
        Need::Sms,
        Need::AllFiles,
        Need::PhotosAndVideos,
        Need::Photos,
        Need::Camera,
        Need::Microphone,
        Need::Location,
        Need::LocationAlways,
        Need::Calendar,
        Need::Notifications,
        Need::ExactAlarms,
        Need::FullScreen,
        Need::ManageMedia,
        Need::NearbyDevices,
        Need::Activity,
        Need::HealthConnect,
        Need::Battery,
        Need::Overlay,
    ];

    /// Its name in `family.toml` (`setup_needs`, `first_use_needs`).
    ///
    /// ```
    /// use plenty_shell::permission::Need;
    /// for n in Need::ALL {
    ///     assert_eq!(Need::from_name(n.name()), Some(n));
    /// }
    /// assert_eq!(Need::from_name("role_sms").map(|n| n.name()), Some("role_sms"));
    /// assert_eq!(Need::from_name("nonsense"), None);
    /// ```
    pub fn name(self) -> &'static str {
        match self {
            Need::Notifications => "notifications",
            Need::Camera => "camera",
            Need::Microphone => "microphone",
            Need::Location => "location",
            Need::LocationAlways => "location_always",
            Need::Photos => "photos",
            Need::PhotosAndVideos => "photos_and_videos",
            Need::AllFiles => "all_files",
            Need::ManageMedia => "manage_media",
            Need::Contacts => "contacts",
            Need::Calendar => "calendar",
            Need::Phone => "phone",
            Need::Sms => "sms",
            Need::NearbyDevices => "nearby_devices",
            Need::Activity => "activity",
            Need::ExactAlarms => "exact_alarms",
            Need::FullScreen => "full_screen",
            Need::Battery => "battery",
            Need::Overlay => "overlay",
            Need::HealthConnect => "health_connect",
            Need::DefaultRole(Role::Dialer) => "role_dialer",
            Need::DefaultRole(Role::Sms) => "role_sms",
        }
    }

    /// The need with this name; None for a name Core doesn't know.
    pub fn from_name(name: &str) -> Option<Need> {
        Need::ALL.into_iter().find(|n| n.name() == name.trim())
    }

    /// Android's runtime permissions behind it on Android `sdk` (the app's manifest decides which of them it has).
    /// Empty for a special switch, and for one Android doesn't ask for on that version.
    ///
    /// ```
    /// use plenty_shell::permission::Need;
    /// assert_eq!(Need::Notifications.permissions(32), Vec::<&str>::new());
    /// assert_eq!(Need::Photos.permissions(33), vec!["android.permission.READ_MEDIA_IMAGES"]);
    /// assert_eq!(Need::Photos.permissions(30), vec!["android.permission.READ_EXTERNAL_STORAGE"]);
    /// ```
    pub fn permissions(self, sdk: i32) -> Vec<&'static str> {
        match self {
            Need::Notifications if sdk >= 33 => vec![NOTIFICATIONS],
            Need::Camera => vec![CAMERA],
            Need::Microphone => vec![MICROPHONE],
            Need::Location => vec![FINE, COARSE],
            Need::LocationAlways if sdk >= 29 => vec![BACKGROUND],
            Need::LocationAlways => vec![FINE, COARSE],
            Need::Photos if sdk >= 33 => vec![IMAGES],
            Need::PhotosAndVideos if sdk >= 33 => vec![IMAGES, VIDEO],
            Need::Photos | Need::PhotosAndVideos => vec![READ_STORAGE],
            Need::AllFiles if sdk < 30 => vec![READ_STORAGE, WRITE_STORAGE],
            Need::Contacts => CONTACTS.to_vec(),
            Need::Calendar => CALENDAR.to_vec(),
            Need::Phone => PHONE.to_vec(),
            Need::Sms => SMS.to_vec(),
            Need::NearbyDevices if sdk >= 33 => {
                let mut v = BLUETOOTH.to_vec();
                v.push(NEARBY_WIFI);
                v
            }
            Need::NearbyDevices if sdk >= 31 => BLUETOOTH.to_vec(),
            Need::Activity if sdk >= 29 => vec![ACTIVITY],
            _ => Vec::new(),
        }
    }

    /// Whether Android limits it at all on Android `sdk`: a need that came later than the phone's Android is simply
    /// allowed there (exact alarms before Android 12, physical activity before 10…).
    pub fn limited(self, sdk: i32) -> bool {
        match self {
            Need::ManageMedia | Need::ExactAlarms => sdk >= 31,
            Need::FullScreen => sdk >= 34,
            Need::NearbyDevices => sdk >= 31,
            Need::Activity => sdk >= 29,
            _ => true,
        }
    }

    /// The check the shell's `PlentyPermissionWatch` runs for it ("all:…" every declared permission, "any:…" one of
    /// them, or a switch's name).
    ///
    /// ```
    /// use plenty_shell::permission::Need;
    /// assert_eq!(
    ///     Need::Location.check(34),
    ///     "any:android.permission.ACCESS_FINE_LOCATION,android.permission.ACCESS_COARSE_LOCATION"
    /// );
    /// assert_eq!(Need::AllFiles.check(34), "allfiles");
    /// ```
    pub fn check(self, sdk: i32) -> String {
        match self {
            Need::Notifications => "notifications".into(),
            Need::AllFiles => "allfiles".into(),
            Need::ManageMedia => "media".into(),
            Need::ExactAlarms => "alarms".into(),
            Need::FullScreen => "fullscreen".into(),
            Need::Battery => "battery".into(),
            Need::Overlay => "overlay".into(),
            Need::HealthConnect => "never".into(),
            Need::DefaultRole(r) => format!("role:{}", r.android()),
            Need::Location => format!("any:{}", Need::Location.permissions(sdk).join(",")),
            Need::LocationAlways if sdk < 29 => Need::Location.check(sdk),
            n => format!("all:{}", n.permissions(sdk).join(",")),
        }
    }
}

/// Where a need stands on this phone.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    /// Allowed (or not limited on this Android).
    Granted,
    /// Android will ask, or its page can switch it on.
    CanAsk,
    /// Android won't ask any more ("Don't allow" twice): only Settings can change it.
    SettingsOnly,
    /// Not on this phone, or the app doesn't declare it: nothing to ask.
    NotOnThisPhone,
}

/// The state of a runtime permission from what Android says: never asked, or asked once and refused (Android shows
/// its "why"), can be asked; asked and refused twice can only be changed in Settings.
///
/// ```
/// use plenty_shell::permission::{asked_state, State};
/// assert_eq!(asked_state(false, false), State::CanAsk);
/// assert_eq!(asked_state(true, true), State::CanAsk);
/// assert_eq!(asked_state(true, false), State::SettingsOnly);
/// ```
pub fn asked_state(asked_before: bool, android_explains: bool) -> State {
    if !asked_before || android_explains {
        State::CanAsk
    } else {
        State::SettingsOnly
    }
}

/// How a Settings page is told which app.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    /// Not at all (a page for every app).
    Nothing,
    /// As the data, `package:<package>`.
    Package,
    /// As the extra `android.provider.extra.APP_PACKAGE`.
    PackageExtra,
}

impl Page {
    /// The number the shell's Java takes (0, 1, 2).
    pub fn code(self) -> i32 {
        match self {
            Page::Nothing => 0,
            Page::Package => 1,
            Page::PackageExtra => 2,
        }
    }
}

/// How a need is asked for.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Route {
    /// Nothing to ask (allowed, or not on this phone).
    Nothing,
    /// Android's own question for `permissions` (those the app declares), then for `after` once they're allowed
    /// (location all the time: on Android 11 and newer that one opens the app's location page, watched).
    Ask {
        /// Asked first.
        permissions: Vec<&'static str>,
        /// Asked once the first are allowed.
        after: Vec<&'static str>,
    },
    /// A Settings page, watched until the switch is on: `action`, how it's told the app, and a page to try when
    /// the phone hasn't got that one (App info is always the last try).
    Page {
        /// The page's action.
        action: &'static str,
        /// How it's told which app.
        data: Page,
        /// The next page to try.
        fallback: Option<(&'static str, Page)>,
    },
    /// Android's question for a default-app role.
    Role(Role),
    /// Health Connect's own permission screen.
    HealthConnect,
}

/// The closest route Android allows for `need` on Android `sdk` in `state` (the table in docs/SHELL.md
/// "Permissions"). App info only as the last resort.
pub fn route(need: Need, sdk: i32, state: State) -> Route {
    if matches!(state, State::Granted | State::NotOnThisPhone) || !need.limited(sdk) {
        return Route::Nothing;
    }
    let page = |action, data| Route::Page {
        action,
        data,
        fallback: None,
    };
    let app_info = page(APP_INFO, Page::Package);
    let ask = |permissions: Vec<&'static str>| Route::Ask {
        permissions,
        after: Vec::new(),
    };
    match need {
        Need::Notifications if sdk >= 33 && state == State::CanAsk => ask(vec![NOTIFICATIONS]),
        Need::Notifications => Route::Page {
            action: "android.settings.APP_NOTIFICATION_SETTINGS",
            data: Page::PackageExtra,
            fallback: Some((APP_INFO, Page::Package)),
        },
        Need::LocationAlways if sdk >= 29 && state == State::CanAsk => Route::Ask {
            permissions: vec![FINE, COARSE],
            after: vec![BACKGROUND],
        },
        Need::AllFiles if sdk >= 30 => Route::Page {
            action: "android.settings.MANAGE_APP_ALL_FILES_ACCESS_PERMISSION",
            data: Page::Package,
            fallback: Some((
                "android.settings.MANAGE_ALL_FILES_ACCESS_PERMISSION",
                Page::Nothing,
            )),
        },
        Need::ManageMedia => page("android.settings.REQUEST_MANAGE_MEDIA", Page::Package),
        Need::ExactAlarms => page(
            "android.settings.REQUEST_SCHEDULE_EXACT_ALARM",
            Page::Package,
        ),
        Need::FullScreen => page(
            "android.settings.MANAGE_APP_USE_FULL_SCREEN_INTENT",
            Page::Package,
        ),
        Need::Battery if state == State::CanAsk => Route::Page {
            action: "android.settings.REQUEST_IGNORE_BATTERY_OPTIMIZATIONS",
            data: Page::Package,
            fallback: Some((
                "android.settings.IGNORE_BATTERY_OPTIMIZATION_SETTINGS",
                Page::Nothing,
            )),
        },
        Need::Battery => page(
            "android.settings.IGNORE_BATTERY_OPTIMIZATION_SETTINGS",
            Page::Nothing,
        ),
        Need::Overlay => page(
            "android.settings.action.MANAGE_OVERLAY_PERMISSION",
            Page::Package,
        ),
        Need::HealthConnect => Route::HealthConnect,
        Need::DefaultRole(r) if state == State::CanAsk => Route::Role(r),
        Need::DefaultRole(_) => page(
            "android.settings.MANAGE_DEFAULT_APPS_SETTINGS",
            Page::Nothing,
        ),
        n if state == State::CanAsk && !n.permissions(sdk).is_empty() => ask(n.permissions(sdk)),
        _ => app_info,
    }
}

/// What a tap on a permission's row does (the Permissions page: "Tap one to allow it, or to change it in Android's
/// settings"): Android's question while it will still ask; once it's allowed, or Android won't ask any more, Android's
/// page for this app, where it can be changed: the app's notification settings for notifications, the need's own
/// switch page for a special switch, Default apps for a role, else App info. Android shows nothing when an allowed
/// permission is asked for again, so the tap did nothing (the sample's Notifications row, Screens self-test,
/// Plenty Core 0.35.0). Nothing only for a need that isn't on this phone.
///
/// ```
/// use plenty_shell::permission::{row_route, Need, Page, Route, State};
/// assert!(matches!(row_route(Need::Camera, 34, State::CanAsk), Route::Ask { .. }));
/// assert!(matches!(
///     row_route(Need::Notifications, 34, State::Granted),
///     Route::Page { action: "android.settings.APP_NOTIFICATION_SETTINGS", data: Page::PackageExtra, .. }
/// ));
/// assert!(matches!(
///     row_route(Need::Camera, 34, State::Granted),
///     Route::Page { action: "android.settings.APPLICATION_DETAILS_SETTINGS", data: Page::Package, .. }
/// ));
/// assert_eq!(row_route(Need::Camera, 34, State::NotOnThisPhone), Route::Nothing);
/// ```
pub fn row_route(need: Need, sdk: i32, state: State) -> Route {
    match state {
        State::NotOnThisPhone => Route::Nothing,
        State::CanAsk if need.limited(sdk) => route(need, sdk, state),
        _ => match route(need, sdk, State::SettingsOnly) {
            Route::Nothing => own_page(need == Need::Notifications),
            r => r,
        },
    }
}

/// Android's page for this app: its notification settings (App info when the phone hasn't got that page), or App info.
fn own_page(notifications: bool) -> Route {
    if notifications {
        Route::Page {
            action: "android.settings.APP_NOTIFICATION_SETTINGS",
            data: Page::PackageExtra,
            fallback: Some((APP_INFO, Page::Package)),
        }
    } else {
        Route::Page {
            action: APP_INFO,
            data: Page::Package,
            fallback: None,
        }
    }
}

/// For the older [`ask`] with permissions by name: Android's page for this app in place of a question Android
/// wouldn't show, when every one of `permissions` is already allowed (`held`) or none will be asked any more
/// (`will_ask`: never asked, or Android still explains why); None to ask as before. Notifications go to the app's
/// notification settings, anything else to App info.
///
/// ```
/// use plenty_shell::permission::{page_instead, Route, CAMERA, NOTIFICATIONS};
/// let yes = |_: &str| true;
/// let no = |_: &str| false;
/// // allowed already: the notification settings, not a question that never shows
/// assert!(matches!(
///     page_instead(&[NOTIFICATIONS], yes, yes),
///     Some(Route::Page { action: "android.settings.APP_NOTIFICATION_SETTINGS", .. })
/// ));
/// // refused for good: App info
/// assert!(matches!(
///     page_instead(&[CAMERA], no, no),
///     Some(Route::Page { action: "android.settings.APPLICATION_DETAILS_SETTINGS", .. })
/// ));
/// // still askable: Android's question
/// assert_eq!(page_instead(&[CAMERA], no, yes), None);
/// ```
pub fn page_instead(
    permissions: &[&str],
    held: impl Fn(&str) -> bool,
    will_ask: impl Fn(&str) -> bool,
) -> Option<Route> {
    if permissions.is_empty() {
        return None;
    }
    let waiting: Vec<&str> = permissions.iter().copied().filter(|&p| !held(p)).collect();
    if !waiting.is_empty() && waiting.iter().any(|&p| will_ask(p)) {
        return None;
    }
    Some(own_page(permissions.iter().all(|p| *p == NOTIFICATIONS)))
}

/// The first need that isn't allowed, from each need's state (allowed and not-on-this-phone ones are passed by).
///
/// ```
/// use plenty_shell::permission::{first_missing, Need, State};
/// let needs = [Need::Location, Need::LocationAlways, Need::Notifications];
/// let st = |n: Need| if n == Need::Location { State::Granted } else { State::CanAsk };
/// assert_eq!(first_missing(&needs, st), Some(Need::LocationAlways));
/// assert_eq!(first_missing(&needs, |_| State::Granted), None);
/// ```
pub fn first_missing(needs: &[Need], state_of: impl Fn(Need) -> State) -> Option<Need> {
    needs
        .iter()
        .copied()
        .find(|n| matches!(state_of(*n), State::CanAsk | State::SettingsOnly))
}

/// An app's needs, worst first.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Needs(pub Vec<Need>);

impl Needs {
    /// From names as `family.toml` gives them (an unknown name is left out; a test keeps the file clean).
    pub fn from_names(names: &[&str]) -> Needs {
        Needs(names.iter().filter_map(|n| Need::from_name(n)).collect())
    }
}

/// The needs this app (by its package, a debug build's included) asks for during setup, from `family.toml`.
///
/// ```
/// use plenty_shell::permission::{setup_needs, Need};
/// assert!(setup_needs("org.plentysoftware.gallery").0.contains(&Need::AllFiles));
/// assert!(setup_needs("org.plentysoftware.calculator.debug").0.is_empty());
/// ```
pub fn setup_needs(package: &str) -> Needs {
    plenty_model::family::needs(package)
        .map(|n| Needs::from_names(n.setup))
        .unwrap_or_default()
}

/// The needs this app asks for where a feature is first used, from `family.toml`.
pub fn first_use_needs(package: &str) -> Needs {
    plenty_model::family::needs(package)
        .map(|n| Needs::from_names(n.first_use))
        .unwrap_or_default()
}

/// The setup step's needs (plan 3.2): after the family's first screen and before home, one at a time, each with
/// "Not now". What's skipped isn't asked again in this setup; it stays as the `NeedCard` on home
/// ([`Needs::next`] over [`setup_needs`]).
///
/// ```
/// use plenty_shell::permission::{Need, Needs, SetupNeeds, State};
/// let mut s = SetupNeeds::new(Needs(vec![Need::PhotosAndVideos, Need::AllFiles]));
/// let none = |_| State::CanAsk;
/// assert_eq!(s.next(none), Some(Need::PhotosAndVideos));
/// assert_eq!(s.step(none), (1, 2));
/// s.skip(Need::PhotosAndVideos);
/// assert_eq!(s.next(none), Some(Need::AllFiles));
/// assert_eq!(s.step(none), (2, 2));
/// s.skip(Need::AllFiles);
/// assert_eq!(s.next(none), None, "setup goes on to home");
/// ```
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct SetupNeeds {
    needs: Needs,
    skipped: Vec<Need>,
}

impl SetupNeeds {
    /// The app's setup needs.
    pub fn new(needs: Needs) -> SetupNeeds {
        SetupNeeds {
            needs,
            skipped: Vec::new(),
        }
    }

    /// The one to show now; None when setup goes on to home.
    pub fn next(&self, state_of: impl Fn(Need) -> State) -> Option<Need> {
        let left: Vec<Need> = self
            .needs
            .0
            .iter()
            .copied()
            .filter(|n| !self.skipped.contains(n))
            .collect();
        first_missing(&left, state_of)
    }

    /// "Not now".
    pub fn skip(&mut self, need: Need) {
        if !self.skipped.contains(&need) {
            self.skipped.push(need);
        }
    }

    /// Which step this is, and of how many, for "Step 1 of 2" (only the needs that weren't already allowed count).
    pub fn step(&self, state_of: impl Fn(Need) -> State) -> (usize, usize) {
        let open: Vec<Need> = self
            .needs
            .0
            .iter()
            .copied()
            .filter(|n| {
                self.skipped.contains(n)
                    || matches!(state_of(*n), State::CanAsk | State::SettingsOnly)
            })
            .collect();
        let at = self.skipped.iter().filter(|n| open.contains(n)).count() + 1;
        (at.min(open.len().max(1)), open.len())
    }
}

/// The words for one need, the app's short name in them: its card's title, why the app needs it, and the button.
///
/// ```
/// use plenty_shell::permission::{words, Need};
/// let (title, why, button) = words(Need::AllFiles, "Gallery");
/// assert_eq!(title, "All files access is off");
/// assert!(why.contains("Gallery"));
/// assert_eq!(button, "Allow All files access");
/// ```
pub fn words(need: Need, app: &str) -> (String, String, String) {
    let n = need.name();
    (
        fill(&format!("plenty_core_need_{n}_title"), &[app]),
        fill(&format!("plenty_core_need_{n}_why"), &[app]),
        fill(&format!("plenty_core_need_{n}_button"), &[app]),
    )
}

/// The one-line guide shown when only App info can change it: "In Settings, tap Permissions › Camera › Allow".
/// "" for a need with its own page.
pub fn guide(need: Need) -> String {
    let group = match need {
        Need::Camera => "plenty_core_need_group_camera",
        Need::Microphone => "plenty_core_need_group_microphone",
        Need::Location | Need::LocationAlways => "plenty_core_need_group_location",
        Need::Photos | Need::PhotosAndVideos | Need::AllFiles => "plenty_core_need_group_photos",
        Need::Contacts => "plenty_core_need_group_contacts",
        Need::Calendar => "plenty_core_need_group_calendar",
        Need::Phone => "plenty_core_need_group_phone",
        Need::Sms => "plenty_core_need_group_sms",
        Need::NearbyDevices => "plenty_core_need_group_nearby",
        Need::Activity => "plenty_core_need_group_activity",
        Need::Notifications => "plenty_core_need_group_notifications",
        _ => return String::new(),
    };
    let always = need == Need::LocationAlways;
    fill(
        if always {
            "plenty_core_need_guide_always"
        } else {
            "plenty_core_need_guide"
        },
        &[word(group)],
    )
}

/// "Not now", the setup step's second button.
pub fn not_now() -> &'static str {
    word("plenty_core_need_not_now")
}

#[cfg(target_os = "android")]
pub use android::*;

#[cfg(target_os = "android")]
pub(crate) mod android {
    use jni::objects::{JObject, JValue};
    use jni::JNIEnv;

    use super::{asked_state, first_missing, route, Need, Needs, Page, Route, State};
    use crate::jcall::{self, Arg};
    use crate::phone::{class, Phone};

    const WATCH: &str = "org.plentysoftware.shell.PlentyPermissionWatch";

    /// Whether the app has `permission`.
    pub fn has(phone: &Phone, permission: &str) -> bool {
        // before Android 13 notifications needed no asking: they're allowed
        if permission == super::NOTIFICATIONS && crate::phone::sdk(phone) < 33 {
            return true;
        }
        phone
            .with("the permission couldn't be checked", |env, c| {
                let p = env.new_string(permission)?;
                // PackageManager.PERMISSION_GRANTED
                Ok(env
                    .call_method(
                        c,
                        "checkSelfPermission",
                        "(Ljava/lang/String;)I",
                        &[JValue::Object(&p)],
                    )?
                    .i()?
                    == 0)
            })
            .unwrap_or(false)
    }

    /// Asks the person for `permissions` (Android shows its question over the app). Needs the app open. Since
    /// 0.34.0, [`fix`] asks for one need and answers.
    ///
    /// When they're all allowed already, or Android won't ask for them any more, Android's page for this app opens
    /// instead (the notification settings for notifications, else App info; [`super::page_instead`]): Android shows
    /// nothing for those, and the tap did nothing (Plenty Core 0.35.0).
    pub fn ask(phone: &Phone, permissions: &[&str]) -> Result<(), String> {
        let will_ask = |p: &str| !asked(phone, p) || explains(phone, p);
        if let Some(Route::Page {
            action,
            data,
            fallback,
        }) = super::page_instead(permissions, |p| has(phone, p), will_ask)
        {
            return open_page(phone, action, data, fallback);
        }
        let marked = permissions
            .iter()
            .map(|p| p.to_string())
            .collect::<Vec<_>>();
        phone.with_screen("the permission couldn't be asked for", |env, activity| {
            // noted as asked, so a refusal for good is known next time (the question's own path does the same)
            let cls = class(env, activity, WATCH)?;
            let arr = env.new_object_array(
                i32::try_from(marked.len()).unwrap_or(0),
                "java/lang/String",
                JObject::null(),
            )?;
            for (i, p) in marked.iter().enumerate() {
                let s = env.new_string(p)?;
                env.set_object_array_element(&arr, i32::try_from(i).unwrap_or(0), &s)?;
            }
            env.call_static_method(
                &cls,
                "markAsked",
                "(Landroid/content/Context;[Ljava/lang/String;)V",
                &[JValue::Object(activity), JValue::Object(&arr)],
            )?;
            Ok(())
        })?;
        phone.with_screen("the permission couldn't be asked for", |env, activity| {
            let len = i32::try_from(permissions.len()).unwrap_or(0);
            let arr = env.new_object_array(len, "java/lang/String", JObject::null())?;
            for (i, p) in permissions.iter().enumerate() {
                let s = env.new_string(p)?;
                env.set_object_array_element(&arr, i32::try_from(i).unwrap_or(0), &s)?;
            }
            env.call_method(
                activity,
                "requestPermissions",
                "([Ljava/lang/String;I)V",
                &[JValue::Object(&arr), JValue::Int(1)],
            )?;
            Ok(())
        })
    }

    /// Opens Android's page `action` for this app (told as `data`), or `fallback` when the phone hasn't got it, and
    /// App info when it hasn't got that either. Not watched: for a permission already allowed, or one only that page
    /// can change, opened from the Permissions page.
    pub fn open_page(
        phone: &Phone,
        action: &str,
        data: Page,
        fallback: Option<(&str, Page)>,
    ) -> Result<(), String> {
        let (fa, fd) = fallback.unwrap_or(("", Page::Nothing));
        let opened = phone.with_screen("Android's page couldn't be opened", |env, a| {
            let cls = class(env, a, WATCH)?;
            let (act, fall) = (env.new_string(action)?, env.new_string(fa)?);
            env.call_static_method(
                &cls,
                "openPage",
                "(Landroid/app/Activity;Ljava/lang/String;ILjava/lang/String;I)Z",
                &[
                    JValue::Object(a),
                    JValue::Object(&act),
                    JValue::Int(data.code()),
                    JValue::Object(&fall),
                    JValue::Int(fd.code()),
                ],
            )?
            .z()
        })?;
        if opened {
            Ok(())
        } else {
            Err("Android's page couldn't be opened".into())
        }
    }

    /// A tap on `need`'s row on the Permissions page ([`super::row_route`]): asked for while Android will still ask
    /// (or its page watched until it's on, as [`fix`]); once it's allowed, Android's page for this app opens, to change
    /// it there, and `then` answers true. `then` runs as for [`fix`].
    pub fn open_or_ask(phone: &Phone, need: Need, then: impl FnOnce(bool) + Send + 'static) {
        let st = state(phone, need);
        if st != State::Granted {
            fix(phone, need, then);
            return;
        }
        match super::row_route(need, crate::phone::sdk(phone), st) {
            Route::Page {
                action,
                data,
                fallback,
            } => {
                let _ = open_page(phone, action, data, fallback);
                then(true);
            }
            Route::HealthConnect => {
                let _ = crate::hconnect::open(phone);
                then(true);
            }
            _ => then(true),
        }
    }

    fn passes(phone: &Phone, key: &str) -> bool {
        jcall::yes(phone, WATCH, "granted", true, &[Arg::S(key)])
    }

    fn declared(phone: &Phone, permission: &str) -> bool {
        jcall::yes(phone, WATCH, "declared", true, &[Arg::S(permission)])
    }

    fn asked(phone: &Phone, permission: &str) -> bool {
        jcall::yes(phone, WATCH, "asked", true, &[Arg::S(permission)])
    }

    /// Whether Android would show its question with its "why" (needs the screen; false without it).
    fn explains(phone: &Phone, permission: &str) -> bool {
        phone
            .with_screen("the permission couldn't be checked", |env, a| {
                let cls = class(env, a, WATCH)?;
                let p = env.new_string(permission)?;
                env.call_static_method(
                    &cls,
                    "rationale",
                    "(Landroid/app/Activity;Ljava/lang/String;)Z",
                    &[JValue::Object(a), JValue::Object(&p)],
                )?
                .z()
            })
            .unwrap_or(false)
    }

    /// Where `need` stands on this phone now.
    pub fn state(phone: &Phone, need: Need) -> State {
        let sdk = crate::phone::sdk(phone);
        if !need.limited(sdk) {
            return State::Granted;
        }
        match need {
            Need::HealthConnect => {
                return match crate::hconnect::status(phone) {
                    crate::hconnect::Status::Missing => State::NotOnThisPhone,
                    _ => State::CanAsk,
                }
            }
            Need::DefaultRole(r)
                if !jcall::yes(phone, WATCH, "roleAvailable", true, &[Arg::S(r.android())]) =>
            {
                return State::NotOnThisPhone;
            }
            _ => {}
        }
        if passes(phone, &need.check(sdk)) {
            return State::Granted;
        }
        if need == Need::Battery {
            return if declared(phone, super::BATTERY_ASK) {
                State::CanAsk
            } else {
                State::SettingsOnly
            };
        }
        let wanted: Vec<&str> = match need {
            // asked once the foreground's allowed: its own state is the background permission's
            Need::LocationAlways if sdk >= 29 => vec![super::BACKGROUND],
            n => n.permissions(sdk),
        };
        if wanted.is_empty() {
            // a switch with its own page (or notifications before Android 13): the page can always be opened
            return State::CanAsk;
        }
        let mine: Vec<&str> = wanted
            .iter()
            .copied()
            .filter(|p| declared(phone, p))
            .collect();
        if mine.is_empty() {
            return State::NotOnThisPhone;
        }
        let all_held = mine.iter().all(|p| passes(phone, &format!("all:{p}")));
        if all_held {
            // every permission is held but the switch is still off (notifications turned off for the app): only
            // Settings can change it
            return State::SettingsOnly;
        }
        let before = mine.iter().any(|p| asked(phone, p));
        let why = mine.iter().any(|p| explains(phone, p));
        asked_state(before, why)
    }

    impl Needs {
        /// The first of these that isn't allowed now: the one need the app shows.
        pub fn next(&self, phone: &Phone) -> Option<Need> {
            first_missing(&self.0, |n| state(phone, n))
        }
    }

    /// The app's short name for the words ("Gallery"), from Core's family list; "this app" for any other.
    pub fn app_name(phone: &Phone) -> String {
        crate::phone::package(phone)
            .and_then(|p| plenty_model::family::find(&p).map(|a| a.short.to_string()))
            .unwrap_or_else(|| plenty_ui::words::word("plenty_core_need_this_app").to_string())
    }

    /// One extra for the shell's `PlentyPick`: a text, a whole number, or a list of texts.
    pub(crate) enum Extra<'a> {
        /// A text.
        S(&'a str, String),
        /// A whole number.
        I(&'a str, i32),
        /// A list of texts.
        A(&'a str, Vec<String>),
    }

    /// Starts the shell's `PlentyPick` with `kind` and `extras` for `request`.
    pub(crate) fn start_pick(
        phone: &Phone,
        request: i32,
        kind: &str,
        extras: &[Extra<'_>],
    ) -> Result<(), String> {
        phone.with_screen("Android's page couldn't be opened", |env, a| {
            let cls = class(env, a, "org.plentysoftware.shell.PlentyPick")?;
            let i = env.new_object(
                "android/content/Intent",
                "(Landroid/content/Context;Ljava/lang/Class;)V",
                &[JValue::Object(a), JValue::Object(&cls)],
            )?;
            put_int(env, &i, "request", request)?;
            put_text(env, &i, "kind", kind)?;
            for e in extras {
                match e {
                    Extra::S(k, v) => put_text(env, &i, k, v.as_str())?,
                    Extra::I(k, v) => put_int(env, &i, k, *v)?,
                    Extra::A(k, v) => {
                        let empty = env.new_string("")?;
                        let arr = env.new_object_array(
                            i32::try_from(v.len()).unwrap_or(0),
                            "java/lang/String",
                            &empty,
                        )?;
                        for (n, s) in v.iter().enumerate() {
                            let s = env.new_string(s)?;
                            env.set_object_array_element(&arr, i32::try_from(n).unwrap_or(0), &s)?;
                        }
                        let k = env.new_string(*k)?;
                        env.call_method(
                            &i,
                            "putExtra",
                            "(Ljava/lang/String;[Ljava/lang/String;)Landroid/content/Intent;",
                            &[JValue::Object(&k), JValue::Object(&arr)],
                        )?;
                    }
                }
            }
            env.call_method(
                a,
                "startActivity",
                "(Landroid/content/Intent;)V",
                &[JValue::Object(&i)],
            )?;
            Ok(())
        })
    }

    fn put_text(
        env: &mut JNIEnv<'_>,
        i: &JObject<'_>,
        k: &str,
        v: &str,
    ) -> jni::errors::Result<()> {
        let (k, v) = (env.new_string(k)?, env.new_string(v)?);
        env.call_method(
            i,
            "putExtra",
            "(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;",
            &[JValue::Object(&k), JValue::Object(&v)],
        )?;
        Ok(())
    }

    fn put_int(env: &mut JNIEnv<'_>, i: &JObject<'_>, k: &str, v: i32) -> jni::errors::Result<()> {
        let k = env.new_string(k)?;
        env.call_method(
            i,
            "putExtra",
            "(Ljava/lang/String;I)Landroid/content/Intent;",
            &[JValue::Object(&k), JValue::Int(v)],
        )?;
        Ok(())
    }

    /// Asks for `need`, the closest way Android allows ([`super::route`]), and answers once: true when it's allowed.
    /// Already allowed answers true straight away; not on this phone answers false. `then` runs on Android's main
    /// thread (or this one, when nothing needed asking): hand anything for the screen to the screen's own. Needs the
    /// app open.
    ///
    /// Health Connect opens its own screen and answers false: Health reads what's allowed with
    /// `hconnect::granted` when it's back, as it does today.
    pub fn fix(phone: &Phone, need: Need, then: impl FnOnce(bool) + Send + 'static) {
        let sdk = crate::phone::sdk(phone);
        let st = state(phone, need);
        let how = route(need, sdk, st);
        let app = app_name(phone);
        let back = plenty_ui::words::fill("plenty_core_need_back", &[&app]);
        let channel = plenty_ui::words::word("plenty_core_need_channel").to_string();
        let key = need.check(sdk);
        let (kind, mut extras): (&str, Vec<Extra<'_>>) = match how {
            Route::Nothing => {
                then(st == State::Granted);
                return;
            }
            Route::HealthConnect => {
                let _ = crate::hconnect::open(phone);
                then(false);
                return;
            }
            Route::Ask { permissions, after } => (
                "permission",
                vec![
                    Extra::A(
                        "permissions",
                        permissions.iter().map(|p| p.to_string()).collect(),
                    ),
                    Extra::A("after", after.iter().map(|p| p.to_string()).collect()),
                    Extra::S("first_key", Need::Location.check(sdk)),
                ],
            ),
            Route::Page {
                action,
                data,
                fallback,
            } => {
                let (fa, fd) = fallback.unwrap_or(("", Page::Nothing));
                (
                    "page",
                    vec![
                        Extra::S("action", action.to_string()),
                        Extra::I("data", data.code()),
                        Extra::S("fallback", fa.to_string()),
                        Extra::I("fallback_data", fd.code()),
                    ],
                )
            }
            Route::Role(r) => ("role", vec![Extra::S("role", r.android().to_string())]),
        };
        extras.push(Extra::S("key", key));
        extras.push(Extra::S("back", back));
        extras.push(Extra::S("channel", channel));
        let request = crate::files::waiting(move |answer| then(answer.as_deref() == Some("1")));
        if start_pick(phone, request, kind, &extras).is_err() {
            crate::files::answer_now(request, None);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    /// Every need on every Android from 8 (26) to 16 (36), in each state: the route is the closest Android allows,
    /// and App info only where nothing closer exists.
    #[test]
    fn routes_on_every_android() {
        for sdk in 26..=40 {
            for need in Need::ALL {
                for state in [
                    State::Granted,
                    State::CanAsk,
                    State::SettingsOnly,
                    State::NotOnThisPhone,
                ] {
                    let r = route(need, sdk, state);
                    let open = matches!(state, State::CanAsk | State::SettingsOnly);
                    if !open || !need.limited(sdk) {
                        assert_eq!(r, Route::Nothing, "{need:?} {sdk} {state:?}");
                        continue;
                    }
                    match (&r, need) {
                        (Route::Nothing, _) => panic!("{need:?} {sdk} {state:?}: nothing to ask"),
                        // App info only for a refused runtime permission (and location all the time refused)
                        (Route::Page { action, .. }, _) if *action == APP_INFO => {
                            assert_eq!(state, State::SettingsOnly, "{need:?} {sdk}");
                            assert!(!need.permissions(sdk).is_empty(), "{need:?} {sdk}");
                            assert!(!guide(need).is_empty(), "{need:?}");
                        }
                        (Route::Ask { permissions, after }, _) => {
                            assert_eq!(state, State::CanAsk, "{need:?} {sdk}");
                            assert!(!permissions.is_empty(), "{need:?} {sdk}");
                            if need == Need::LocationAlways && sdk >= 29 {
                                assert_eq!(after, &vec![BACKGROUND]);
                            } else {
                                assert!(after.is_empty(), "{need:?} {sdk}");
                            }
                        }
                        (Route::Role(r), Need::DefaultRole(want)) => assert_eq!(r, &want),
                        (Route::HealthConnect, Need::HealthConnect) => {}
                        (Route::Page { .. }, _) => {}
                        (other, _) => panic!("{need:?} {sdk} {state:?}: {other:?}"),
                    }
                }
            }
        }
        // the special switches go to their own page, never App info
        for (need, sdk, action) in [
            (
                Need::AllFiles,
                30,
                "android.settings.MANAGE_APP_ALL_FILES_ACCESS_PERMISSION",
            ),
            (
                Need::ManageMedia,
                31,
                "android.settings.REQUEST_MANAGE_MEDIA",
            ),
            (
                Need::ExactAlarms,
                31,
                "android.settings.REQUEST_SCHEDULE_EXACT_ALARM",
            ),
            (
                Need::FullScreen,
                34,
                "android.settings.MANAGE_APP_USE_FULL_SCREEN_INTENT",
            ),
            (
                Need::Battery,
                26,
                "android.settings.REQUEST_IGNORE_BATTERY_OPTIMIZATIONS",
            ),
            (
                Need::Overlay,
                26,
                "android.settings.action.MANAGE_OVERLAY_PERMISSION",
            ),
            (
                Need::Notifications,
                32,
                "android.settings.APP_NOTIFICATION_SETTINGS",
            ),
        ] {
            match route(need, sdk, State::CanAsk) {
                Route::Page { action: a, .. } => assert_eq!(a, action, "{need:?}"),
                other => panic!("{need:?}: {other:?}"),
            }
        }
        // notifications on Android 13: the question first, its page once refused twice
        assert!(matches!(
            route(Need::Notifications, 33, State::CanAsk),
            Route::Ask { .. }
        ));
        assert!(matches!(
            route(Need::Notifications, 33, State::SettingsOnly),
            Route::Page {
                action: "android.settings.APP_NOTIFICATION_SETTINGS",
                ..
            }
        ));
        // before Android 11, All files is the storage question
        assert_eq!(
            route(Need::AllFiles, 29, State::CanAsk),
            Route::Ask {
                permissions: vec![READ_STORAGE, WRITE_STORAGE],
                after: vec![]
            }
        );
        // location all the time on Android 9 is plain location
        assert_eq!(
            route(Need::LocationAlways, 28, State::CanAsk),
            Route::Ask {
                permissions: vec![FINE, COARSE],
                after: vec![]
            }
        );
        // a role refused goes to Default apps
        assert!(matches!(
            route(Need::DefaultRole(Role::Sms), 34, State::SettingsOnly),
            Route::Page {
                action: "android.settings.MANAGE_DEFAULT_APPS_SETTINGS",
                ..
            }
        ));
    }

    /// A permission's row never does nothing: allowed or refused for good, it opens Android's page for the app; the
    /// question only while Android will still show it.
    #[test]
    fn a_row_tap_always_opens_something() {
        for sdk in 26..=40 {
            for need in Need::ALL {
                for state in [State::Granted, State::CanAsk, State::SettingsOnly] {
                    let r = row_route(need, sdk, state);
                    assert_ne!(r, Route::Nothing, "{need:?} {sdk} {state:?}");
                    if matches!(r, Route::Ask { .. } | Route::Role(_)) {
                        assert_eq!(
                            state,
                            State::CanAsk,
                            "{need:?} {sdk}: asked while it can't be"
                        );
                    }
                }
                assert_eq!(row_route(need, sdk, State::NotOnThisPhone), Route::Nothing);
            }
        }
        for sdk in [26, 32, 33, 36] {
            for state in [State::Granted, State::SettingsOnly] {
                assert!(
                    matches!(
                        row_route(Need::Notifications, sdk, state),
                        Route::Page {
                            action: "android.settings.APP_NOTIFICATION_SETTINGS",
                            ..
                        }
                    ),
                    "{sdk} {state:?}"
                );
            }
        }
        // the older ask by name: mixed, one allowed and one still askable, still asks
        assert_eq!(
            page_instead(&[CAMERA, MICROPHONE], |p| p == CAMERA, |_| true),
            None
        );
        assert!(page_instead(&[CAMERA, MICROPHONE], |_| true, |_| true).is_some());
        assert_eq!(page_instead(&[], |_| true, |_| true), None);
    }

    #[test]
    fn every_need_has_its_words() {
        for need in Need::ALL {
            let (title, why, button) = words(need, "Gallery");
            for w in [&title, &why, &button] {
                assert!(!w.starts_with("plenty_core_need_"), "{need:?}: {w}");
                assert!(!w.contains("%1$s"), "{need:?}: {w}");
            }
            assert!(!button.ends_with('.'), "{need:?}");
        }
        assert!(guide(Need::Camera).contains('›'));
        assert!(guide(Need::LocationAlways).contains('›'));
        assert!(guide(Need::ExactAlarms).is_empty());
        assert!(!plenty_ui::words::fill("plenty_core_need_back", &["Gallery"]).contains('%'));
        assert_eq!(not_now(), "Not now");
    }

    #[test]
    fn every_name_in_family_toml_is_a_need() {
        for app in plenty_model::family::NEEDS {
            for name in app.setup.iter().chain(app.first_use.iter()) {
                assert!(
                    Need::from_name(name).is_some(),
                    "{}: {name} isn't a need Core knows",
                    app.package
                );
            }
        }
    }

    #[test]
    fn the_checks_name_what_the_watch_knows() {
        for sdk in [26, 29, 30, 31, 33, 34, 36] {
            for need in Need::ALL {
                let c = need.check(sdk);
                let known = c.starts_with("all:")
                    || c.starts_with("any:")
                    || c.starts_with("role:android.app.role.")
                    || [
                        "notifications",
                        "allfiles",
                        "media",
                        "alarms",
                        "fullscreen",
                        "battery",
                        "overlay",
                        "never",
                    ]
                    .contains(&c.as_str());
                assert!(known, "{need:?} {sdk}: {c}");
                if need.limited(sdk) && (c.starts_with("all:") || c.starts_with("any:")) {
                    assert!(
                        c.len() > 4,
                        "{need:?} {sdk}: a check with no permission in it"
                    );
                }
            }
        }
    }
}
