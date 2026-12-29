use super::*;
use crate::text::Buffer;
use jiff::civil::{date, datetime};

#[test]
fn reads_and_writes_a_plan() {
    let text = "Referat ⏫ 🔁 every 2 weeks 📅 2026-12-31 ⏰ 2026-12-31 09:05 #schule ✅ 2026-12-30";
    let plan = plan_of(text);
    let wanted = Plan { due: Some(date(2026, 12, 31)), bell: Some(datetime(2026, 12, 31, 9, 5, 0, 0)), every: Some(Every::Week(2)), high: 2 };
    assert_eq!((plan, clean(text).as_str()), (wanted, "Referat #schule"));
    assert_eq!(write(text, &plan), "Referat #schule ✅ 2026-12-30 ⏫ 🔁 every 2 weeks 📅 2026-12-31 ⏰ 2026-12-31 09:05");
    assert_eq!(write("Referat", &Plan::default()), "Referat");
    assert_eq!(write("Milch 📅 2026-01-01", &Plan::default()), "Milch");
}

#[test]
fn leaves_what_it_does_not_know() {
    for text in ["Party ⏰ spät 📅 bald", "🔁 every Monday when done", "Ziel 🛫 2026-01-01", "📅 2026-13-40"] {
        assert_eq!((plan_of(text), write(text, &Plan::default()).as_str()), (Plan::default(), text));
    }
    assert_eq!(plan_of("Zahnarzt 📅\u{fe0f} 2026-12-31 ⏰ 8:30").bell, Some(datetime(2026, 12, 31, 8, 30, 0, 0)));
}

#[test]
fn finds_the_next_day() {
    let next = |every, from, today| Plan { due: Some(from), every: Some(every), ..Plan::default() }.next(today).unwrap().due.unwrap();
    assert_eq!(next(Every::Week(1), date(2026, 12, 7), date(2026, 12, 29)), date(2027, 1, 4));
    assert_eq!(next(Every::Week(1), date(2026, 12, 31), date(2026, 12, 29)), date(2027, 1, 7));
    assert_eq!(next(Every::Workday, date(2026, 12, 25), date(2026, 12, 25)), date(2026, 12, 28));
    assert_eq!(next(Every::Month(1), date(2027, 1, 31), date(2027, 1, 31)), date(2027, 2, 28));
    let bell = Plan { bell: Some(datetime(2026, 12, 1, 7, 0, 0, 0)), every: Some(Every::Day(1)), ..Plan::default() };
    assert_eq!(bell.next(date(2026, 12, 29)).unwrap(), Plan { bell: Some(datetime(2026, 12, 29, 7, 0, 0, 0)), ..bell });
}

#[test]
fn repeats_a_task_when_it_is_done() {
    let mut buffer = Buffer::new("- [ ] Müll 🔁 every week 📅 2999-01-01\n- [ ] Rest");
    assert!(buffer.tick(2));
    assert_eq!(buffer.text, "- [ ] Müll 🔁 every week 📅 2999-01-08\n- [x] Müll 🔁 every week 📅 2999-01-01\n- [ ] Rest");
    let at = buffer.text.find("[x]").unwrap();
    assert!(buffer.tick(at));
    assert_eq!(buffer.text.matches("Müll").count(), 2);
}

#[test]
fn plans_a_line() {
    let plan = Plan { due: Some(date(2026, 12, 31)), ..Plan::default() };
    let mut buffer = Buffer::new("# Titel\n- [ ] Kaufen 📅 2026-01-01\n- Punkt\n  Text");
    assert!(buffer.plan(12, &plan) && buffer.plan(40, &plan));
    let at = buffer.text.find("Text").unwrap();
    assert!(buffer.plan(at, &plan) && !buffer.plan(2, &plan));
    assert_eq!(buffer.text, "# Titel\n- [ ] Kaufen 📅 2026-12-31\n- [ ] Punkt 📅 2026-12-31\n  - [ ] Text 📅 2026-12-31");
}

#[test]
fn treats_a_sign_as_one_letter() {
    let mut buffer = Buffer::new("- [ ] Kaufen 📅 2026-01-01");
    buffer.go(buffer.text.len(), false);
    buffer.left(false);
    assert_eq!(buffer.head, buffer.text.find('📅').unwrap());
    buffer.right(false);
    assert_eq!(buffer.head, buffer.text.len());
    buffer.backspace(false);
    assert_eq!(buffer.text, "- [ ] Kaufen ");
    assert_eq!(buffer.find_task(0, "Kaufen"), Some(6));
}

#[test]
fn understands_a_date_in_words() {
    let now = datetime(2026, 12, 29, 15, 0, 0, 0);
    let due = |text: &str| {
        let (own, plan) = speak(text, now);
        (
            own,
            plan.due.map(|due| due.to_string()).unwrap_or_default(),
            plan.bell.map(|bell| bell.strftime("%d. %H:%M").to_string()).unwrap_or_default(),
        )
    };
    let wanted = |own: &str, due: &str, bell: &str| (own.to_string(), due.to_string(), bell.to_string());
    assert_eq!(due("Milch kaufen morgen"), wanted("Milch kaufen", "2026-12-30", ""));
    assert_eq!(due("Call Tom tomorrow at 9:30"), wanted("Call Tom", "2026-12-30", "30. 09:30"));
    assert_eq!(due("Referat am 7.1. um 8 Uhr halten"), wanted("Referat halten", "2027-01-07", "07. 08:00"));
    assert_eq!(due("Freitag Sport"), wanted("Sport", "2027-01-01", ""));
    assert_eq!(due("Anruf 14:00"), wanted("Anruf", "2026-12-30", "30. 14:00"));
    assert_eq!(due("Fest am 24. Dezember"), wanted("Fest", "2027-12-24", ""));
    assert_eq!(due("Morgen"), wanted("Morgen", "", ""));
    assert_eq!(due("2 Eier und 3.5 Liter"), wanted("2 Eier und 3.5 Liter", "", ""));
}
