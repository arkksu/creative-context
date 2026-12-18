use super::*;
fn air_target(c: Camera) -> [i32; 3] {
    let (sy, cy) = f64::from(c.yaw).to_radians().sin_cos();
    let (sp, cp) = f64::from(c.pitch).to_radians().sin_cos();
    let [x, y, z] = c.position;
    [x - 3. * sy * cp, y - 3. * sp, z + 3. * cy * cp].map(|v| v.floor() as i32)
}
pub fn placement(host: &dyn ClientHost, on: [bool; 5]) -> Option<Action> {
    let held = host.local_held_stack(Hand::Main)?;
    host.item_block(held.item())?;
    let (p, replace) = match host.crosshair_target() {
        Some(CrosshairTarget::Block { pos, hit, .. }) => {
            let mut p = [pos.x, pos.y, pos.z];
            if on[2] {
                (p, true)
            } else if on[4] {
                for (n, d) in p.iter_mut().zip(hit.face) {
                    *n += d;
                }
                (p, false)
            } else {
                return None;
            }
        }
        None if on[3] => (air_target(host.camera()?), false),
        _ => return None,
    };
    Some((p, replace, held.item().id(host).to_string()))
}
pub fn suppress(
    mut v: ClickInput,
    blocked: &mut [bool; 2],
    requested: Option<bool>,
) -> Option<ClickInput> {
    let original = v;
    if !v.use_down {
        blocked[0] = false
    }
    if !v.attack_down {
        blocked[1] = false
    }
    if let Some(attack) = requested {
        blocked[attack as usize] = true
    }
    if blocked[0] {
        v.use_clicks = 0;
        v.use_down = false;
    }
    if blocked[1] {
        v.attack_clicks = 0;
        v.attack_down = false;
    }
    (v != original).then_some(v)
}
#[test]
fn placement_consumes_press_and_hold_only_until_release() {
    let mut blocked = [false; 2];
    let mut v = ClickInput {
        use_down: true,
        use_clicks: 1,
        ..Default::default()
    };
    assert_eq!(
        suppress(v, &mut blocked, Some(false)),
        Some(ClickInput::default())
    );
    v.use_clicks = 0;
    assert_eq!(suppress(v, &mut blocked, None), Some(ClickInput::default()));
    suppress(ClickInput::default(), &mut blocked, None);
    assert_eq!(suppress(v, &mut blocked, None), None);
}
