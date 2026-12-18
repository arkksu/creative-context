use super::*;
fn rotate(raw: &str) -> Option<String> {
    let (name, props) = raw.strip_suffix(']')?.split_once('[')?;
    let mut fields: Vec<_> = props.split(',').map(str::to_owned).collect();
    for (key, values) in [
        ("facing", &["north", "east", "south", "west"][..]),
        ("axis", &["x", "y", "z"]),
        ("half", &["bottom", "top"]),
        ("open", &["true", "false"]),
        ("lit", &["true", "false"]),
        ("powered", &["true", "false"]),
    ] {
        for field in &mut fields {
            let (k, v) = field.split_once('=')?;
            if k != key {
                continue;
            }
            if let Some(i) = values.iter().position(|a| *a == v) {
                *field = format!("{key}={}", values[(i + 1) % values.len()]);
                return Some(format!("{name}[{}]", fields.join(",")));
            }
        }
    }
    None
}
fn normal(point: [f64; 3], p: [i32; 3]) -> Option<[i32; 3]> {
    let mut result = [0; 3];
    for i in 0..3 {
        let v = point[i] - p[i] as f64;
        if v.abs() < 0.0001 || (v - 1.).abs() < 0.0001 {
            if result != [0; 3] {
                return None;
            }
            result[i] = if v < 0.5 { -1 } else { 1 };
        }
    }
    (result != [0; 3]).then_some(result)
}
fn air_target(c: Camera) -> [i32; 3] {
    let (sy, cy) = f64::from(c.yaw).to_radians().sin_cos();
    let (sp, cp) = f64::from(c.pitch).to_radians().sin_cos();
    let [x, y, z] = c.position;
    [x - 3. * sy * cp, y - 3. * sp, z + 3. * cy * cp].map(|v| v.floor() as i32)
}
pub fn command(host: &dyn ClientHost, on: [bool; 9], attack: bool) -> Option<String> {
    let (mut p, face, state, far) = match host.crosshair_target() {
        Some(CrosshairTarget::Block {
            pos, hit, state, ..
        }) => ([pos.x, pos.y, pos.z], Some(hit.face), Some(state), false),
        Some(CrosshairTarget::Entity { .. }) => return None,
        _ => {
            if let Some(h) = on[7].then(|| host.raycast(128.)).flatten() {
                let p = [h.block_x, h.block_y, h.block_z];
                (
                    p,
                    normal([h.x, h.y, h.z], p),
                    Some(host.client_session().client_level()?.block_state(host, p)?),
                    true,
                )
            } else if on[3] && !attack {
                (air_target(host.camera()?), None, None, false)
            } else {
                return None;
            }
        }
    };
    let mut suffix = if on[6] { " strict" } else { "" };
    let block = if attack {
        if !far && !on[6] {
            return None;
        }
        "minecraft:air".to_owned()
    } else if let Some(stack) = host.local_held_stack(Hand::Main) {
        let key = host.item_block(stack.item())?;
        if state.is_none() || !on[2] {
            if state.is_some() {
                if !(on[4] || on[6] || far) {
                    return None;
                }
                let delta = face?;
                for i in 0..3 {
                    p[i] += delta[i];
                }
            }
            if on[6] {
                let current = host.client_session().client_level()?.block_state(host, p)?;
                if !matches!(
                    host.block_state_string(current)?.as_str(),
                    "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air"
                ) {
                    return None;
                }
            } else {
                suffix = " keep";
            }
        }
        key.id(host)
    } else if on[5] {
        let state = state?;
        if host
            .block_entity(host.client_session().client_level()?, p)
            .is_some()
        {
            return None;
        }
        let changed = rotate(&host.block_state_string(state)?)?;
        host.block_state_id(&changed)?;
        changed
    } else {
        return None;
    };
    let [x, y, z] = p;
    Some(format!("/setblock {x} {y} {z} {block}{suffix}"))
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
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_other_properties() {
        assert_eq!(
            rotate("minecraft:oak_stairs[facing=west,half=top,waterlogged=false]").as_deref(),
            Some("minecraft:oak_stairs[facing=north,half=top,waterlogged=false]")
        );
        assert_eq!(rotate("minecraft:stone"), None);
    }
    #[test]
    fn unambiguous_faces_only() {
        assert_eq!(normal([-1., 1.5, 0.2], [-2, 1, 0]), Some([1, 0, 0]));
        assert_eq!(normal([0., 0., 0.], [0; 3]), None);
    }
}
#[test]
fn command_consumes_press_and_hold_only_until_release() {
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
