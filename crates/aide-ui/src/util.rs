//! Small helpers around the DOM.

use std::{cell::RefCell, rc::Rc};

use leptos::{ev, html::ElementType, prelude::*};
use send_wrapper::SendWrapper;
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{Element, HtmlElement, KeyboardEvent, PointerEvent};

/// Something of this thread in a view, which Leptos wants to be `Send`. There
/// is only one thread in the browser.
pub type Shared<T> = SendWrapper<Rc<T>>;

pub type Local<T> = RwSignal<T, LocalStorage>;

pub fn shared<T>(value: T) -> Shared<T> {
    SendWrapper::new(Rc::new(value))
}

pub fn active_element() -> Option<HtmlElement> {
    document().active_element()?.dyn_into().ok()
}

pub fn focus(element: &HtmlElement) {
    // Fails for elements that cannot have the focus; nothing to do then.
    let _ = element.focus();
}

/// The elements below `root` that match `selector`.
pub fn query(root: &Element, selector: &str) -> Vec<HtmlElement> {
    let Ok(list) = root.query_selector_all(selector) else {
        return Vec::new();
    };
    (0..list.length())
        .filter_map(|index| list.item(index)?.dyn_into().ok())
        .collect()
}

/// The elements below `root` the Tab key stops at.
pub fn focusable(root: &Element) -> Vec<HtmlElement> {
    const SELECTOR: &str = "button:not(:disabled), input:not(:disabled), select:not(:disabled), \
                            textarea:not(:disabled), a[href], [tabindex='0']";
    query(root, SELECTOR)
        .into_iter()
        .filter(|element| element.offset_parent().is_some())
        .collect()
}

pub fn modifiers(event: &KeyboardEvent) -> [bool; 4] {
    [
        event.ctrl_key(),
        event.alt_key(),
        event.shift_key(),
        event.meta_key(),
    ]
}

/// Follows the pointer from a press until it is released (`true`) or the user
/// gives up with Esc (`false`).
pub fn track_pointer(on_move: impl Fn(&PointerEvent) + 'static, on_end: impl Fn(bool) + 'static) {
    let handles = Rc::new(RefCell::new(Vec::new()));
    let end = {
        let handles = handles.clone();
        Rc::new(move |finished| {
            let taken: Vec<WindowListenerHandle> = handles.borrow_mut().drain(..).collect();
            if !taken.is_empty() {
                taken.into_iter().for_each(WindowListenerHandle::remove);
                on_end(finished);
            }
        })
    };
    let (released, cancelled, escaped) = (end.clone(), end.clone(), end);
    *handles.borrow_mut() = vec![
        window_event_listener(ev::pointermove, move |event| on_move(&event)),
        window_event_listener(ev::pointerup, move |_| released(true)),
        window_event_listener(ev::pointercancel, move |_| cancelled(false)),
        window_event_listener(ev::keydown, move |event| {
            if event.key() == "Escape" {
                escaped(false);
            }
        }),
    ];
}

/// The size of an element in whole pixels; (0, 0) while it is not shown.
pub fn element_size<E>(node: NodeRef<E>) -> ReadSignal<(i32, i32)>
where
    E: ElementType + 'static,
    E::Output: JsCast + Clone + AsRef<Element> + 'static,
{
    let (size, set_size) = signal((0, 0));
    Effect::new(move |_| {
        let Some(element) = node.get() else { return };
        let element = AsRef::<Element>::as_ref(&element).clone();
        let measured = element.clone();
        let callback = Closure::<dyn FnMut()>::new(move || {
            set_size.set((measured.client_width(), measured.client_height()));
        });
        match web_sys::ResizeObserver::new(callback.as_ref().unchecked_ref()) {
            Ok(observer) => {
                observer.observe(&element);
                let guard = SendWrapper::new((observer, callback));
                on_cleanup(move || guard.0.disconnect());
            }
            Err(_) => set_size.set((element.client_width(), element.client_height())),
        }
    });
    size
}

/// Moves an element, positioned in pixels, so that it is inside the window.
pub fn keep_inside_window(element: &HtmlElement) {
    const MARGIN: f64 = 4.0;
    let rect = element.get_bounding_client_rect();
    let extent = |value: Result<wasm_bindgen::JsValue, _>| {
        value
            .ok()
            .and_then(|value| value.as_f64())
            .unwrap_or(f64::MAX)
    };
    let (width, height) = (
        extent(window().inner_width()),
        extent(window().inner_height()),
    );
    let shift = |start: f64, end: f64, limit: f64| {
        let back = (end + MARGIN - limit).max(0.0);
        -(back.min((start - MARGIN).max(0.0)))
    };
    let dx = shift(rect.left(), rect.right(), width);
    let dy = shift(rect.top(), rect.bottom(), height);
    let transform = format!("translate({dx}px, {dy}px)");
    let _ = web_sys::HtmlElement::style(element).set_property("transform", &transform);
}

pub fn copy_to_clipboard(text: String) {
    wasm_bindgen_futures::spawn_local(async move {
        let written = window().navigator().clipboard().write_text(&text);
        if wasm_bindgen_futures::JsFuture::from(written).await.is_err() {
            log::warn!("Could not copy to the clipboard");
        }
    });
}
