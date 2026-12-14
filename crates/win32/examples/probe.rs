//! Manual checks against the live desktop. `cargo run -p win32 --example probe -- <cmd>`:
//! `fg`, `running`, `apps`, `files <query>`, `clip` (round-trips the clipboard and restores it),
//! `snap` (opens a throwaway Notepad, snaps it, prints rects, closes it).

use std::time::{Duration, Instant};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("fg") => println!("{}", serde_json::to_string(&win32::foreground()).unwrap_or_default()),
        Some("running") => {
            for a in win32::running_apps() {
                println!("{:<24} {:<40} {}", a.exe, a.app, a.title);
            }
        }
        Some("apps") => {
            let t = Instant::now();
            let apps = win32::index_apps().expect("index");
            println!("{} apps in {:?}", apps.len(), t.elapsed());
            for a in &apps {
                println!("{} | {} | {:?} | icon={}", a.name, a.id, a.path, a.icon.is_some());
            }
        }
        Some("files") => {
            let t = Instant::now();
            let idx = win32::FileIndex::build();
            println!("{} entries in {:?}", idx.len(), t.elapsed());
            let q = args.get(1).map(String::as_str).unwrap_or("read");
            for h in idx.search(q, None).expect("search") {
                println!("{} | dir={} size={:?} icon={}", h.path, h.dir, h.size, h.icon.is_some());
            }
        }
        Some("clip") => clip(),
        Some("snap") => snap(),
        _ => eprintln!("usage: probe fg|running|apps|files <q>|clip|snap"),
    }
}

fn clip() {
    let saved = win32::read_text();
    let (tx, rx) = std::sync::mpsc::channel();
    let watcher = win32::ClipboardWatcher::start(move |c| {
        let _ = tx.send(c);
    })
    .expect("watcher");
    // Our own copy() must not be reported (it sets lastText).
    win32::copy("probe: own copy").expect("copy");
    for i in 0..5 {
        println!("read {i}: {:?}", win32::read_text());
        std::thread::sleep(Duration::from_millis(200));
    }
    assert_eq!(win32::read_text().as_deref(), Some("probe: own copy"));
    // copy_html is reported, as notes:copy was in Electron.
    win32::copy_html("probe: html", "<b>probe</b>").expect("copy_html");
    let got = rx.recv_timeout(Duration::from_secs(2));
    println!("after copy + copy_html, watcher saw: {got:?}");
    assert!(rx.try_recv().is_err(), "own copy() must not be reported");
    watcher.stop();
    if let Some(s) = saved {
        let _ = win32::copy(&s);
    }
    println!("clipboard restored");
}

fn snap() {
    let mut child = std::process::Command::new("notepad.exe").spawn().expect("notepad");
    std::thread::sleep(Duration::from_millis(1500));
    let Some(fg) = win32::foreground() else { return };
    println!("target {fg:?}");
    if fg.exe != "notepad" {
        println!("Notepad did not come to the front; not snapping some other window");
        let _ = child.kill();
        return;
    }
    for l in [win32::Layout::LeftHalf, win32::Layout::BottomRight, win32::Layout::Center, win32::Layout::AlmostMaximize] {
        let r = win32::snap(fg.hwnd, l);
        std::thread::sleep(Duration::from_millis(300));
        println!("{} -> {}", l.id(), r.as_str());
    }
    println!("close_app(notepad) asked {} window(s)", win32::close_app("notepad").unwrap_or(0));
    let _ = child.wait();
}
