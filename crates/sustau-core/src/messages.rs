//! BRK-3: where each list of break messages is up to. Each list (short breaks, long breaks, each of your break
//! types, custom breaks) keeps its own place, so a break always shows the next message of its own list, whatever
//! the schedule and however long the list. The break screen shuffles the list per round (`src/lib/messages.ts`).

use std::collections::HashMap;

use crate::engine::BreakModel;
use crate::history::BreakKind;

/// The list a break's message comes from.
pub fn list_of(b: &BreakModel) -> String {
    match (&b.own, b.kind) {
        (Some(own), _) => own.id.as_ref().map_or_else(|| "custom".to_string(), |id| format!("type:{id}")),
        (None, BreakKind::Short) => "short".to_string(),
        (None, _) => "long".to_string(),
    }
}

/// How many messages each list has shown.
#[derive(Debug, Default)]
pub struct Turns {
    next: HashMap<String, u32>,
}

impl Turns {
    /// This break's turn of `list`: 0, 1, 2, … counted per list.
    pub fn take(&mut self, list: &str) -> u32 {
        let next = self.next.entry(list.to_string()).or_default();
        let turn = *next;
        *next = next.wrapping_add(1);
        turn
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::OwnView;

    fn brk(kind: BreakKind, own: Option<Option<&str>>) -> BreakModel {
        BreakModel {
            kind,
            secs: 20,
            skip_in: None,
            can_snooze: true,
            own: own.map(|id| OwnView {
                id: id.map(str::to_string),
                name: "Walk".into(),
                icon: "walk".into(),
                open: false,
            }),
        }
    }

    /// Proves BRK-3 AC2.
    #[test]
    fn each_list_keeps_its_own_place() {
        let short = brk(BreakKind::Short, None);
        let long = brk(BreakKind::Long, None);
        let walk = brk(BreakKind::Own, Some(Some("walk")));
        let custom = brk(BreakKind::Own, Some(None));
        assert_eq!(list_of(&short), "short");
        assert_eq!(list_of(&long), "long");
        assert_eq!(list_of(&walk), "type:walk");
        assert_eq!(list_of(&custom), "custom");

        // every 3rd break long, with a walk now and then: each list still counts 0, 1, 2, … on its own
        let mut turns = Turns::default();
        let day = [&short, &short, &long, &walk, &short, &short, &long, &custom, &short, &short, &long, &walk];
        let taken: Vec<(String, u32)> = day.iter().map(|b| (list_of(b), turns.take(&list_of(b)))).collect();
        let of = |list: &str| taken.iter().filter(|(l, _)| l == list).map(|(_, t)| *t).collect::<Vec<_>>();
        assert_eq!(of("short"), [0, 1, 2, 3, 4, 5]);
        assert_eq!(of("long"), [0, 1, 2]);
        assert_eq!(of("type:walk"), [0, 1]);
        assert_eq!(of("custom"), [0]);
    }
}
