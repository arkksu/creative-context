fn builder_tick(game: &mut Game<'_>) {
    let Some(remote) = game.remote.as_ref() else {
        return;
    };
    let base = remote
        .abilities
        .as_ref()
        .map(|a| a.flying_speed)
        .unwrap_or(0.05);
    let creative = game.creative && !game.spectator();
    let (speed, action) =
        mod_creative_context::client_tick(game.ui.registries.permission, creative);
    if !creative {
        return;
    }
    if let Some(player) = game.player.as_mut() {
        player.flying_speed = base * speed;
    }
    if mod_creative_context::needs_rows() && game.inventory.len() >= 9 && game.carried.is_none() {
        if let Some(server) = game.native_client_server() {
            let name = if let Some(folder) = server.save_folder {
                format!("world:{folder}")
            } else {
                format!("server:{}", server.address.unwrap_or_default())
            };
            let mut row = game.inventory[..9].to_vec();
            let changed = mod_creative_context::refresh(
                &Game::options_path().with_file_name("creative-context"),
                &name,
                &mut row,
                |path| horizon_client::hotbar::load(path, &|id| game.items().get(id).is_some()),
                |path, rows| horizon_client::hotbar::save(path, rows).is_ok(),
                |stack| (stack.item.to_string(), stack.count),
            );
            if changed {
                for stack in row.iter_mut().flatten() {
                    game.clean_stack(stack);
                }
                game.inventory[..9].clone_from_slice(&row);
                game.send_creative_slots();
            }
        }
    }
    if let Some((pos, replace, id)) = action {
        if !game.held().is_some_and(|s| &*s.item == id.as_str()) || game.forced_hit.is_some() {
            return;
        }
        let Some((eye, _)) = game.aim() else { return };
        let center = pos.map(|n| f64::from(n) + 0.5);
        let dist = (center[0] - eye[0]).powi(2)
            + (center[1] - eye[1]).powi(2)
            + (center[2] - eye[2]).powi(2);
        if dist > game.reach().powi(2) {
            return;
        }
        if replace {
            if game.pick().map(|hit| hit.pos) != Some(pos) {
                return;
            }
            game.remote_mining(true);
        }
        if game
            .res
            .facts()
            .is_air(game.world.block(pos[0], pos[1], pos[2]))
        {
            game.forced_hit = Some(crate::game::Hit {
                pos,
                face: [0, 1, 0],
                point: center,
                inside: false,
            });
            game.remote_use_block(Hand::Main);
            game.forced_hit = None;
        }
    }
}
