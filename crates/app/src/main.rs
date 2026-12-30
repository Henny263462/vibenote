#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod bells;
mod board;
mod book;
mod bring;
mod calls;
mod canvas;
mod chart;
mod cloud;
mod commands;
mod deck;
mod diagram;
#[cfg(feature = "drive")]
mod drive;
mod formula;
mod older;
mod papers;
mod pdf;
mod pictures;
mod pocket;
mod pointer;
mod print;
mod renew;
mod saved;
mod sheet;
mod speller;
mod strips;
mod theme;
mod tones;
mod ui;
mod vector;

use book::{Book, book};
use gpui::{App, AppContext, Bounds, KeyBinding, NoAction, TitlebarOptions, WindowBounds, WindowOptions, point, px, size};
use gpui_component::Root;
use ui::window::Main;

fn main() {
    let folder = std::env::args_os().nth(1).map(std::path::PathBuf::from).filter(|path| path.is_dir());
    let link = std::env::args().nth(1).and_then(|text| vibenote_bell::Link::read(&text));
    if link.as_ref().is_some_and(calls::forward) {
        return;
    }
    gpui_platform::application().with_assets(assets::Assets).run(move |cx: &mut App| {
        gpui_component::init(cx);
        cx.bind_keys(["tab", "shift-tab"].map(|key| KeyBinding::new(key, NoAction {}, Some("Board"))));
        assets::load_fonts(cx);
        Book::install(cx);
        renew::Renew::install(cx);
        speller::Speller::install(cx);
        deck::install(cx);
        bells::Bells::install(cx);
        cloud::Cloud::install(cx);
        if let Some(folder) = folder {
            book(cx).update(cx, |book, cx| book.open(&folder, cx));
        }
        if let Some(link) = link {
            book(cx).update(cx, |book, cx| book.call(link, cx));
        }
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                book(cx).read(cx).saved.store();
                cloud::cloud(cx).read(cx).shut();
                cx.quit();
            }
        })
        .detach();
        open(cx);
    });
}

fn open(cx: &mut App) {
    let saved = book(cx).read(cx).saved.clone();
    let hidden = std::env::var_os("VIBENOTE_DRIVE").is_some();
    let middle = Bounds::centered(None, size(px(1280.), px(820.)), cx);
    let old = saved.place.map(|[x, y, wide, high]| Bounds::new(point(px(x), px(y)), size(px(wide), px(high))));
    let bounds = old.filter(|old| cx.displays().iter().any(|display| display.bounds().contains(&old.center()))).unwrap_or(middle);
    let options = WindowOptions {
        window_bounds: Some(if saved.full { WindowBounds::Maximized(bounds) } else { WindowBounds::Windowed(bounds) }),
        window_min_size: Some(size(px(760.), px(480.))),
        titlebar: Some(TitlebarOptions { title: Some("VibeNote".into()), appears_transparent: true, traffic_light_position: None }),
        show: !hidden,
        focus: !hidden,
        ..Default::default()
    };
    let opened = cx.open_window(options, move |window, cx| {
        theme::apply(window, cx);
        pointer::install(window, cx);
        calls::install(window, cx);
        let main = cx.new(|cx| Main::new(window, cx));
        let closing = main.clone();
        window.on_window_should_close(cx, move |window, cx| {
            closing.update(cx, |main, cx| {
                main.leave_all(window, cx);
                main.shut_desk(cx);
            });
            true
        });
        #[cfg(feature = "drive")]
        drive::start(window.window_handle(), main.clone(), cx);
        cx.new(|cx| Root::new(main, window, cx))
    });
    cx.spawn(async move |_| {
        if let Err(error) = opened.await {
            eprintln!("{error:#}");
        }
    })
    .detach();
}
