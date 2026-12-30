use crate::book::book;
use crate::cloud::cloud;
use gpui::App;
use std::path::PathBuf;
use vibesync::{Role, SignUp};

fn role(name: &str) -> Role {
    if name == "viewer" { Role::Viewer } else { Role::Editor }
}

pub fn share(parts: Vec<String>, cx: &mut App) {
    let part = move |at: usize| parts.get(at).cloned().unwrap_or_default();
    let shelf = cloud(cx);
    let sync = shelf.read(cx).sync.clone().expect("sync");
    let root = book(cx).read(cx).vault.as_ref().map(|vault| vault.root.clone()).unwrap_or_default();
    let here = shelf.read(cx).here(cx).unwrap_or_default();
    let named = |name: &str| sync.spaces().into_iter().find(|place| place.name == name).expect("space").id;
    match part(0).as_str() {
        "on" => shelf.update(cx, |cloud, cx| cloud.turn_on(root, cx)).detach(),
        "off" => shelf.update(cx, |cloud, cx| cloud.turn_off(&root, cx)),
        "load" => {
            let (space, home) = (named(&part(1)), PathBuf::from(part(2)));
            let root = shelf.update(cx, |cloud, cx| cloud.load(&space, &home, cx)).expect("load");
            book(cx).update(cx, |book, cx| book.open(&root, cx));
        }
        "say" => println!("{} {:?}", part(1), shelf.read(cx).health(&root, cx)),
        _ => cx
            .background_executor()
            .spawn(async move {
                let done = match part(0).as_str() {
                    "up" => {
                        let new = SignUp { server: part(1), name: part(2), email: part(3), password: part(4), lang: "de".into(), code: part(5) };
                        sync.sign_up(new).await.map(|joined| format!("{:?}", joined.state))
                    }
                    "in" => sync.sign_in(&part(1), &part(2), &part(3)).await.map(|me| me.name),
                    "accept" => sync.accept_space(&named_in(&sync, &part(1))).await.map(|()| "accepted".into()),
                    "invite" => match sync.find_person(&part(1)).await {
                        Ok(person) => sync.add_member(&here, &person, role(&part(2))).await.map(|()| "invited".into()),
                        Err(error) => Err(error),
                    },
                    "link" => sync.share_link(&here, role(&part(1)), 5, 7).await.inspect(|link| std::fs::write(part(2), link).expect("link")),
                    "join" => sync.join(&std::fs::read_to_string(part(1)).expect("link")).await,
                    other => panic!("{other}"),
                };
                println!("{}: {done:?}", part(0));
            })
            .detach(),
    }
}

fn named_in(sync: &vibesync::Sync, name: &str) -> String {
    sync.spaces().into_iter().find(|place| place.name == name).expect("space").id
}
