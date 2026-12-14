use std::time::{Duration, Instant};

use dossier_native::gallery;
use dossier_native::lang::Lang;
use dossier_native::main_screen::Message;
use iced_test::core::renderer::Headless;
use iced_test::core::{mouse, renderer, theme::Base};
use iced_test::runtime::user_interface::{Cache, UserInterface};

fn median(mut samples: Vec<Duration>) -> Duration {
    samples.sort();
    samples[samples.len() / 2]
}

fn ms(took: Duration) -> String {
    format!("{:>7.2}", took.as_secs_f64() * 1000.0)
}

fn main() {
    let rounds: usize = std::env::args().nth(1).and_then(|asked| asked.parse().ok()).unwrap_or(30).max(1);
    let (width, height) = std::env::args()
        .nth(2)
        .and_then(|asked| asked.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))))
        .unwrap_or((1440.0, 900.0));
    let size = iced::Size::new(width, height);
    {
        let mut fonts = iced::advanced::graphics::text::font_system().write().expect("the font system");
        for bytes in dossier_native::theme::FONTS {
            fonts.load_font(std::borrow::Cow::Borrowed(bytes));
        }
    }
    let settings = dossier_native::settings();
    let mut paint = iced_test::futures::futures::executor::block_on(<iced_test::renderer::Renderer as Headless>::new(settings.default_font, settings.default_text_size, Some("wgpu")))
        .expect("a headless renderer");
    let theme = dossier_native::theme::theme();
    let style = renderer::Style { text_color: theme.base().text_color };
    let backdrop = dossier_native::ui::backdrop_handle();

    let mut rows = Vec::new();
    let community = std::env::args().nth(3).as_deref() == Some("community");
    let titles = std::env::args().nth(3).as_deref() == Some("titles");
    let profile = titles || std::env::args().nth(3).as_deref() == Some("profile");
    let csv = profile && std::env::args().nth(4).as_deref() == Some("--csv");
    if csv {
        println!("frame,phase,tick_us,view_us,layout_us,draw_us,cpu_us,screenshot_us");
    }
    let mut transitions = [Vec::new(), Vec::new()];
    for (name, mut main) in gallery::main_states(Lang::Ru) {
        if profile && name != if titles { "main-community-titles" } else { "main-community-person" } {
            continue;
        }
        if community && !matches!(name.as_str(), "main-community-feed" | "main-community-person" | "main-community-profile-cover") {
            continue;
        }
        let (mut tick, mut view, mut layout, mut draw, mut open, mut present) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let start = main.now;
        let mut cache = Cache::default();
        for round in 0..=rounds + 2 {
            if profile && round >= 3 && (round - 3) % 15 == 0 {
                if titles && (round - 3) % 30 == 0 {
                    use dossier_native::community_screen::{Message as C, Reading};
                    let _ = main.update(Message::Community(C::Read(Reading::Title { code: "registered".into(), who: None })));
                    main.read_fade = iced::Animation::new(true);
                    let _ = main.update(Message::Community(C::Person(Some(1))));
                    main.now = start + Duration::from_millis(16 * round as u64);
                }
                gallery::profile_transition(&mut main, (round - 3) % 30 == 0);
            }
            let took = Instant::now();
            let _ = main.update(Message::Tick(start + Duration::from_millis(16 * (round as u64 + 1))));
            if community && name == "main-community-feed" {
                let offset = 120.0 + (round % 25) as f32 * 4.0;
                let _ = main.update(Message::Community(dossier_native::community_screen::Message::FeedScrolled(offset)));
            }
            let ticked = took.elapsed();
            let took = Instant::now();
            let element = gallery::main_frame(&main, &backdrop);
            let viewed = took.elapsed();
            let took = Instant::now();
            let mut ui = UserInterface::build(element, size, cache, &mut paint);
            let laid = took.elapsed();
            let took = Instant::now();
            ui.draw(&mut paint, &theme, &style, mouse::Cursor::Unavailable);
            let drawn = took.elapsed();
            let took = Instant::now();
            let _ = Headless::screenshot(&mut paint, iced::Size::new((width * 2.0) as u32, (height * 2.0) as u32), 2.0, iced::Color::BLACK);
            let presented = took.elapsed();
            cache = ui.into_cache();
            if profile {
                if round > 2 {
                    let index = (round - 3) / 15 % 2;
                    let phase = ["open", "close"][index];
                    let cpu = ticked + viewed + laid + drawn;
                    transitions[index].push(cpu);
                    if csv {
                        println!("{},{phase},{},{},{},{},{},{}", round - 2, ticked.as_micros(),
                            viewed.as_micros(), laid.as_micros(), drawn.as_micros(),
                            cpu.as_micros(), presented.as_micros());
                    } else {
                        println!("{phase} {} {}", ms(cpu), ms(presented));
                    }
                }
                continue;
            }
            let element = gallery::main_frame(&main, &backdrop);
            let took = Instant::now();
            let mut fresh = UserInterface::build(element, size, Cache::default(), &mut paint);
            fresh.draw(&mut paint, &theme, &style, mouse::Cursor::Unavailable);
            let opened = took.elapsed();
            drop(fresh);
            if round > 2 {
                open.push(opened);
                present.push(presented);
                tick.push(ticked);
                view.push(viewed);
                layout.push(laid);
                draw.push(drawn);
            }
        }
        if profile {
            // Screenshot readback synchronizes with the GPU. Keep it out of UI time.
            for (phase, mut times) in ["open", "close"].into_iter().zip(transitions) {
                if times.is_empty() { continue; }
                times.sort_unstable();
                let n = times.len();
                let over = times.iter().filter(|t| t.as_secs_f64() > 1.0 / 60.0).count();
                eprintln!("{phase} UI CPU ms: median {} p95 {} max {} over 16.67 ms {over}/{n}",
                    ms(times[n / 2]), ms(times[(n * 95).div_ceil(100) - 1]), ms(times[n - 1]));
            }
            return;
        }
        rows.push((name, median(tick), median(view), median(layout), median(draw), median(open), median(present)));
    }
    rows.sort_by(|a, b| b.6.cmp(&a.6));
    println!("{:<30} {:>7} {:>7} {:>7} {:>7} {:>7} {:>7} {:>8}   ms, median of {rounds}, {width}x{height} at 2x", "screen", "tick", "view", "layout", "draw", "frame", "open", "shot");
    for (name, tick, view, layout, draw, open, present) in rows {
        println!("{name:<30} {} {} {} {} {} {} {}", ms(tick), ms(view), ms(layout), ms(draw), ms(tick + view + layout + draw), ms(open), ms(present));
    }
}
