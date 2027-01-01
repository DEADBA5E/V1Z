//! The renderer's controls as the tracker's drawer shows them: every switch,
//! level and choice the web admin has, read from and written to the same hub
//! state, so the two always agree.

use crate::show::{Lane, Show};
use hud::protocol::{ArtEffect, HudMode, LightsStatus};
use tracker::{Control, Setting};

const EFFECTS: [(&str, ArtEffect); 6] = [
    ("none", ArtEffect::None),
    ("vinyl", ArtEffect::Vinyl),
    ("vhs", ArtEffect::Vhs),
    ("bounce", ArtEffect::Bounce),
    ("pixel", ArtEffect::Pixel),
    ("ascii", ArtEffect::Ascii),
];

fn mode_name(m: HudMode) -> &'static str {
    match m {
        HudMode::Full => "full",
        HudMode::Compact => "compact",
        HudMode::Hidden => "hidden",
    }
}

fn control(key: &str, label: &str, value: Setting) -> Control {
    Control {
        key: key.into(),
        label: label.into(),
        value,
        options: vec![],
    }
}

/// What only Android lets an app do.
const ANDROID_ONLY: [&str; 4] = ["lights.usb", "net.hotspot", "net.tether", "output.again"];

fn on_off(on: bool) -> &'static str {
    if on { "ON" } else { "OFF" }
}

fn cycle_stay(cycling: bool) -> &'static str {
    if cycling { "CYCLE" } else { "STAY" }
}

pub fn list(s: &hud::State, cuts: &[String], blackout: bool, skipped: usize) -> Vec<Control> {
    let effect = EFFECTS
        .iter()
        .find(|(_, e)| *e == s.art_effect)
        .map_or("none", |(n, _)| n);
    let mut palettes = vec![String::new()];
    palettes.extend(s.palettes.iter().map(|p| p.name.clone()));
    let mut cut_names = vec![String::new()];
    cut_names.extend(cuts.iter().cloned());
    let mut list = vec![
        control("v1z.prev", "PREV", Setting::Press),
        control("v1z.random", "RANDOM BOTH", Setting::Press),
        control("v1z.next", "NEXT", Setting::Press),
        control("v1z.blackout", "BLACKOUT", Setting::On(blackout)),
        // the lanes' rows (MIX, SCENES, CUTS): the same for scenes and cuts, each
        // switch named for what the lane is doing now
        control("scene.on", on_off(!blackout), Setting::On(!blackout)),
        control("scene.random", "RANDOM", Setting::Press),
        control(
            "scene.cycle",
            cycle_stay(crate::show::cycling(Lane::Scenes, s.autopilot)),
            Setting::On(crate::show::cycling(Lane::Scenes, s.autopilot)),
        ),
        control("cut.on", on_off(!s.cut.is_empty()), Setting::On(!s.cut.is_empty())),
        control("cut.prev", "PREV", Setting::Press),
        control("cut.random", "RANDOM", Setting::Press),
        control("cut.next", "NEXT", Setting::Press),
        control(
            "cut.cycle",
            cycle_stay(crate::show::cycling(Lane::Cuts, s.autopilot)),
            Setting::On(crate::show::cycling(Lane::Cuts, s.autopilot)),
        ),
        Control {
            options: cut_names,
            ..control("cut", "CUT", Setting::Pick(s.cut.clone()))
        },
        control("art", "ART", Setting::On(s.art)),
        control(
            "mic",
            "MIC",
            Setting::On(crate::mic::status() != crate::mic::Status::Off),
        ),
        Control {
            options: mix::Source::OPTIONS
                .iter()
                .map(|o| (*o).to_string())
                .collect(),
            ..control(
                "audio.source",
                "AUDIO",
                Setting::Pick(crate::source::source().id().to_string()),
            )
        },
        control(
            "lights.lane",
            "LIGHTS LANE",
            Setting::On(crate::lights::lane_on(s)),
        ),
        control(
            "lights",
            crate::lights::label(s),
            Setting::On(s.lights_on),
        ),
        control("lights.strobe", "STROBE", Setting::On(s.lights_strobe)),
        control("lights.usb", "USB", Setting::On(crate::lights::usb_on())),
        control(
            "lights.artnet",
            &crate::lights::artnet_label(),
            Setting::On(crate::lights::artnet()),
        ),
        control(
            "cut.tint",
            "CUT COLOR",
            Setting::On(crate::webcuts::TINT.load(std::sync::atomic::Ordering::Relaxed)),
        ),
        control("art.follow", "COVER", Setting::On(s.art_follow)),
        // AUTOPILOT is the one switch: it folds V1Z's old AUTO timer into the
        // droid's own pilot. There is no separate AUTO control.
        // one pilot: off, playing the output itself, or laying cues ahead
        Control {
            options: crate::copilot::MODES
                .iter()
                .map(|m| m.to_string())
                .collect(),
            ..control(
                "pilot",
                "PILOT",
                Setting::Pick(crate::copilot::mode(s.autopilot).into()),
            )
        },
        control("pilot.forget", "PILOT FORGET", Setting::Press),
        control(
            "skipped.clear",
            &format!("SKIPPED {skipped} · CLEAR"),
            Setting::Press,
        ),
        Control {
            options: droid::qr::Mode::ALL
                .iter()
                .map(|m| m.label().to_owned())
                .collect(),
            ..control(
                "qr",
                "QR",
                Setting::Pick(crate::qr::corner().mode.label().into()),
            )
        },
        control(
            "qr.link",
            &match crate::qr::corner().link.as_str() {
                "" => "LINK".to_owned(),
                link => format!("LINK · {link}"),
            },
            Setting::Text(String::new()),
        ),
        control(
            "qr.title",
            &match crate::qr::corner().title.as_str() {
                "" => "TITLE".to_owned(),
                title => format!("TITLE · {title}"),
            },
            Setting::Text(String::new()),
        ),
        // the code itself, right here: what the corner shows, to scan off the
        // phone in the hand
        match crate::qr::corner().shown(&s.url) {
            Some((url, _)) => crate::hotspot::code("qr.show", url.clone(), &url),
            None => control(
                "qr.show",
                "OFF: no code in the corner",
                Setting::Code {
                    side: 0,
                    dark: Vec::new(),
                },
            ),
        },
        control("hud.id", "ID", Setting::On(s.id)),
        control(
            "hud.title",
            "TITLE",
            Setting::On(crate::huddraw::TITLE.load(std::sync::atomic::Ordering::Relaxed)),
        ),
        Control {
            options: ["full", "compact", "hidden"]
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
            ..control(
                "hud.mode",
                "HUD MODE",
                Setting::Pick(mode_name(s.mode).into()),
            )
        },
        control("hud.opacity", "HUD", Setting::Level(s.hud_opacity)),
        control("viz.opacity", "V1Z", Setting::Level(s.viz_opacity)),
        control("art.opacity", "ART", Setting::Level(s.art_opacity)),
        control("cut.opacity", "CUT", Setting::Level(s.cut_opacity)),
        control("lights.level", "LIGHTS", Setting::Level(s.lights_level)),
        control(
            "lights.address",
            "ADDRESS",
            Setting::Stepper {
                value: crate::lights::address(),
                min: 1,
                max: 512,
                step: 1,
            },
        ),
        control(
            "lights.universe",
            "UNIVERSE",
            Setting::Stepper {
                value: crate::lights::universe(),
                min: 0,
                max: 15,
                step: 1,
            },
        ),
        control("art.warp", "WARP", Setting::Level(s.art_warp)),
        control("art.grade", "GRADE", Setting::Level(s.art_grade)),
        Control {
            options: EFFECTS.iter().map(|(n, _)| (*n).to_string()).collect(),
            ..control("art.effect", "ART MODE", Setting::Pick(effect.into()))
        },
        Control {
            options: palettes,
            ..control(
                "art.palette",
                "PALETTE",
                Setting::Pick(s.art_palette.clone()),
            )
        },
    ];
    // a refusal (or an adapter that came unplugged) can be asked again
    if matches!(s.lights, LightsStatus::Blocked | LightsStatus::Unplugged) {
        list.push(control("lights.ask", "LIGHTS ASK AGAIN", Setting::Press));
    }
    // where the phone is, and its own wifi for the phones that hold the tracker
    list.extend(crate::hotspot::controls());
    // the deadstream sync: whose account it is, the sign-in code (typed in the
    // web tracker, where there is a keyboard), and sign out
    list.push(control(
        "sync.status",
        &crate::sync::status_line(),
        Setting::Code {
            side: 0,
            dark: Vec::new(),
        },
    ));
    list.push(control(
        "sync.claim",
        "SIGN IN CODE",
        Setting::Text(String::new()),
    ));
    if crate::sync::can_ask_deadstream() {
        list.push(control("sync.deadstream", "SIGN IN WITH DEADSTREAM", Setting::Press));
    }
    list.push(control("sync.signout", "SIGN OUT", Setting::Press));
    // the word the type cuts set: picked from the phrases kept, typed where
    // there is a keyboard (a browser), forgotten when it is not the default
    list.push(Control {
        options: crate::words::phrases(),
        ..control("cut.text", "CUT TEXT", Setting::Pick(crate::words::now()))
    });
    list.push(control(
        "cut.text.new",
        "NEW PHRASE",
        Setting::Text(String::new()),
    ));
    if crate::words::now() != droid::words::DEFAULT {
        list.push(control(
            "cut.text.forget",
            "FORGET THIS PHRASE",
            Setting::Press,
        ));
    }
    // the cut transition: how the outgoing cut gives way to the incoming one
    list.push(Control {
        options: tracker::Transition::OPTIONS
            .iter()
            .map(|s| (*s).to_string())
            .collect(),
        ..control(
            "cut.transition",
            "TRANSITION",
            Setting::Pick(crate::transition::kind().as_str().into()),
        )
    });
    list.push(Control {
        options: droid::transition::Length::OPTIONS
            .iter()
            .map(|s| (*s).to_string())
            .collect(),
        ..control(
            "cut.length",
            "LENGTH",
            Setting::Pick(crate::transition::length().as_str().into()),
        )
    });
    // the stream's page: what a picky receiver may need changed
    let cfg = crate::stream::config();
    let watching = crate::stream::watching();
    list.push(control(
        "stream",
        &format!(
            "STREAM · {}",
            match watching {
                0 => "NOBODY WATCHING".to_string(),
                n => format!("{n} WATCHING"),
            }
        ),
        Setting::On(cfg.on),
    ));
    // where a viewer finds it: the wire's address first (the venue's mixer of
    // pictures is on the wire), then the wifi's
    let all = crate::net::interfaces();
    let mut at: Vec<String> = Vec::new();
    for ip in [
        droid::net::wired(&all).and_then(|(_, ip)| ip),
        crate::net::station(),
    ]
    .into_iter()
    .flatten()
    {
        let url = format!("http://{ip}:{}/live/", crate::stream::PORT);
        if !at.contains(&url) {
            at.push(url);
        }
    }
    let mut said = String::new();
    for url in &at {
        said += &format!("WATCH  {url}\n");
    }
    if let Some(url) = at.first() {
        said += &format!("WHEP   {url}whep\n");
        said += "ALSO   /sh0w and /rtc, same address\n";
        if let Some(host) = url
            .strip_prefix("http://")
            .and_then(|u| u.split(':').next())
        {
            said += &format!("4K     https://{host}:{}/webgpu\n", crate::tls::PORT);
        }
    } else {
        said += "WATCH AT: no network\n";
    }
    said += &format!(
        "MEDIA  udp {} (wifi), {} (wire): both at once\n",
        whep::DEFAULT_UDP_PORT,
        whep::DEFAULT_UDP_PORT + 1
    );
    said += "the code is the first address";
    list.push(match at.first() {
        Some(url) => crate::hotspot::code(
            "stream.where",
            said,
            &format!("{url}?controls=false&muted=true&autoplay=true"),
        ),
        None => control(
            "stream.where",
            &said,
            Setting::Code {
                side: 0,
                dark: Vec::new(),
            },
        ),
    });
    for (key, label, options, now) in [
        (
            "stream.codec",
            "CODEC",
            &droid::streamcfg::CODECS[..],
            cfg.codec_pick().to_string(),
        ),
        (
            "stream.size",
            "SIZE",
            &droid::streamcfg::SIZES[..],
            format!("{}P", cfg.height),
        ),
        (
            "stream.fps",
            "RATE",
            &droid::streamcfg::RATES[..],
            format!("{} FPS", cfg.fps),
        ),
        (
            "stream.bitrate",
            "BITRATE",
            &droid::streamcfg::BITRATES[..],
            format!("{} MBPS", cfg.mbps),
        ),
        (
            "stream.keyframe",
            "KEYFRAME EVERY",
            &droid::streamcfg::KEYFRAMES[..],
            format!("{} S", cfg.keyframe),
        ),
        (
            "stream.profile",
            "H.264 PROFILE",
            &droid::streamcfg::PROFILES[..],
            cfg.profile_pick().to_string(),
        ),
    ] {
        list.push(Control {
            options: options.iter().map(|s| (*s).to_string()).collect(),
            ..control(key, label, Setting::Pick(now))
        });
    }
    list.push(control("stream.reset", "BACK TO DEFAULTS", Setting::Press));
    let (link, said) = crate::link::page();
    list.extend(crate::debug::link(&link, &said));
    list.extend(crate::debug::controls(s.decks.len(), &link));
    // the output's page: the display the picture goes to, and its mode
    list.extend(crate::display::controls());
    // the DEVICE deck's own page, opened from its deck: the source (CLOCK or
    // MIC), the tempo, and either the microphone's LISTEN/GAIN or the CLOCK
    // source's generator, curve and drive.
    list.push(Control {
        options: droid::device::Source::OPTIONS
            .iter()
            .map(|s| (*s).to_string())
            .collect(),
        ..control(
            "device.source",
            "DEVICE SOURCE",
            Setting::Pick(crate::mic::source().id().into()),
        )
    });
    // ! A feature Android has refused has no button: nothing it could do.
    // The refusal lasts until the app starts again, when it is asked once more.
    let refused = crate::mic::status() == crate::mic::Status::Blocked;
    if refused {
        list.retain(|c| c.key != "mic");
    }
    if crate::mic::source() == droid::device::Source::Mic {
        if !refused {
            list.push(control(
                "mic.on",
                "LISTEN",
                Setting::On(crate::mic::status() != crate::mic::Status::Off),
            ));
        }
        list.push(control(
            "mic.gain",
            "GAIN",
            Setting::Level(crate::mic::gain()),
        ));
    } else {
        list.push(Control {
            options: droid::device::Generator::OPTIONS
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
            ..control(
                "device.generator",
                "GENERATOR",
                Setting::Pick(crate::mic::generator().id().into()),
            )
        });
        list.push(Control {
            options: droid::device::Curve::OPTIONS
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
            ..control(
                "device.curve",
                "CURVE",
                Setting::Pick(crate::mic::curve().id().into()),
            )
        });
        list.push(control(
            "device.drive",
            "DRIVE",
            Setting::Level(crate::mic::drive()),
        ));
    }
    list.extend([
        control(
            "live.bpm",
            &format!("BPM {:.1}", crate::mic::bpm()),
            Setting::Level((crate::mic::bpm() - 60.0) / 140.0),
        ),
        control("live.slower", "BPM -", Setting::Press),
        control("live.faster", "BPM +", Setting::Press),
        control("live.tap", "TAP", Setting::Press),
    ]);
    list.retain(|c| cfg!(target_os = "android") || !ANDROID_ONLY.contains(&c.key.as_str()));
    list
}

/// Fire a saved look: the scene on air, the cut on air, the cut text and the
/// drawer's settings, by the look's name. `controls` is the drawer's list
/// (the shapes the settings came from), read fresh from the hub state.
pub fn apply_look(show: &mut Show, name: &str, controls: &[Control]) {
    let Some(look) = crate::library::look(name) else {
        show.hub().log(
            "deadsh0w",
            hud::Level::Warn,
            format!("no look named {name:?}"),
        );
        return;
    };
    if !look.scene.name.is_empty() {
        show.act(hud::Action::PresetLoad(look.scene.name.clone()));
    }
    show.hub().load_cut(look.cut.clone());
    if !look.text.is_empty() {
        crate::words::add(&look.text);
    }
    for (key, value) in &look.settings {
        // the display's mode is the room's, never a look's
        if key.starts_with("output.") {
            continue;
        }
        if let Some(control) = controls.iter().find(|c| c.key == *key)
            && let Some(setting) = tracker::manager::setting_for(control, value)
        {
            apply(show, key, setting);
        }
    }
    show.hub()
        .log("deadsh0w", hud::Level::Info, format!("look {name}"));
}

pub fn apply(show: &mut Show, key: &str, value: Setting) {
    if crate::hotspot::apply(key, &value) || crate::display::apply(key, &value) {
        return;
    }
    // these need `&mut show`, so they leave before the hub borrow below
    if key == "lights.ask" {
        return show.act(hud::Action::LightsAccess);
    }
    if key == "skipped.clear" {
        return show.clear_skipped();
    }
    if key == "pilot.forget" {
        return show.forget_pilot();
    }
    // the pilot is one thing in one of three states; the two older switches
    // (the remote's OK key, a saved look) set the same state
    let pilot = match (key, &value) {
        ("pilot", Setting::Pick(mode)) => Some(mode.as_str()),
        ("autopilot", Setting::On(on)) => Some(if *on { "AUTO" } else { "OFF" }),
        ("copilot", Setting::On(on)) => Some(if *on { "CUES" } else { "OFF" }),
        _ => None,
    };
    if let Some(mode) = pilot {
        // AUTO picked by name flies both lanes; a lane's CYCLE or STAY calls
        // this itself, with its own lanes already set
        let neither = !crate::show::cycling(Lane::Scenes, true) && !crate::show::cycling(Lane::Cuts, true);
        if key == "pilot" && mode == "AUTO" && neither {
            show.cycle_all();
        }
        show.set_autopilot(mode == "AUTO");
        crate::copilot::set(mode == "CUES");
        return crate::copilot::keep_mode(mode);
    }
    let hub = show.hub();
    match (key, value) {
        ("art", Setting::On(on)) => hub.update(|s| s.art = on),
        ("mic", Setting::On(on)) => {
            if crate::mic::source() == droid::device::Source::Mic {
                crate::mic::want(on);
            }
        }
        ("mic.on", Setting::On(on)) => {
            if crate::mic::source() == droid::device::Source::Mic {
                crate::mic::want(on);
            }
        }
        ("mic.gain", Setting::Level(v)) => crate::mic::set_gain(v),
        ("device.source", Setting::Pick(name)) => {
            if let Some(source) = droid::device::Source::parse(&name) {
                crate::mic::set_source(source);
            }
        }
        ("device.generator", Setting::Pick(name)) => {
            if let Some(g) = droid::device::Generator::parse(&name) {
                crate::mic::set_generator(g);
            }
        }
        ("device.curve", Setting::Pick(name)) => {
            if let Some(curve) = droid::device::Curve::parse(&name) {
                crate::mic::set_curve(curve);
            }
        }
        ("device.drive", Setting::Level(v)) => crate::mic::set_drive(v),
        ("live.bpm", Setting::Level(v)) => crate::mic::set_bpm(60.0 + v * 140.0),
        ("live.slower", _) => crate::mic::nudge(-0.5),
        ("live.faster", _) => crate::mic::nudge(0.5),
        ("live.tap", _) => crate::mic::tap(),
        ("lights", Setting::On(on)) => hub.update(|s| s.lights_on = on),
        ("lights.lane", Setting::On(on)) => crate::lights::set_lane(on),
        ("lights.usb", Setting::On(on)) => crate::lights::set_usb(on),
        ("lights.address", Setting::Stepper { value, .. }) => crate::lights::set_address(value),
        ("lights.universe", Setting::Stepper { value, .. }) => crate::lights::set_universe(value),
        ("lights.artnet", Setting::On(on)) => crate::lights::set_artnet(on),
        ("lights.strobe", Setting::On(on)) => hub.update(|s| s.lights_strobe = on),
        ("lights.level", Setting::Level(v)) => hub.update(|s| s.lights_level = v),
        ("cut.tint", Setting::On(on)) => {
            crate::webcuts::TINT.store(on, std::sync::atomic::Ordering::Relaxed);
        }
        ("art.follow", Setting::On(on)) => hub.update(|s| s.art_follow = on),
        ("qr", Setting::On(on)) => {
            crate::qr::set_mode(if on {
                droid::qr::Mode::Tracker
            } else {
                droid::qr::Mode::Off
            });
            hub.update(|s| (s.qr, s.id) = (Some(on), s.id && !on))
        }
        ("stream", Setting::On(on)) => crate::stream::set_on(on),
        ("stream.reset", Setting::Press) => crate::stream::reset(),
        (key, Setting::Pick(pick)) if key.starts_with("stream.") => {
            crate::stream::pick(&key["stream.".len()..], &pick)
        }
        ("qr", Setting::Pick(name)) => {
            if let Some(mode) = droid::qr::Mode::named(&name) {
                crate::qr::set_mode(mode);
                let on = mode != droid::qr::Mode::Off;
                hub.update(|s| (s.qr, s.id) = (Some(on), s.id && !on));
            }
        }
        ("qr.link", Setting::Text(typed)) => {
            crate::qr::set_link(&typed);
            if !typed.trim().is_empty() {
                crate::qr::set_mode(droid::qr::Mode::Custom);
                hub.update(|s| s.qr = Some(true));
            }
        }
        ("qr.title", Setting::Text(typed)) => crate::qr::set_title(&typed),
        ("hud.id", Setting::On(on)) => {
            hub.update(|s| (s.id, s.qr) = (on, s.qr.map(|qr| qr && !on)))
        }
        ("hud.title", Setting::On(on)) => {
            crate::huddraw::TITLE.store(on, std::sync::atomic::Ordering::Relaxed);
        }
        ("hud.mode", Setting::Pick(name)) => {
            let mode = match name.as_str() {
                "full" => HudMode::Full,
                "compact" => HudMode::Compact,
                "hidden" => HudMode::Hidden,
                _ => return,
            };
            hub.update(|s| s.mode = mode);
        }
        ("hud.opacity", Setting::Level(v)) => hub.update(|s| s.hud_opacity = v.clamp(0.1, 1.0)),
        ("viz.opacity", Setting::Level(v)) => hub.update(|s| s.viz_opacity = v),
        ("art.opacity", Setting::Level(v)) => hub.update(|s| s.art_opacity = v),
        ("cut.opacity", Setting::Level(v)) => hub.update(|s| s.cut_opacity = v),
        ("art.warp", Setting::Level(v)) => hub.update(|s| s.art_warp = v),
        ("art.grade", Setting::Level(v)) => hub.update(|s| s.art_grade = v),
        ("art.effect", Setting::Pick(name)) => {
            if let Some((_, e)) = EFFECTS.iter().find(|(n, _)| *n == name) {
                hub.update(|s| s.art_effect = *e);
            }
        }
        ("cut.text", Setting::Pick(phrase)) => crate::words::pick(&phrase),
        ("cut.text.new", Setting::Text(typed)) => crate::words::add(&typed),
        ("cut.text.forget", _) => crate::words::forget(),
        ("cut.transition", Setting::Pick(kind)) => crate::transition::pick_kind(&kind),
        ("cut.length", Setting::Pick(length)) => crate::transition::pick_length(&length),
        ("art.palette", Setting::Pick(name)) => hub.update(|s| s.art_palette = name),
        ("audio.source", Setting::Pick(name)) => {
            if let Some(source) = mix::Source::parse(&name) {
                crate::source::set(source);
            }
        }
        (key, value) => hub.log(
            "deadsh0w",
            hud::Level::Warn,
            format!("no control {key:?} takes {value:?}"),
        ),
    }
}
