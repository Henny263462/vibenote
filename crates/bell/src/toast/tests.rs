use super::*;
use crate::Link;

const SEEN: &str = r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings";

fn bell(title: &str, away: i64) -> Bell {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as i64;
    let link = Link { book: r"C:\a & b".into(), page: "Seite.md".into(), ..Link::default() };
    Bell { at: now + away, title: title.into(), note: "<Heute> & \"morgen\"".into(), link, snooze: true }
}

#[test]
fn draws_a_face() {
    let page = XmlDocument::new().unwrap();
    page.LoadXml(&HSTRING::from(face(&bell("a < b & c\n", 9)))).unwrap();
    assert!(page.GetXml().unwrap().to_string_lossy().contains("a &lt; b &amp; c "));
    assert_ne!(bell("a", 1).tag(), bell("b", 1).tag());
}

#[test]
#[ignore = "talks to the notification service of Windows"]
fn plans_and_forgets() {
    let id = format!("VibeNote.Test{}", std::process::id());
    let folder = tempfile::tempdir().unwrap();
    let home = Home { id: &id, folder: folder.path(), exe: None };
    assert_eq!(sync(&home, "a", &[]).unwrap(), 0);
    assert!(!is_known(&id));
    let (one, two, old) = (bell("eins", 86_400), bell("zwei", 90_000), bell("alt", -600));
    assert_eq!(sync(&home, "a", &[one.clone(), two.clone(), old]).unwrap(), 2);
    assert_eq!(sync(&home, "b", std::slice::from_ref(&one)).unwrap(), 1);
    assert_eq!(sync(&home, "a", &[two]).unwrap(), 1);
    let notifier = ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(&id)).unwrap();
    assert_eq!((planned(&notifier, "a").unwrap().len(), planned(&notifier, "b").unwrap().len()), (1, 1));
    sync(&home, "a", &[]).unwrap();
    sync(&home, "b", &[]).unwrap();
    assert_eq!(notifier.GetScheduledToastNotifications().unwrap().Size().unwrap(), 0);
    let quiet = toast(&Bell { snooze: false, ..bell("leise", 4) }, "a").unwrap();
    quiet.SetSuppressPopup(true).unwrap();
    notifier.AddToSchedule(&quiet).unwrap();
    std::thread::sleep(std::time::Duration::from_secs(9));
    let history = ToastNotificationManager::History().unwrap();
    let there = history.GetHistoryWithId(&HSTRING::from(&id)).unwrap().Size().unwrap();
    history.ClearWithId(&HSTRING::from(&id)).unwrap();
    forget(&id).unwrap();
    let _ = CURRENT_USER.remove_tree(format!(r"{SEEN}\{id}"));
    assert_eq!(there, 1);
}
