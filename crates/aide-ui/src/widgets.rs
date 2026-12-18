//! Small components for dialogs, settings pages and Tool Windows.

use aide_core::{
    KeySequence,
    i18n::tr,
    keys::{KeyChord, MAX_CHORDS},
};
use leptos::{ev, prelude::*};

use crate::{icon::Icon, util::modifiers};

/// A titled group: the title and a line above the content.
#[component]
pub fn GroupBox(#[prop(into)] title: String, children: Children) -> impl IntoView {
    view! {
        <fieldset class="aide-group">
            <legend>{title}</legend>
            {children()}
        </fieldset>
    }
}

/// A text field to search with.
#[component]
pub fn SearchField(
    value: RwSignal<String>,
    #[prop(into)] placeholder: String,
    /// Runs when the user presses Enter.
    #[prop(optional, into)]
    on_commit: Option<Callback<()>>,
) -> impl IntoView {
    let on_keydown = move |event: ev::KeyboardEvent| match event.key().as_str() {
        "Enter" => {
            event.prevent_default();
            if let Some(on_commit) = on_commit {
                on_commit.run(());
            }
        }
        // Clears the field first; only then Esc closes a dialog.
        "Escape" if value.with_untracked(|value| !value.is_empty()) => {
            event.prevent_default();
            event.stop_propagation();
            value.set(String::new());
        }
        _ => {}
    };
    view! {
        <span class="aide-search">
            <Icon name="edit-find" />
            <input
                type="text"
                role="searchbox"
                aria-label=placeholder.clone()
                placeholder=placeholder
                bind:value=value
                on:keydown=on_keydown
            />
        </span>
    }
}

/// A field that takes key presses as a shortcut. Backspace clears it.
#[component]
pub fn KeySequenceEdit(
    value: RwSignal<Option<KeySequence>>,
    #[prop(optional)] autofocus: bool,
) -> impl IntoView {
    // Further key presses extend the sequence until the field is left.
    let extending = RwSignal::new(false);
    let on_keydown = move |event: ev::KeyboardEvent| {
        let plain = !event.ctrl_key() && !event.alt_key() && !event.meta_key();
        if plain && matches!(event.key().as_str(), "Tab" | "Escape") {
            return;
        }
        event.prevent_default();
        event.stop_propagation();
        if plain && event.key() == "Backspace" {
            value.set(None);
            return;
        }
        let pressed = KeyChord::from_dom(&event.key(), &event.code(), modifiers(&event));
        let Some(chord) = pressed.into_iter().next() else {
            return;
        };
        let mut chords = match value.get_untracked() {
            Some(keys) if extending.get_untracked() && keys.chords().len() < MAX_CHORDS => {
                keys.chords().to_vec()
            }
            _ => Vec::new(),
        };
        chords.push(chord);
        extending.set(true);
        value.set(KeySequence::new(chords));
    };
    view! {
        <input
            type="text"
            class="aide-keys"
            readonly
            autofocus=autofocus
            data-captures-keys=""
            placeholder=tr("QKeySequenceEdit", "Press shortcut")
            prop:value=move || value.with(|keys| keys.as_ref().map(ToString::to_string).unwrap_or_default())
            on:keydown=on_keydown
            on:blur=move |_| extending.set(false)
        />
    }
}
