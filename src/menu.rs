use super::*;
const NAMES: [&str; 8] = [
    "Fast Place",
    "Bulldozer",
    "Replace (break + place)",
    "Angel Placement",
    "Force Place (air only)",
    "No Updates",
    "Infinite Reach",
    "No Clip",
];
const ORDER: [usize; 8] = [7, 3, 0, 6, 5, 4, 2, 1];
const ICONS: [&str; 8] = [
    "piston",
    "netherite_pickaxe",
    "sticky_piston",
    "feather",
    "stone",
    "powder_snow_bucket",
    "spyglass",
    "phantom_membrane",
];
const MODES: [&str; 4] = ["creative", "survival", "spectator", "adventure"];
pub fn command(i: usize) -> String {
    format!("/gamemode {}", MODES[i])
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    Toggle(usize),
    Mode(usize),
    Slot(u8),
    Speed(u16),
    Step(i16),
    Clear,
}
pub fn percent(y: f32) -> u16 {
    (10. + 989. * ((156. - y) / 90.).clamp(0., 1.)).round() as u16
}
pub fn step(delta: i16) {
    SPEED.store(
        (SPEED.load(Relaxed) as i16 + delta).clamp(10, 999) as u16,
        Relaxed,
    );
}
pub fn hit([x, y]: [f32; 2], [mx, my]: [f32; 2]) -> Option<Hit> {
    let (a, b) = (mx - x, my - y);
    if (0.0..19.).contains(&a) && (0.0..176.).contains(&b) && b % 22. < 19. {
        return Some(Hit::Toggle(ORDER[(b / 22.) as usize]));
    }
    if (218.0..237.).contains(&a) {
        return match b {
            47.0..66.0 => Some(Hit::Step(10)),
            66.0..156.0 => Some(Hit::Speed(percent(b))),
            156.0..175.0 => Some(Hit::Step(-10)),
            183.0..203.0 => Some(Hit::Clear),
            _ => None,
        };
    }
    let dx = a - 28.;
    if !(0.0..180.).contains(&dx) {
        return None;
    }
    if (0.0..19.).contains(&b) && dx % 60. < 59. {
        return Some(Hit::Mode((dx / 60.) as usize));
    }
    if (23.0..203.).contains(&b) {
        return Some(Hit::Slot(((b - 23.) as u8 / 20) * 9 + dx as u8 / 20));
    }
    None
}
pub fn modes(host: &dyn ClientHost) -> Vec<usize> {
    let mode = host.local_player().and_then(|p| p.game_mode(host));
    [
        GameMode::Creative,
        GameMode::Survival,
        GameMode::Spectator,
        GameMode::Adventure,
    ]
    .into_iter()
    .enumerate()
    .filter_map(|(i, m)| (Some(m) != mode).then_some(i))
    .collect()
}
pub fn draw(host: &dyn ClientHost, e: &mut GuiRenderPostEvent<'_>, s: &mut State) {
    let d = &mut e.batch;
    let [w, h] = d.size();
    let [left, top] = s.anchor.take().unwrap_or([(w / 2.).floor() - 91., h - 22.]);
    let x = left - 27.;
    let y = top - 182.;
    s.origin = Some([x, y]);
    let cursor = host.cursor();
    let hover = hit([x, y], cursor);
    let mut tip = String::new();
    let building = creative(host);
    macro_rules! tile {
        ($l:expr,$t:expr,$width:expr,$color:expr,$focus:expr) => {{
            let (l, t, ww) = ($l, $t, $width);
            d.fill(
                [l, t, ww, 19.],
                if $focus { 0xffffffff } else { 0xff0a0909 },
            );
            d.fill([l + 1., t + 1., ww - 2., 17.], $color);
            d.fill([l + 1., t + 1., ww - 2., 1.], 0x62ffffff);
            d.fill([l + 1., t + 2., 1., 15.], 0x35ffffff);
            d.fill([l + 1., t + 17., ww - 2., 1.], 0x80000000);
        }};
    }
    for (row, i) in ORDER.iter().copied().enumerate() {
        let t = y + row as f32 * 22.;
        let over = hover == Some(Hit::Toggle(i));
        let on = building && available(i) && s.enabled[i];
        tile!(x, t, 19., if on { 0xff238957 } else { 0xff878585 }, over);
        if let Some(key) =
            host.item_key(&Identifier::parse(&format!("minecraft:{}", ICONS[i])).unwrap())
        {
            d.item(key, [x + 2., t + 2.], 15.);
        }
        if !available(i) || !building {
            d.fill([x + 1., t + 1., 17., 17.], 0x99000000);
        }
        if over {
            tip = format!(
                "{}  {}",
                NAMES[i],
                if !available(i) {
                    "Unavailable"
                } else if !building {
                    "Creative only"
                } else if on {
                    "ON"
                } else {
                    "OFF"
                }
            );
        }
    }
    for (i, mode) in modes(host).into_iter().enumerate() {
        let name = ["Creative", "Survival", "Spectator", "Adventure"][mode];
        let l = x + 28. + 60. * i as f32;
        let over = hover == Some(Hit::Mode(i));
        tile!(l, y, 59., 0xff565656, over);
        d.text(
            name,
            [l + (59. - d.text_width(name)) / 2., y + 5.],
            0xffffffff,
            true,
        );
        if over {
            tip = command(mode);
        }
    }
    let bank = BANK.lock().unwrap();
    let selected = host.local_player().and_then(|p| p.selected_slot(host));
    d.fill([x + 27., y + 22., 182., 182.], 0xff080808);
    d.fill([x + 27., y + 182., 182., 22.], 0xffe6f4d0);
    let mut dragged = None;
    for j in 0..81 {
        let l = x + 28. + (j % 9) as f32 * 20.;
        let t = y + 23. + (j / 9) as f32 * 20.;
        let over = hover == Some(Hit::Slot(j as u8));
        let index = bank.index(j);
        d.fill(
            [l, t, 20., 20.],
            if j >= 72 && selected == Some(j % 9) {
                0xffffffff
            } else {
                0xff787878
            },
        );
        d.fill([l + 1., t + 1., 18., 18.], 0xff383838);
        d.fill(
            [l + 2., t + 2., 16., 16.],
            if over { 0xff777777 } else { 0xff212019 },
        );
        if over {
            tip = if building {
                format!("Hotbar {}", index / 9 + 1)
            } else {
                "Creative only".into()
            };
        }
        if let Some(Some((name, count))) = bank.icons.get(index % 81)
            && let Ok(id) = Identifier::parse(name)
            && let Some(key) = host.item_key(&id)
        {
            d.item(key, [l + 2., t + 2.], 16.);
            if *count > 1 {
                let label = count.to_string();
                d.text(
                    &label,
                    [l + 19. - d.text_width(&label), t + 10.],
                    0xffffffff,
                    true,
                );
            }
            if over {
                tip = format!(
                    "#{}  {}",
                    index / 9 + 1,
                    name.trim_start_matches("minecraft:")
                );
            }
            if s.dragging == Some(j) {
                dragged = Some(key);
            }
        }
    }
    if !building {
        d.fill([x + 27., y + 22., 182., 182.], 0xbb121212);
        d.text("Creative only", [x + 84., y + 108.], 0xffffffff, true);
    }
    if bank.error {
        tip = "Hotbar save failed".into();
    }
    let number = format!("#{}", bank.active + 1);
    d.text(
        &number,
        [x + 9. - d.text_width(&number) / 2., y + 189.],
        0xffffffff,
        true,
    );
    let l = x + 218.;
    let speed = SPEED.load(Relaxed);
    let pct = format!("{speed}%");
    d.text(
        &pct,
        [l + 9. - d.text_width(&pct) / 2., y + 35.],
        0xffffffff,
        true,
    );
    d.fill([l + 2., y + 63., 15., 96.], 0xff080808);
    d.fill([l + 3., y + 64., 13., 94.], 0xff565656);
    d.fill([l + 5., y + 66., 9., 90.], 0xff212019);
    let fill = (speed - 10) as f32 * 90. / 989.;
    d.fill([l + 5., y + 156. - fill, 9., fill], 0xff5653d6);
    d.fill([l + 3., y + 155. - fill, 13., 2.], 0xff9ecfff);
    for (top, label, delta) in [(47., "+", 10), (156., "-", -10)] {
        tile!(l, y + top, 19., 0xff656565, hover == Some(Hit::Step(delta)));
        d.text(label, [l + 7., y + top + 5.], 0xffffffff, true);
    }
    if matches!(hover, Some(Hit::Speed(_) | Hit::Step(_))) {
        tip = if building {
            "Flight speed".into()
        } else {
            "Creative only".into()
        };
    }
    let over = hover == Some(Hit::Clear);
    tile!(
        l,
        y + 183.,
        19.,
        if s.confirm { 0xffe56161 } else { 0xffa77e7e },
        over
    );
    d.text("X", [l + 7., y + 188.], 0xff271515, false);
    if over {
        tip = if s.confirm {
            "Click again to clear current row"
        } else {
            "Clear current hotbar"
        }
        .into();
    }
    if let Some(key) = dragged {
        d.item(key, [cursor[0] - 8., cursor[1] - 8.], 16.);
        tip.clear();
    }
    if !tip.is_empty() {
        let width = d.text_width(&tip) + 8.;
        let left = (cursor[0] + 10.).min(w - width).max(0.);
        let top = (cursor[1] - 17.).max(0.);
        d.fill([left, top, width, 15.], 0xff50308c);
        d.fill([left + 1., top + 1., width - 2., 13.], 0xff140f20);
        d.text(&tip, [left + 4., top + 4.], 0xffffffff, true);
    }
}
