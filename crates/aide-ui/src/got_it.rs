//! "Got it" hints: bubbles that point at something new.

use std::{rc::Rc, time::Duration};

use aide_core::{got_it, i18n::tr, protocol::SettingsScope};
use leptos::{html, prelude::*};
use web_sys::HtmlElement;

use crate::{
    app::App,
    util::{Shared, shared},
};

const GAP: f64 = 10.0;
const MARGIN: f64 = 8.0;
const ARROW_OFFSET: f64 = 20.0;
/// How often to look whether the target is where it was.
const FOLLOW: Duration = Duration::from_millis(100);

/// The side of the target a hint is on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GotItPosition {
    #[default]
    Below,
    Above,
    Right,
    Left,
}

/// A hint that goes away for good once the user has got it.
#[derive(Clone)]
pub struct GotIt {
    id: String,
    text: String,
    header: Option<String>,
    step: Option<String>,
    link: Option<(String, Shared<dyn Fn()>)>,
    max_count: u32,
    timeout: Option<Duration>,
    position: GotItPosition,
}

impl GotIt {
    /// `id` is what the number of times it was shown is remembered by.
    pub fn new(id: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            header: None,
            step: None,
            link: None,
            max_count: 1,
            timeout: None,
            position: GotItPosition::default(),
        }
    }

    #[must_use]
    pub fn header(mut self, header: impl Into<String>) -> Self {
        self.header = Some(header.into());
        self
    }

    /// A number or other short text in front, e.g. in a tour.
    #[must_use]
    pub fn step(mut self, step: impl Into<String>) -> Self {
        self.step = Some(step.into());
        self
    }

    #[must_use]
    pub fn link(mut self, text: impl Into<String>, run: impl Fn() + 'static) -> Self {
        let run: Rc<dyn Fn()> = Rc::new(run);
        self.link = Some((text.into(), Shared::new(run)));
        self
    }

    /// How often to show the hint; once by default.
    #[must_use]
    pub fn show_count(mut self, count: u32) -> Self {
        self.max_count = count;
        self
    }

    /// Makes the hint go away by itself, without a button.
    #[must_use]
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    #[must_use]
    pub fn position(mut self, position: GotItPosition) -> Self {
        self.position = position;
        self
    }
}

#[derive(Clone)]
pub struct GotItRequest {
    serial: u64,
    hint: GotIt,
    target: Shared<HtmlElement>,
}

impl App {
    /// Shows a hint at `target`, unless the user has seen it often enough.
    /// Hints wait for each other and for their target to be visible.
    pub fn show_got_it(&self, hint: GotIt, target: HtmlElement) {
        let wanted = self.with_settings(SettingsScope::Unversionable, |settings| {
            got_it::can_show(settings, &hint.id, hint.max_count)
        });
        let waiting = self
            .hints
            .with_untracked(|hints| hints.iter().any(|other| other.hint.id == hint.id));
        if wanted && !waiting {
            let request = GotItRequest {
                serial: self.new_id(),
                hint,
                target: shared(target),
            };
            self.hints.update(|hints| hints.push(request));
        }
    }

    /// Makes a hint appear again even though the user has seen it.
    pub fn forget_got_it(&self, id: &str) {
        self.with_settings(SettingsScope::Unversionable, |settings| {
            got_it::forget(settings, id)
        });
    }
}

#[component]
pub fn GotItLayer() -> impl IntoView {
    let app = App::current();
    let current = move || app.hints.with(|hints| hints.first().cloned());
    view! { <For each=current key=|request| request.serial children=hint_view /> }
}

/// Where the hint and its arrow go, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spot {
    x: f64,
    y: f64,
    arrow_x: f64,
    arrow_y: f64,
}

fn spot(position: GotItPosition, target: &HtmlElement, bubble: &HtmlElement) -> Option<Spot> {
    let rect = target.get_bounding_client_rect();
    if !target.is_connected() || rect.width() == 0.0 || rect.height() == 0.0 {
        return None;
    }
    let (width, height) = (
        f64::from(bubble.offset_width()),
        f64::from(bubble.offset_height()),
    );
    let center = (
        rect.left() + rect.width() / 2.0,
        rect.top() + rect.height() / 2.0,
    );
    let (x, y) = match position {
        GotItPosition::Below => (center.0 - ARROW_OFFSET, rect.bottom() + GAP),
        GotItPosition::Above => (center.0 - ARROW_OFFSET, rect.top() - GAP - height),
        GotItPosition::Right => (rect.right() + GAP, center.1 - ARROW_OFFSET),
        GotItPosition::Left => (rect.left() - GAP - width, center.1 - ARROW_OFFSET),
    };
    let root = document().document_element()?;
    let limit = |size: i32, extent: f64| (f64::from(size) - extent - MARGIN).max(MARGIN);
    let x = x.clamp(MARGIN, limit(root.client_width(), width));
    let y = y.clamp(MARGIN, limit(root.client_height(), height));
    let (arrow_x, arrow_y) = match position {
        GotItPosition::Below => (center.0 - x, 0.0),
        GotItPosition::Above => (center.0 - x, height),
        GotItPosition::Right => (0.0, center.1 - y),
        GotItPosition::Left => (width, center.1 - y),
    };
    Some(Spot {
        x,
        y,
        arrow_x,
        arrow_y,
    })
}

fn hint_view(request: GotItRequest) -> impl IntoView {
    let app = App::current();
    let GotItRequest {
        serial,
        hint,
        target,
    } = request;
    let GotIt {
        id,
        text,
        header,
        step,
        link,
        max_count,
        timeout,
        position,
    } = hint;
    let bubble = NodeRef::<html::Div>::new();
    let place = RwSignal::new(None);
    let follow = move || {
        if let Some(bubble) = bubble.get_untracked() {
            let now = spot(position, &target, &bubble);
            if place.get_untracked() != now {
                place.set(now);
            }
        }
    };
    request_animation_frame(follow.clone());
    if let Ok(interval) = set_interval_with_handle(follow, FOLLOW) {
        on_cleanup(move || interval.clear());
    }
    let finish = move || {
        app.with_settings(SettingsScope::Unversionable, |settings| {
            got_it::record_shown(settings, &id, max_count);
        });
        app.hints
            .update(|hints| hints.retain(|request| request.serial != serial));
    };
    let finish = StoredValue::new_local(finish);
    let visible = Memo::new(move |_| place.with(Option::is_some));
    if let Some(timeout) = timeout {
        Effect::new(move |_| {
            if visible.get()
                && let Ok(timer) =
                    set_timeout_with_handle(move || finish.with_value(|finish| finish()), timeout)
            {
                on_cleanup(move || timer.clear());
            }
        });
    }
    let pixels = move |read: fn(&Spot) -> f64| {
        move || place.with(|p| p.as_ref().map(|p| format!("{}px", read(p))))
    };
    view! {
        <div
            class="aide-gotit"
            role="status"
            node_ref=bubble
            style:visibility=move || if visible.get() { "visible" } else { "hidden" }
            style:left=pixels(|spot| spot.x)
            style:top=pixels(|spot| spot.y)
        >
            <span
                class="aide-gotit-arrow"
                style:left=pixels(|spot| spot.arrow_x)
                style:top=pixels(|spot| spot.arrow_y)
            ></span>
            {header.map(|header| view! { <strong>{header}</strong> })}
            <p>{step.map(|step| view! { <span class="aide-gotit-step">{step}</span> })} {text}</p>
            <div class="aide-gotit-buttons">
                {timeout
                    .is_none()
                    .then(|| {
                        view! {
                            <button class="aide-primary" on:click=move |_| finish.with_value(|finish| finish())>
                                {tr("GotItTooltip", "Got it")}
                            </button>
                        }
                    })}
                {link
                    .map(|(text, run)| {
                        view! { <button class="aide-link" on:click=move |_| app.scoped(&**run)>{text}</button> }
                    })}
            </div>
        </div>
    }
}
