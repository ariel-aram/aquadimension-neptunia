//! The app's work without its window, for tests: cli inspect|install|finish|remove|latest|pc|preset GAME [ARCHIVE|N]
use aquadimension_neptunia::*;
use std::path::Path;
fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let last = std::sync::Mutex::new((None, 0));
    let report = |s: Stage, n: u64, all: u64| {
        let (p, mut l) = (n * 10 / all.max(1), last.lock().unwrap());
        if *l != (Some(s), p) {
            *l = (Some(s), p);
            println!("{s:?} {}%", p * 10);
        }
    };
    let cancel = std::sync::atomic::AtomicBool::new(false);
    let job = Job { report: &report, cancel: &cancel };
    if a[0] == "latest" {
        println!("{:#?}", release::all()?);
        return Ok(());
    }
    if a[0] == "download" {
        println!("{:?}", release::download(&release::all()?[0], &job)?);
        return Ok(());
    }
    if a[0] == "pc" {
        println!("{:?} {:?}", system::pc(), game::find());
        return Ok(());
    }
    let g = game::inspect(Path::new(&a[1])).expect("no game there");
    match a[0].as_str() {
        "inspect" => {
            println!("{g:#?}");
            let s = settings::Settings::load(&g.root);
            println!("preset {:?}", s.preset());
            for o in settings::OPTIONS {
                println!("{:28} known={} {:?}", o.name, s.knows(o), s.choice(o).map(|i| o.choices[i].label));
            }
        }
        "install" => install::install(&g, Path::new(&a[2]), &job)?,
        "finish" => install::finish(&g, &job)?,
        "remove" => println!("left: {:?}", install::remove(&g, &job)?),
        "preset" => {
            let mut s = settings::Settings::load(&g.root);
            s.apply(a[2].parse()?);
            s.save()?;
        }
        "reset" => {
            let mut s = settings::Settings::load(&g.root);
            s.reset();
            s.save()?;
        }
        "music" => {
            for (i, t) in music::TRACKS.iter().enumerate() {
                match music::samples(&g.root, i, 9999) {
                    Ok(p) => {
                        println!("{} {:.2} s listed {:.2}", t.title, p.len() as f32 / 96000., t.seconds());
                        if let Some(dir) = a.get(2) {
                            std::fs::write(format!("{dir}/{i}.raw"), p.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>())?;
                        }
                    }
                    Err(e) => println!("{}: {e}", t.title),
                }
            }
        }
        "play" => {
            let p = music::Player::start(&g.root, a[2].parse()?, 15, false)?;
            for i in 0..40 {
                std::thread::sleep(std::time::Duration::from_millis(100));
                if i == 20 {
                    p.seek(0.5)
                }
                if i == 30 {
                    p.pause(true)
                }
                if i % 5 == 4 {
                    println!("{:.2}/{:.0} paused {} {:?}", p.seconds(), p.length(), p.paused(), p.levels().map(|x| (x * 9.) as u8));
                }
            }
        }
        "saves" => println!("{:?}", g.saves_checked()),
        "slots" => {
            for s in saves::slots(&game::saves_dir().expect("no saves")) {
                println!("{} good={} mod={} ch{} | {} | {} | {:?}", s.name, s.good, s.of_the_mod, s.events.chapter(), s.chapter, s.about, s.events.list());
            }
        }
        "check" => println!("{}", diagnose::report(&diagnose::run(Some(&g)))),
        "verify" => println!("{:#?}", verify::verify(&g.root, &job)?),
        "repair" => {
            let bad = verify::verify(&g.root, &job)?;
            println!("put right: {}", verify::repair(&g, &bad, Path::new(&a[2]), &job)?);
        }
        "now" => println!("{:?}", story::now(&g.root).map(|n| discord::detailed(&n))),
        "logs" => println!("{}", aquadimension_neptunia::logs::gather(&g)?.display()),
        _ => panic!("?"),
    }
    Ok(())
}
