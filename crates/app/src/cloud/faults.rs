use vibenote_lang::{t, tf};
use vibesync::{Error, Fault, Trouble};
use vibesync_folder::Why;

pub fn told(error: &Error) -> String {
    match error {
        Error::Offline(_) => t("The server cannot be reached.").into(),
        Error::Refused(fault, _) => refused(*fault).into(),
        Error::SignedOut => t("Nobody is signed in.").into(),
        Error::Foreign => t("There is no VibeSync server at this address.").into(),
        Error::Old => t("The server needs a newer version of VibeNote.").into(),
        Error::KeyChanged => t("The key of this person is not the one known so far. Ask them before you share anything.").into(),
        Error::ReadOnly => t("You can only read here.").into(),
        Error::NoSpace => t("This notebook is no longer on the server.").into(),
        Error::Name => t("This name is not allowed.").into(),
        Error::Keys(_) => t("The link, the rescue key or the password is not right.").into(),
        Error::Local(text) => tf("The sync data on this computer cannot be used: {}", &[text]),
    }
}

fn refused(fault: Fault) -> &'static str {
    match fault {
        Fault::Bad => t("Something here is not filled in correctly."),
        Fault::Closed => t("This server takes no new accounts."),
        Fault::Code => t("The code or the link is wrong or has expired."),
        Fault::Epoch | Fault::Server => t("The server has a problem. Try it again in a moment."),
        Fault::Forbidden => t("You are not allowed to do that."),
        Fault::Full => t("The storage on the server is full."),
        Fault::Large => t("This is too large for the server."),
        Fault::LastAdmin => t("Somebody has to stay the admin."),
        Fault::Login => t("The address or the password is wrong."),
        Fault::Mail => t("The server could not send the e-mail."),
        Fault::Missing => t("There is nobody with this address on the server."),
        Fault::Often => t("Too many tries. Wait a few minutes."),
        Fault::State => t("This account is not active yet or is blocked."),
        Fault::Taken => t("This already exists on the server."),
    }
}

pub fn trouble(what: Trouble) -> &'static str {
    match what {
        Trouble::Full => t("The storage on the server is full. Everything is still here, but nothing is sent."),
        Trouble::Large => t("One page is too large to be sent."),
        Trouble::Unreadable => t("A newer version of VibeNote wrote something this one cannot read."),
        Trouble::Keys => t("The server sends keys that do not fit. The sync of this notebook stands still, for safety."),
    }
}

pub fn why(why: Why) -> &'static str {
    match why {
        Why::Full => t("the storage is full"),
        Why::Large => t("the file is too large"),
        Why::Name => t("Windows does not allow this name"),
        Why::Missing => t("it is not completely on the server yet"),
        Why::Refused => t("the file cannot be read or written"),
        Why::Damaged => t("the data on the server is damaged"),
    }
}
