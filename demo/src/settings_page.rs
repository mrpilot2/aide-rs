//! A settings page with every kind of input.

use std::time::Duration;

use aide_ui::{
    DataTable, Draft, HelpTopicId, KeySequence, KeySequenceEdit, SettingsPage, SettingsPageModel,
    i18n::tr, prelude::*,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct State {
    /// The chosen radio button of each of two groups.
    radio: [u8; 2],
    check: [bool; 2],
    combo: [u8; 2],
    font: String,
    line: [String; 2],
    spin: [i32; 2],
    double_spin: [f64; 2],
    slider: [i32; 2],
    keys: [Option<String>; 2],
    time: String,
    date: String,
    date_time: String,
    text: [String; 2],
}

impl Default for State {
    fn default() -> Self {
        Self {
            radio: [0, 1],
            check: [false, true],
            combo: [1, 0],
            font: "Ubuntu".into(),
            line: ["Demo text".into(), "Another demo text".into()],
            spin: [5, 10],
            double_spin: [17.3, 23.3],
            slider: [25, 5],
            keys: [Some("Ctrl+F".into()), Some("Ctrl+Alt+F4".into())],
            time: "13:30:24".into(),
            date: "2020-03-27".into(),
            date_time: "2013-01-22T08:01:03".into(),
            text: ["Demo text edit".into(), "Demo plain text edit".into()],
        }
    }
}

pub struct DemoSettingsPage {
    app: App,
    group: HierarchicalId,
    draft: Draft<State>,
}

impl DemoSettingsPage {
    pub fn new(app: App, name: &str) -> Self {
        let group = HierarchicalId::from(["Demo Page 1", "Demo Subpage 1", name]);
        Self {
            app,
            group,
            draft: Draft::new(State::default()),
        }
    }
}

impl SettingsPageModel for DemoSettingsPage {
    fn group(&self) -> HierarchicalId {
        self.group.clone()
    }

    fn group_titles(&self) -> Vec<String> {
        self.group
            .levels()
            .iter()
            .map(|level| tr("DemoSettingsPage", level))
            .collect()
    }

    fn help_topic(&self) -> HelpTopicId {
        HelpTopicId::new("demo-settings")
    }

    fn is_modified(&self) -> bool {
        self.draft.is_modified()
    }

    fn reset(&self) {
        let stored = self
            .app
            .with_settings(SettingsScope::Unversionable, |s| s.get(&self.group));
        self.draft.load(stored.unwrap_or_default());
    }

    fn apply(&self) {
        let state = self.draft.commit();
        self.app
            .with_settings(SettingsScope::Unversionable, |s| s.set(&self.group, &state));
    }
}

type Value<T> = RwSignal<T>;

fn text_input(
    draft: Value<State>,
    kind: &'static str,
    field: fn(&mut State) -> &mut String,
) -> impl IntoView {
    view! {
        <input
            type=kind
            step="1"
            prop:value=move || field(&mut draft.get()).clone()
            on:input:target=move |event| {
                let value = event.target().value();
                draft.update(|draft| *field(draft) = value);
            }
        />
    }
}

fn number_input<T>(
    draft: Value<State>,
    kind: &'static str,
    field: fn(&mut State) -> &mut T,
) -> impl IntoView
where
    T: Copy + ToString + std::str::FromStr + 'static,
{
    let step = if std::any::type_name::<T>() == "f64" {
        "0.1"
    } else {
        "1"
    };
    view! {
        <input
            type=kind
            step=step
            min="0"
            max="99"
            prop:value=move || field(&mut draft.get()).to_string()
            on:input:target=move |event| {
                if let Ok(value) = event.target().value().parse() {
                    draft.update(|draft| *field(draft) = value);
                }
            }
        />
    }
}

fn keys_input(draft: Value<State>, index: usize) -> impl IntoView {
    let parse = |text: &Option<String>| {
        text.as_ref()
            .and_then(|text| text.parse::<KeySequence>().ok())
    };
    let value = RwSignal::new(None);
    Effect::new(move |_| {
        let stored = draft.with(|draft| parse(&draft.keys[index]));
        if value.get_untracked() != stored {
            value.set(stored);
        }
    });
    Effect::new(move |before: Option<()>| {
        let new = value.with(|keys| keys.as_ref().map(ToString::to_string));
        if before.is_some() && draft.with_untracked(|draft| draft.keys[index] != new) {
            draft.update(|draft| draft.keys[index] = new);
        }
    });
    view! { <KeySequenceEdit value=value /> }
}

impl SettingsPage for DemoSettingsPage {
    fn view(&self) -> AnyView {
        let text = |text| tr("DemoSettingsPage", text);
        let draft = self.draft.value;
        let page = self.group.name();
        let page = StoredValue::new(page);
        let radio = move |group: usize, choice: u8, label: &str| {
            let name = page.with_value(|page| format!("{page}/{group}"));
            view! {
                <label>
                    <input
                        type="radio"
                        name=name
                        prop:checked=move || draft.with(|draft| draft.radio[group] == choice)
                        on:change=move |_| draft.update(|draft| draft.radio[group] = choice)
                    />
                    <span>{tr("DemoSettingsPage", label).replace('&', "")}</span>
                </label>
            }
        };
        let check = move |index: usize| {
            view! {
                <label>
                    <input
                        type="checkbox"
                        prop:checked=move || draft.with(|draft| draft.check[index])
                        on:change:target=move |event| {
                            let checked = event.target().checked();
                            draft.update(|draft| draft.check[index] = checked);
                        }
                    />
                    <span>{tr("DemoSettingsPage", "CheckBox")}</span>
                </label>
            }
        };
        let combo = move |index: usize| {
            let options = [0_u8, 1, 2].map(|choice| {
                let chosen = move || draft.with(|draft| draft.combo[index] == choice);
                let label = tr("DemoSettingsPage", &(choice + 1).to_string());
                view! { <option value=choice selected=chosen>{label}</option> }
            });
            view! {
                <select on:change:target=move |event| {
                    if let Ok(choice) = event.target().value().parse() {
                        draft.update(|draft| draft.combo[index] = choice);
                    }
                }>{options}</select>
            }
        };
        let rows = RwSignal::new(vec![
            vec!["apple".to_owned(), "red".to_owned()],
            vec!["banana".to_owned(), "yellow".to_owned()],
            vec!["cherry".to_owned(), "red".to_owned()],
        ]);
        let add_later = move |_| {
            set_timeout(
                move || rows.update(|rows| rows.push(vec!["Hello".into(), String::new()])),
                Duration::from_secs(1),
            );
        };
        let area = move |index: usize| {
            view! {
                <textarea
                    rows="3"
                    prop:value=move || draft.with(|draft| draft.text[index].clone())
                    on:input:target=move |event| {
                        let value = event.target().value();
                        draft.update(|draft| draft.text[index] = value);
                    }
                ></textarea>
            }
        };
        view! {
            <GroupBox title=text("GroupBox")>
                {radio(0, 0, "RadioButton")} {radio(0, 1, "RadioB&utton")}
                {check(0)} {combo(0)}
            </GroupBox>
            <GroupBox title=text("Form")>
                {radio(1, 0, "RadioButton")} {radio(1, 1, "RadioBu&tton")} {check(1)}
                {combo(1)} {text_input(draft, "text", |state| &mut state.font)}
                {text_input(draft, "text", |state| &mut state.line[0])}
                {text_input(draft, "text", |state| &mut state.line[1])}
                {number_input(draft, "number", |state| &mut state.spin[0])}
                {number_input(draft, "number", |state| &mut state.spin[1])}
                {number_input(draft, "number", |state| &mut state.double_spin[0])}
                {number_input(draft, "number", |state| &mut state.double_spin[1])}
                {number_input(draft, "range", |state| &mut state.slider[0])}
                {number_input(draft, "range", |state| &mut state.slider[1])} {keys_input(draft, 0)}
                {keys_input(draft, 1)} {text_input(draft, "time", |state| &mut state.time)}
                {text_input(draft, "date", |state| &mut state.date)}
                {text_input(draft, "datetime-local", |state| &mut state.date_time)} {area(0)} {area(1)}
            </GroupBox>
            <button on:click=add_later>{text("Add to table after 1 second")}</button>
            <DataTable
                id=self.group.level("Table")
                headers=vec!["Name".into(), "Color".into()]
                rows=rows
            />
        }
        .into_any()
    }
}
