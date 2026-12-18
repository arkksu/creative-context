use super::*;
pub const NAMES: [&str; 9] = [
    "Fast Place",
    "Bulldozer",
    "Replace Mode",
    "Angel Placement",
    "Force Place",
    "Tinker",
    "No Updates",
    "Infinite Reach",
    "No Clip",
];
const ORDER: [usize; 9] = [8, 3, 0, 7, 5, 6, 4, 2, 1];
const ICONS: [&str; 9] = [
    "piston",
    "netherite_pickaxe",
    "sticky_piston",
    "feather",
    "stone",
    "copper_axe",
    "powder_snow_bucket",
    "spyglass",
    "phantom_membrane",
];
const MODES: [&str; 3] = ["survival", "spectator", "adventure"];
pub fn command(i: usize) -> String {
    format!("/gamemode {}", MODES[i])
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    Toggle(usize),
    Mode(usize),
    Slot(u8),
    Reset,
}
pub fn hit([x, y]: [f32; 2], [mx, my]: [f32; 2]) -> Option<Hit> {
    let (a, b) = (mx - x, my - y);
    if (0.0..19.).contains(&a) && (0.0..195.).contains(&b) && b % 22. < 19. {
        return Some(Hit::Toggle(ORDER[(b / 22.) as usize]));
    }
    if (218.0..237.).contains(&a) && (148.0..167.).contains(&b) {
        return Some(Hit::Reset);
    }
    let dx = a - 28.;
    if !(0.0..180.).contains(&dx) {
        return None;
    }
    if (45.0..64.).contains(&b) && dx % 60. < 59. {
        return Some(Hit::Mode((dx / 60.) as usize));
    }
    (147.0..167.)
        .contains(&b)
        .then_some(Hit::Slot(dx as u8 / 20))
}

pub fn selected(host: &dyn ClientHost) -> Option<u8> {
    host.local_player()?.selected_slot(host).map(|i| i as u8)
}

pub fn draw(host: &dyn ClientHost, e: &mut GuiRenderPostEvent<'_>, s: &mut State) {
    let d = &mut e.batch;
    let [w, h] = d.size();
    let x = (w / 2. - 118.).floor().max(0.);
    let y = (h / 2. - 98.).floor().max(0.);
    s.origin = Some([x, y]);
    let cursor = host.cursor();
    let hover = hit([x, y], cursor);
    let mut tip = String::new();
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
        tile!(
            x,
            t,
            19.,
            if s.enabled[i] { 0xff238957 } else { 0xff878585 },
            over
        );
        if i == 7 {
            d.text("∞", [x + 5., t + 5.], 0xffffffff, true);
        } else if let Some(key) =
            host.item_key(&Identifier::parse(&format!("minecraft:{}", ICONS[i])).unwrap())
        {
            d.item(key, [x + 2., t + 2.], 15.);
        }
        if !available(i) {
            d.fill([x + 1., t + 1., 17., 17.], 0x99000000);
        }
        if over {
            tip = format!(
                "{}  {}",
                NAMES[i],
                if !available(i) {
                    "Unavailable"
                } else if i == 7 {
                    "128 blocks · OP"
                } else if i >= 2 {
                    "Requires /setblock"
                } else if s.enabled[i] {
                    "ON"
                } else {
                    "OFF"
                }
            );
        }
    }
    for (i, name) in ["Survival", "Spectator", "Adventure"].iter().enumerate() {
        let l = x + 28. + 60. * i as f32;
        let over = hover == Some(Hit::Mode(i));
        tile!(l, y + 45., 59., 0xff565656, over);
        let width = d.text_width(name);
        d.text(name, [l + (59. - width) / 2., y + 50.], 0xffffffff, true);
        if over {
            tip = command(i);
        }
    }
    // The published SDK returns non-empty stacks in order, without slot indices.
    // Keep this preview separate from the numbered, interactive hotbar.
    let inv = host
        .local_player()
        .and_then(|p| p.inventory(host))
        .unwrap_or_default();
    let selected = selected(host);
    let held = host.local_held_stack(Hand::Main);
    d.fill([x + 27., y + 66., 182., 102.], 0xeb080808);
    d.fill([x + 27., y + 146., 182., 22.], 0xffe6f4d0);
    for j in 0..45 {
        let slot = j % 9;
        let l = x + 28. + (j % 9) as f32 * 20.;
        let t = y + 67. + (j / 9) as f32 * 20.;
        let over = (l..l + 20.).contains(&cursor[0]) && (t..t + 20.).contains(&cursor[1]);
        d.fill(
            [l, t, 20., 20.],
            if j >= 36 && selected == Some(slot as u8) {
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
        let stack = if j < 36 {
            inv.get(j)
        } else if selected == Some(slot as u8) {
            held.as_ref()
        } else {
            None
        };
        if let Some(stack) = stack {
            d.item_stack(stack, [l + 2., t + 2.], 16.);
            if over {
                tip = host.hover_name(stack);
            }
        } else if j >= 36 {
            d.text(&(slot + 1).to_string(), [l + 7., t + 6.], 0xffdddddd, true);
        }
    }
    let l = x + 218.;
    let speed = host
        .local_player()
        .and_then(|p| p.abilities(host))
        .map(|a| a.fly_speed * 2000.);
    if let Some(speed) = speed {
        let pct = format!("{speed:.0}%");
        d.text(
            &pct,
            [l + 9. - d.text_width(&pct) / 2., y + 64.],
            0xffffffff,
            true,
        );
        d.fill([l + 2., y + 77., 15., 64.], 0xff080808);
        d.fill([l + 3., y + 78., 13., 62.], 0xff565656);
        d.fill([l + 5., y + 80., 9., 58.], 0xff212019);
        let fill = (speed * 0.058).clamp(0., 58.);
        d.fill([l + 5., y + 138. - fill, 9., fill], 0xff5653d6);
    }
    let over = hover == Some(Hit::Reset);
    tile!(l, y + 148., 19., 0xffa77e7e, over);
    d.text("X", [l + 7., y + 153.], 0xff271515, false);
    if over {
        tip = "Reset capabilities".into();
    }
    if !tip.is_empty() {
        let width = d.text_width(&tip) + 8.;
        let l = (cursor[0] + 10.).min(w - width).max(0.);
        let t = (cursor[1] - 17.).max(0.);
        d.fill([l, t, width, 15.], 0xff50308c);
        d.fill([l + 1., t + 1., width - 2., 13.], 0xff140f20);
        d.text(&tip, [l + 4., t + 4.], 0xffffffff, true);
    }
}
