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
    if (65.0..84.).contains(&b) && dx % 60. < 59. {
        return Some(Hit::Mode((dx / 60.) as usize));
    }
    if (87.0..167.).contains(&b) {
        let row = (b - 87.) as u8 / 20;
        return Some(Hit::Slot(((row + 1) % 4) * 9 + dx as u8 / 20));
    }
    None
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
        tile!(l, y + 65., 59., 0xff565656, over);
        let width = d.text_width(name);
        d.text(name, [l + (59. - width) / 2., y + 70.], 0xffffffff, true);
        if over {
            tip = command(i);
        }
    }
    let inv = host.local_inventory().unwrap_or_default();
    let selected = host.local_selected_slot();
    d.fill([x + 27., y + 86., 182., 82.], 0xeb080808);
    d.fill([x + 27., y + 146., 182., 22.], 0xffe6f4d0);
    for j in 0..36 {
        let slot = (j + 9) % 36;
        let l = x + 28. + (j % 9) as f32 * 20.;
        let t = y + 87. + (j / 9) as f32 * 20.;
        let over = hover == Some(Hit::Slot(slot as u8));
        d.fill(
            [l, t, 20., 20.],
            if selected == Some(slot as u8) {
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
        if let Some(Some(stack)) = inv.get(slot) {
            d.item_stack(stack, [l + 2., t + 2.], 16.);
            if over {
                tip = host.hover_name(stack);
            }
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
