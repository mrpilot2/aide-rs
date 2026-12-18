//! The running application and everything it can do.

use std::{cell::RefCell, collections::HashMap, rc::Rc, time::Duration};

use aide_core::{
    ApplicationConfig, Feature, HelpTopicId, HierarchicalId, MemorySettings, Settings,
    about::{AideInformation, SystemInformation},
    actions::{Action, ActionRegistry, Menu, MenuEntry},
    appearance::{AppearanceManager, ColorScheme, Theme, ThemeError},
    got_it,
    help::HelpResolver,
    i18n,
    keys::{KeyChord, ShortcutMatch, ShortcutMatcher},
    logging::LogBuffer,
    notifications::{
        DisplayType, Notification, NotificationGroup, NotificationId, NotificationManager,
    },
    protocol::{
        Bootstrap, EVENT_CLOSE_REQUESTED, EVENT_FULLSCREEN, SettingsChanges, SettingsScope,
    },
    settings::keys,
    settings_pages::{DuplicatePageError, SettingsPageRegistry},
    tool_windows::{
        RegisterError, ToolWindowDescriptor, ToolWindowEvent, ToolWindowManager, activate_action_id,
    },
};
use leptos::prelude::*;
use serde_json::Value;
use wasm_bindgen_futures::spawn_local;

use crate::{
    banner::Banner,
    builtin,
    dialog::Dialog,
    got_it::GotItRequest,
    host::{self, Host},
    icon,
    menu::OpenMenu,
    settings_dialog::SettingsPage,
    shell::Shell,
    tool_windows::{Drag, ToolWindowContent, commands},
    util::{Local, Shared, shared},
};

/// How long changed settings wait for more changes before they are stored.
const SAVE_DELAY: Duration = Duration::from_millis(500);

#[derive(Default)]
struct Store {
    values: MemorySettings,
    changes: SettingsChanges,
}

impl Settings for Store {
    fn value(&self, key: &HierarchicalId) -> Option<Value> {
        self.values.value(key)
    }

    fn set_value(&mut self, key: &HierarchicalId, value: Value) {
        if self.values.value(key).as_ref() != Some(&value) {
            self.changes.insert(key.name(), Some(value.clone()));
            self.values.set_value(key, value);
        }
    }

    fn remove(&mut self, key: &HierarchicalId) {
        if self.values.value(key).is_some() {
            self.changes.insert(key.name(), None);
            self.values.remove(key);
        }
    }
}

struct Stores {
    versionable: RefCell<Store>,
    unversionable: RefCell<Store>,
}

impl Stores {
    fn at(&self, scope: SettingsScope) -> &RefCell<Store> {
        match scope {
            SettingsScope::Versionable => &self.versionable,
            SettingsScope::Unversionable => &self.unversionable,
        }
    }
}

type View = Shared<dyn Fn() -> AnyView>;
type EventListener = Rc<dyn Fn(&ToolWindowEvent)>;

/// Facts that do not change while the application runs.
struct Environment {
    config: ApplicationConfig,
    information: AideInformation,
    system: SystemInformation,
    file_manager: String,
    first_run_after_upgrade: bool,
}

/// A handle to the running application; cheap to copy into every closure.
///
/// Functions that read something used in views are reactive.
#[derive(Clone, Copy)]
pub struct App {
    /// What signals made in event handlers belong to; otherwise they would go
    /// away with the button that was clicked.
    owner: StoredValue<Owner>,
    pub(crate) host: Host,
    environment: StoredValue<Rc<Environment>, LocalStorage>,
    stores: StoredValue<Rc<Stores>, LocalStorage>,
    save_scheduled: StoredValue<bool>,
    help: StoredValue<Rc<RefCell<HelpResolver>>, LocalStorage>,
    matcher: StoredValue<ShortcutMatcher, LocalStorage>,
    #[allow(clippy::type_complexity)]
    url_filter: StoredValue<Option<Rc<dyn Fn(&str) -> bool>>, LocalStorage>,
    listeners: StoredValue<Vec<EventListener>, LocalStorage>,
    pub(crate) icons: StoredValue<icon::Icons>,
    pub(crate) actions: Local<ActionRegistry>,
    pub(crate) appearance: Local<AppearanceManager>,
    pub(crate) notifications: Local<NotificationManager>,
    pub(crate) balloons: RwSignal<Vec<NotificationId>>,
    pub(crate) log: Local<LogBuffer>,
    pub(crate) pages: StoredValue<SettingsPageRegistry<Shared<dyn SettingsPage>>, LocalStorage>,
    pub(crate) tool_windows: Local<ToolWindowManager>,
    pub(crate) contents: StoredValue<HashMap<String, ToolWindowContent>, LocalStorage>,
    pub(crate) drag: RwSignal<Option<Drag>>,
    pub(crate) central: Local<Option<View>>,
    pub(crate) banners: Local<Vec<Banner>>,
    pub(crate) dialogs: Local<Vec<Dialog>>,
    pub(crate) next_id: StoredValue<u64>,
    pub(crate) open_menu: Local<Option<OpenMenu>>,
    pub(crate) hints: Local<Vec<GotItRequest>>,
    pub(crate) fullscreen: RwSignal<bool>,
    /// The page the settings dialog shows; it is open while this is set.
    pub(crate) settings_page: RwSignal<Option<HierarchicalId>>,
    closing: StoredValue<bool>,
}

/// Starts the application: gets everything ready, calls `setup`, and shows the
/// main window.
pub fn run(config: ApplicationConfig, setup: impl FnOnce(App) + 'static) {
    let host = Host::detect();
    host::install_panic_hook(host);
    spawn_local(async move {
        host::install_logger(host).await;
        let bootstrap = match host.bootstrap(config.name()).await {
            Ok(bootstrap) => bootstrap,
            Err(error) => {
                log::error!(critical = true; "Could not start: {error}");
                mount_to_body(move || view! { <p role="alert">"Could not start: " {error}</p> });
                return;
            }
        };
        i18n::set_locale(&bootstrap.system.locale);
        if let Some(root) = document().document_element() {
            let language = i18n::language();
            let direction = if language == "ar" { "rtl" } else { "ltr" };
            let _ = root.set_attribute("dir", direction);
            let _ = root.set_attribute("lang", &language);
        }
        // The views live for as long as the page does.
        let created = Rc::new(std::cell::Cell::new(None));
        let slot = created.clone();
        mount_to_body(move || {
            let app = App::new(host, config, bootstrap);
            slot.set(Some(app));
            provide_context(app);
            builtin::register(app);
            setup(app);
            app.log_help_status();
            view! { <Shell /> }
        });
        let Some(app) = created.get() else { return };
        host.on(EVENT_CLOSE_REQUESTED, move |()| app.request_close())
            .await;
        host.on(EVENT_FULLSCREEN, move |fullscreen| {
            app.note_fullscreen(fullscreen)
        })
        .await;
        host.ready();
    });
}

impl App {
    fn new(host: Host, config: ApplicationConfig, bootstrap: Bootstrap) -> Self {
        let store = |values| {
            RefCell::new(Store {
                values: MemorySettings(values),
                changes: SettingsChanges::new(),
            })
        };
        let stores = Stores {
            versionable: store(bootstrap.versionable),
            unversionable: store(bootstrap.unversionable),
        };
        let first_run_after_upgrade = got_it::is_first_run_after_upgrade(
            &mut *stores.unversionable.borrow_mut(),
            config.version(),
        );
        let tool_windows = ToolWindowManager::new(
            config.is_enabled(Feature::ToolWindows),
            &*stores.versionable.borrow(),
            &*stores.unversionable.borrow(),
        );
        let appearance =
            AppearanceManager::new(&*stores.versionable.borrow(), icon::os_color_scheme());
        let mut log = LogBuffer::default();
        for record in bootstrap.log_records {
            log.push(record);
        }
        let title = config.name().to_owned();
        let environment = Environment {
            config,
            information: bootstrap.information,
            system: bootstrap.system,
            file_manager: bootstrap.file_manager,
            first_run_after_upgrade,
        };
        let app = Self {
            owner: StoredValue::new(Owner::current().expect("the application is being mounted")),
            host,
            environment: StoredValue::new_local(Rc::new(environment)),
            stores: StoredValue::new_local(Rc::new(stores)),
            save_scheduled: StoredValue::new(false),
            help: StoredValue::new_local(Rc::default()),
            matcher: StoredValue::new_local(ShortcutMatcher::default()),
            url_filter: StoredValue::new_local(None),
            listeners: StoredValue::new_local(Vec::new()),
            icons: StoredValue::new(icon::built_in()),
            actions: RwSignal::new_local(ActionRegistry::default()),
            appearance: RwSignal::new_local(appearance),
            notifications: RwSignal::new_local(NotificationManager::default()),
            balloons: RwSignal::new(Vec::new()),
            log: RwSignal::new_local(log),
            pages: StoredValue::new_local(SettingsPageRegistry::default()),
            tool_windows: RwSignal::new_local(tool_windows),
            contents: StoredValue::new_local(HashMap::new()),
            drag: RwSignal::new(None),
            central: RwSignal::new_local(None),
            banners: RwSignal::new_local(Vec::new()),
            dialogs: RwSignal::new_local(Vec::new()),
            next_id: StoredValue::new(0),
            open_menu: RwSignal::new_local(None),
            hints: RwSignal::new_local(Vec::new()),
            fullscreen: RwSignal::new(bootstrap.fullscreen),
            settings_page: RwSignal::new(None),
            closing: StoredValue::new(false),
        };
        host::connect_log(app);
        app.set_title(&title);
        app.schedule_save();
        app
    }

    /// The application a component belongs to.
    pub fn current() -> Self {
        expect_context()
    }

    /// Runs something that may create signals which outlive the current view.
    pub(crate) fn scoped<T>(&self, run: impl FnOnce() -> T) -> T {
        self.owner.get_value().with(|| untrack(run))
    }

    pub(crate) fn new_id(&self) -> u64 {
        self.next_id
            .try_update_value(|id| {
                *id += 1;
                *id
            })
            .unwrap_or_default()
    }

    // General

    fn environment(&self) -> Rc<Environment> {
        self.environment.get_value()
    }

    pub fn config(&self) -> ApplicationConfig {
        self.environment().config.clone()
    }

    pub fn is_enabled(&self, feature: Feature) -> bool {
        self.environment().config.is_enabled(feature)
    }

    pub fn information(&self) -> AideInformation {
        self.environment().information.clone()
    }

    pub fn system(&self) -> SystemInformation {
        self.environment().system.clone()
    }

    pub(crate) fn file_manager(&self) -> String {
        self.environment().file_manager.clone()
    }

    /// Whether this version runs for the first time, e.g. to show a [`GotIt`]
    /// about what is new.
    ///
    /// [`GotIt`]: crate::GotIt
    pub fn is_first_run_after_upgrade(&self) -> bool {
        self.environment().first_run_after_upgrade
    }

    /// Sets the title of the main window; the application's name at first.
    pub fn set_title(&self, title: &str) {
        self.host.set_title(title);
    }

    /// Sets what is in the middle of the main window.
    pub fn set_central_view<V: IntoView + 'static>(&self, content: impl Fn() -> V + 'static) {
        let content: Rc<dyn Fn() -> AnyView> = Rc::new(move || content().into_any());
        self.central.set(Some(Shared::new(content)));
    }

    /// Adds the application's own translations, as `(language, JSON)` with the
    /// JSON as in [`i18n`]. Call it before creating any texts.
    pub fn add_translations(&self, catalogs: &[(&str, &str)]) {
        i18n::add_catalogs(catalogs);
    }

    // Settings

    /// Reads or changes settings. Changes are stored after a short while. Do
    /// not call this again from within `run`.
    pub fn with_settings<T>(
        &self,
        scope: SettingsScope,
        run: impl FnOnce(&mut dyn Settings) -> T,
    ) -> T {
        let stores = self.stores.get_value();
        let (result, changed) = {
            let mut store = stores.at(scope).borrow_mut();
            let result = run(&mut *store);
            (result, !store.changes.is_empty())
        };
        if changed {
            self.schedule_save();
        }
        result
    }

    fn schedule_save(&self) {
        if self.save_scheduled.get_value() {
            return;
        }
        self.save_scheduled.set_value(true);
        let app = *self;
        set_timeout(
            move || {
                app.save_scheduled.set_value(false);
                spawn_local(app.save());
            },
            SAVE_DELAY,
        );
    }

    async fn save(self) {
        let stores = self.stores.get_value();
        self.tool_windows
            .update_untracked(|manager| manager.save(&mut *stores.unversionable.borrow_mut()));
        let application = self.environment().config.name().to_owned();
        for scope in [SettingsScope::Versionable, SettingsScope::Unversionable] {
            let changes = std::mem::take(&mut stores.at(scope).borrow_mut().changes);
            if changes.is_empty() {
                continue;
            }
            if let Err(error) = self.host.save_settings(&application, scope, changes).await {
                log::error!("Could not store the settings: {error}");
            }
        }
    }

    /// Adds a page to the settings dialog.
    pub fn add_settings_page(
        &self,
        page: impl SettingsPage + 'static,
    ) -> Result<(), DuplicatePageError> {
        let group = page.group();
        let page: Rc<dyn SettingsPage> = Rc::new(page);
        self.pages
            .try_update_value(|pages| pages.add(group, Shared::new(page)))
            .unwrap_or(Ok(()))
            .inspect_err(|error| log::error!("{error}"))
    }

    /// Opens the settings dialog, at the page of `group` or where the user
    /// left it.
    pub fn show_settings(&self, group: Option<HierarchicalId>) {
        crate::settings_dialog::show(*self, group);
    }

    // Actions and menus

    /// Adds an action with its shortcuts. It is in no menu yet. A second action
    /// with the same id is refused.
    pub fn register_action(&self, id: impl Into<HierarchicalId>, action: Action) -> bool {
        self.with_settings(SettingsScope::Versionable, |settings| {
            self.actions
                .try_update(|registry| registry.register(id.into(), action, settings))
        })
        .unwrap_or(false)
    }

    pub fn unregister_action(&self, id: &HierarchicalId) {
        self.actions.update(|registry| {
            registry.unregister(id);
        });
    }

    /// Changes e.g. the text or whether the action is enabled or checked.
    pub fn update_action(&self, id: &HierarchicalId, change: impl FnOnce(&mut Action)) {
        self.actions.update(|registry| {
            if let Some(action) = registry.action_mut(id) {
                change(action);
            }
        });
    }

    /// Runs an action, unless it is disabled.
    pub fn trigger(&self, id: &HierarchicalId) {
        let handler = self.actions.with_untracked(|registry| {
            registry
                .action(id)
                .filter(|action| action.enabled)
                .map(|action| action.handler.clone())
        });
        if let Some(handler) = handler {
            self.scoped(|| handler());
        }
    }

    /// Changes a menu, which is created if there is none with that id.
    pub fn update_menu(&self, id: &HierarchicalId, change: impl FnOnce(&mut Menu)) {
        self.actions
            .update(|registry| change(registry.menu_mut(id)));
    }

    /// Adds an action to a menu, before another entry or at the end.
    pub fn insert_into_menu(
        &self,
        menu: HierarchicalId,
        action: impl Into<HierarchicalId>,
        before: Option<HierarchicalId>,
    ) {
        let entry = MenuEntry::Action(action.into());
        self.update_menu(&menu, |menu| match before {
            Some(before) => menu.insert_before(&before, entry),
            None => menu.entries.push(entry),
        });
    }

    /// Adds a menu to the menu bar, before another one or at the end.
    pub fn add_menu(&self, id: HierarchicalId, menu: Menu, before: Option<&HierarchicalId>) {
        self.actions.update(|registry| {
            *registry.menu_mut(&id) = menu;
            registry.add_to_menu_bar(id, before);
        });
    }

    /// The shortcuts of an action, as text.
    pub(crate) fn shortcut_text(&self, id: &HierarchicalId) -> Option<String> {
        self.actions
            .with(|registry| Some(registry.action(id)?.shortcuts().first()?.to_string()))
    }

    /// Feeds a key press to the shortcuts; true when one starts with it.
    /// `allowed` tells which actions may run now.
    pub(crate) fn press_key(
        &self,
        chords: Vec<KeyChord>,
        allowed: impl Fn(&HierarchicalId) -> bool,
    ) -> bool {
        let bindings = self
            .actions
            .with_untracked(|registry| registry.bindings().collect::<Vec<_>>());
        let bindings = bindings.into_iter().filter(|(_, id)| allowed(id));
        let matched = self
            .matcher
            .try_update_value(|matcher| matcher.press(chords, bindings));
        match matched {
            Some(ShortcutMatch::Triggered(id)) => {
                self.trigger(&id);
                true
            }
            Some(ShortcutMatch::Partial) => true,
            _ => false,
        }
    }

    // Help

    fn declared_topics(&self) -> Vec<HelpTopicId> {
        let mut topics: Vec<_> = self
            .environment()
            .config
            .declared_help_topics()
            .cloned()
            .collect();
        self.pages
            .with_value(|pages| topics.extend(pages.pages().map(|page| page.help_topic())));
        self.tool_windows
            .with_untracked(|manager| topics.extend(manager.help_topics().cloned()));
        topics
    }

    /// Every Help Topic the application can open, so that a test can check
    /// there is a page for each.
    pub fn declared_help_topics(&self) -> Vec<HelpTopicId> {
        HelpResolver::reachable(&self.environment().config, &self.declared_topics())
    }

    pub fn is_help_active(&self) -> bool {
        HelpResolver::is_active(&self.environment().config)
    }

    pub fn is_help_available(&self, topic: &HelpTopicId) -> bool {
        HelpResolver::is_available(&self.environment().config, topic)
    }

    /// Opens the page of a Help Topic; false when there is none.
    pub fn show_help(&self, topic: &HelpTopicId) -> bool {
        let url = HelpResolver::topic_url(&self.environment().config, topic);
        url.inspect(|url| self.open_url(url.as_str())).is_some()
    }

    pub fn show_help_contents(&self) -> bool {
        let url = HelpResolver::contents_url(&self.environment().config);
        url.inspect(|url| self.open_url(url.as_str())).is_some()
    }

    /// Opens help for what has the keyboard focus. Any element can carry a
    /// topic in its `data-help-topic` attribute.
    pub fn show_context_help(&self) {
        let topic = document()
            .active_element()
            .and_then(|element| element.closest("[data-help-topic]").ok().flatten())
            .and_then(|element| element.get_attribute("data-help-topic"))
            .map(HelpTopicId::new)
            .unwrap_or_default();
        let declared = self.declared_topics();
        let resolver = self.help.get_value();
        let url = resolver
            .borrow_mut()
            .context_url(&self.environment().config, &topic, &declared);
        if let Some(url) = url {
            self.open_url(url.as_str());
        }
    }

    fn log_help_status(&self) {
        if self.is_enabled(Feature::Help) && !self.is_help_active() {
            log::info!("Help is enabled, but no Help Base URL is set; help stays inactive");
        }
    }

    /// Opens a web page in the browser.
    pub fn open_url(&self, url: &str) {
        let handled = self
            .url_filter
            .get_value()
            .is_some_and(|filter| filter(url));
        if !handled {
            self.host.open_url(url);
        }
    }

    /// Lets the application deal with web pages itself: `filter` returns true
    /// for those that must not open in the browser.
    pub fn set_url_filter(&self, filter: impl Fn(&str) -> bool + 'static) {
        self.url_filter.set_value(Some(Rc::new(filter)));
    }

    // Appearance

    /// Adds a theme, which the user can choose from then on.
    pub fn register_theme(&self, theme: Theme) -> Result<(), ThemeError> {
        self.appearance
            .try_update(|manager| manager.register_theme(theme))
            .unwrap_or(Ok(()))
            .inspect_err(|error| log::error!("{error}"))
    }

    /// Adds icons, given as `(name, SVG)`, to an icon theme.
    pub fn add_icons(&self, theme: &str, icons: &[(&str, &str)]) {
        self.icons.update_value(|all| icon::add(all, theme, icons));
    }

    /// Whether the theme in effect is light or dark.
    pub fn color_scheme(&self) -> ColorScheme {
        self.appearance.with(AppearanceManager::color_scheme)
    }

    // Notifications

    /// Declares a group of notifications; its settings are on the
    /// Notifications page.
    pub fn register_notification_group(
        &self,
        id: impl Into<HierarchicalId>,
        display_name: impl Into<String>,
        default_display_type: DisplayType,
    ) {
        let (id, display_name) = (id.into(), display_name.into());
        let group = NotificationGroup {
            id,
            display_name,
            default_display_type,
        };
        self.notifications
            .update(|manager| manager.register_group(group));
    }

    /// Logs a notification and pops it up as the user wants it.
    pub fn notify(&self, notification: Notification) -> NotificationId {
        let now = chrono::Local::now().naive_local();
        let (id, pops_up) = self
            .with_settings(SettingsScope::Versionable, |settings| {
                self.notifications.try_update(|manager| {
                    let id = manager.post(notification, now, settings);
                    (
                        id,
                        manager
                            .entry(id)
                            .is_some_and(|e| e.display_type != DisplayType::None),
                    )
                })
            })
            .unwrap_or_default();
        if pops_up {
            self.balloons.update(|balloons| balloons.push(id));
        }
        id
    }

    pub fn remove_notification(&self, id: NotificationId) {
        self.close_balloon(id);
        self.notifications.update(|manager| {
            manager.remove(id);
        });
    }

    pub fn clear_notifications(&self) {
        self.balloons.update(Vec::clear);
        self.notifications.update(NotificationManager::clear);
    }

    pub(crate) fn close_balloon(&self, id: NotificationId) {
        self.balloons
            .update(|balloons| balloons.retain(|other| *other != id));
    }

    /// Whether there are notifications the user has not seen in the log.
    pub fn has_unread_notifications(&self) -> bool {
        self.notifications.with(NotificationManager::has_unread)
    }

    // Tool Windows

    /// Adds a Tool Window and the action that activates it. Its content is
    /// created when it is shown for the first time.
    pub fn register_tool_window(
        &self,
        descriptor: ToolWindowDescriptor,
        content: ToolWindowContent,
    ) -> Result<(), RegisterError> {
        let (id, title) = (descriptor.id.clone(), descriptor.title.clone());
        let app = *self;
        let target = id.clone();
        let mut action = Action::new(title, move || {
            app.update_tool_windows(|m| m.activate(&target))
        });
        action.icon = descriptor.icon.clone();
        if let Some(keys) = &descriptor.default_shortcut {
            action = action.shortcut(keys);
        }
        // The content has to be there when the window shows up.
        let name = id.name();
        let is_new = !self
            .tool_windows
            .with_untracked(|manager| manager.is_registered(&id));
        if is_new {
            self.contents.update_value(|contents| {
                contents.insert(name.clone(), content);
            });
        }
        let result = self.update_tool_windows(|manager| manager.register(descriptor));
        if let Err(error) = &result {
            log::error!("Could not register the Tool Window \"{name}\": {error}");
            if is_new {
                self.contents.update_value(|contents| {
                    contents.remove(&name);
                });
            }
            return result;
        }
        let action_id = activate_action_id(&id);
        self.register_action(action_id.clone(), action);
        self.insert_into_menu(aide_core::constants::window_tool_windows(), action_id, None);
        result
    }

    /// Removes a Tool Window and its activate action.
    pub fn unregister_tool_window(&self, id: &HierarchicalId) -> bool {
        if !self.update_tool_windows(|manager| manager.unregister(id)) {
            return false;
        }
        self.contents.update_value(|contents| {
            contents.remove(&id.name());
        });
        let action = activate_action_id(id);
        self.update_menu(&aide_core::constants::window_tool_windows(), |menu| {
            menu.entries
                .retain(|entry| *entry != MenuEntry::Action(action.clone()));
        });
        self.unregister_action(&action);
        true
    }

    /// Looks something up about the Tool Windows; reactive.
    pub fn with_tool_windows<T>(&self, read: impl FnOnce(&ToolWindowManager) -> T) -> T {
        self.tool_windows.with(read)
    }

    /// Shows, hides, moves, … Tool Windows. To add one, use
    /// [`register_tool_window`](Self::register_tool_window).
    ///
    /// # Panics
    ///
    /// If called from within itself or [`with_tool_windows`](Self::with_tool_windows).
    pub fn update_tool_windows<T>(&self, change: impl FnOnce(&mut ToolWindowManager) -> T) -> T {
        let (result, events) = self
            .tool_windows
            .try_update(|manager| (change(manager), manager.take_events()))
            .expect("the Tool Windows are in use");
        self.schedule_save();
        if events.contains(&ToolWindowEvent::LayoutsChanged) {
            commands::sync_layouts(*self);
        }
        commands::sync(*self);
        for event in &events {
            crate::tool_windows::after_event(event);
            for listener in self.listeners.get_value() {
                listener(event);
            }
        }
        result
    }

    /// Calls `listener` whenever something happens to a Tool Window.
    pub fn on_tool_window_event(&self, listener: impl Fn(&ToolWindowEvent) + 'static) {
        self.listeners
            .update_value(|listeners| listeners.push(Rc::new(listener)));
    }

    /// Adds aIDE's Notifications Tool Window: the log of all notifications.
    /// `customize` can change its place, shortcut and so on.
    pub fn enable_notifications_tool_window(
        &self,
        customize: impl FnOnce(ToolWindowDescriptor) -> ToolWindowDescriptor,
    ) -> Result<(), RegisterError> {
        builtin::enable_notifications_tool_window(*self, customize)
    }

    /// Adds aIDE's Log Tool Window, which shows the application's log live.
    /// `customize` can change its place, shortcut and so on.
    pub fn enable_log_tool_window(
        &self,
        customize: impl FnOnce(ToolWindowDescriptor) -> ToolWindowDescriptor,
    ) -> Result<(), RegisterError> {
        builtin::enable_log_tool_window(*self, customize)
    }

    // Window

    pub fn toggle_fullscreen(&self) {
        let fullscreen = !self.fullscreen.get_untracked();
        self.host.set_fullscreen(fullscreen);
        self.note_fullscreen(fullscreen);
    }

    pub(crate) fn note_fullscreen(&self, fullscreen: bool) {
        self.fullscreen.set(fullscreen);
        self.update_action(&aide_core::constants::view_fullscreen(), |action| {
            action.checked = Some(fullscreen);
        });
    }

    /// Closes the application, after asking the user if they want to be asked.
    pub fn request_close(&self) {
        self.host.acknowledge_close();
        if self.closing.get_value() {
            return;
        }
        let ask = self
            .with_settings(SettingsScope::Versionable, |s| {
                s.get(&keys::ask_exit_confirmation())
            })
            .unwrap_or(true);
        if ask {
            self.closing.set_value(true);
            let app = *self;
            let answer = move |exit| {
                app.closing.set_value(false);
                if exit {
                    app.close();
                }
            };
            self.scoped(|| crate::dialog::confirm_exit(app, answer));
        } else {
            self.close();
        }
    }

    fn close(self) {
        spawn_local(async move {
            self.save().await;
            self.host.close_window();
        });
    }
}

pub(crate) fn view_fn(content: impl Fn() -> AnyView + 'static) -> View {
    let content: Rc<dyn Fn() -> AnyView> = Rc::new(content);
    let _ = shared::<()>;
    Shared::new(content)
}
