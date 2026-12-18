//! The live view of the application's log.

use aide_core::{
    i18n::tr,
    logging::{LogLevel, LogRecord},
};
use leptos::{html, prelude::*};

use crate::{app::App, menu::mnemonic_label, util::element_size};

/// The height of a line, which has to agree with the style sheet.
const ROW: i32 = 22;

/// The part of the log that is in sight; there can be too many records to put
/// them all into the page.
#[derive(Clone, Debug, Default, PartialEq)]
struct Window {
    total: usize,
    first: usize,
    records: Vec<LogRecord>,
}

/// Shows the log live, from a level upwards.
#[component]
pub fn LogView() -> impl IntoView {
    let app = App::current();
    let text = |text| tr("LogView", text);
    let column = |text| tr("LogRecordModel", text);
    let level = RwSignal::new(LogLevel::Trace);
    let auto_scroll = RwSignal::new(true);
    let scroller = NodeRef::<html::Div>::new();
    let size = element_size(scroller);
    let scroll_top = RwSignal::new(0);

    let window = Memo::new(move |_| {
        let level = level.get();
        app.log.with(|log| {
            let total = log.records().filter(|record| record.level >= level).count();
            let fitting = (size.get().1 / ROW + 2).cast_unsigned() as usize;
            let first = if auto_scroll.get() {
                total.saturating_sub(fitting)
            } else {
                (scroll_top.get() / ROW).cast_unsigned() as usize
            };
            let matching = log.records().filter(|record| record.level >= level);
            let records = matching.skip(first).take(fitting).cloned().collect();
            Window {
                total,
                first,
                records,
            }
        })
    });
    let total = Memo::new(move |_| window.with(|window| window.total));
    Effect::new(move |_| {
        total.track();
        size.track();
        if auto_scroll.get()
            && let Some(scroller) = scroller.get()
        {
            request_animation_frame(move || scroller.set_scroll_top(scroller.scroll_height()));
        }
    });
    let on_scroll = move |_| {
        let Some(scroller) = scroller.get_untracked() else {
            return;
        };
        let (old, top) = (scroll_top.get_untracked(), scroller.scroll_top());
        scroll_top.set(top);
        let at_end = top + scroller.client_height() >= scroller.scroll_height() - ROW / 2;
        // New records leave the position alone, so only moving up is the user
        // looking at something older.
        if at_end {
            auto_scroll.set(true);
        } else if top < old {
            auto_scroll.set(false);
        }
    };
    let line = |record: LogRecord| {
        let time = record.time();
        view! {
            <div class=format!("aide-log-line aide-log-{}", record.level.name()) role="row">
                <span role="cell">{time}</span>
                <span role="cell" class="aide-log-level">{record.level.label()}</span>
                <span role="cell" title=record.logger.clone()>{record.logger.clone()}</span>
                <span role="cell" title=record.message.clone()>{record.message.clone()}</span>
            </div>
        }
    };
    let levels = LogLevel::ALL.map(|option| {
        view! { <option value=option.name()>{option.label()}</option> }
    });
    let choose = move |name: String| {
        level.set(
            LogLevel::ALL
                .into_iter()
                .find(|l| l.name() == name)
                .unwrap_or(LogLevel::Trace),
        );
    };
    view! {
        <div class="aide-log">
            <div class="aide-log-bar">
                <label>
                    {mnemonic_label(&text("&Level:"))}
                    <select
                        prop:value=move || level.get().name()
                        on:change:target=move |event| choose(event.target().value())
                    >
                        {levels}
                    </select>
                </label>
                <label title=text("Scroll to each new record as it arrives")>
                    <input type="checkbox" bind:checked=auto_scroll />
                    {mnemonic_label(&text("&Auto-scroll"))}
                </label>
            </div>
            <div class="aide-log-line aide-log-header" role="row">
                {["Time", "Level", "Logger", "Message"]
                    .map(|title| view! { <span role="columnheader">{column(title)}</span> })}
            </div>
            <div class="aide-log-scroller" role="log" aria-live="off" tabindex="0" node_ref=scroller on:scroll=on_scroll>
                <div class="aide-log-lines" style:height=move || format!("{}px", window.with(|w| w.total) as i32 * ROW)>
                    <div style:transform=move || format!("translateY({}px)", window.with(|w| w.first) as i32 * ROW)>
                        <For
                            each=move || window.get().records
                            key=|record| record.sequence
                            children=line
                        />
                    </div>
                </div>
            </div>
        </div>
    }
}
