use mod_api::{self, *};
use std::sync::Mutex;

const ID: &str = "creative_context";
const ALT: &str = "key.keyboard.left.alt";
mod features;
mod menu;
fn available(i: usize) -> bool {
    i < 8
}

#[derive(Default)]
struct State {
    enabled: [bool; 9],
    blocked: [bool; 2],
    pending: Option<menu::Hit>,
    alt: bool,
    origin: Option<[f32; 2]>,
    support: Option<BlockPos>,
}

fn creative(host: &dyn ClientHost) -> bool {
    host.local_player().and_then(|p| p.game_mode(host)) == Some(GameMode::Creative)
}

impl State {
    fn adjust(
        &mut self,
        repeat: bool,
        mut input: ClickInput,
        target: Option<BlockPos>,
        block_item: bool,
    ) -> Option<ClickInput> {
        if !self.enabled[0] || !input.use_down || !block_item {
            self.support = None;
        }
        let pos = target?;
        if self.enabled[0] && block_item && input.use_down && repeat {
            let previous = self.support.replace(pos);
            if previous.is_some_and(|old| old != pos) && input.use_delay > 0 {
                input.right_click_delay = 0;
                input.use_delay = 0;
                return Some(input);
            }
        }
        if self.enabled[1]
            && !repeat
            && input.attack_down
            && !input.use_down
            && input.attack_clicks == 0
        {
            input.attack_clicks = 1;
            return Some(input);
        }
        None
    }
}

#[derive(Default)]
struct Context(Mutex<State>);

#[mod_api::horizon_mod]
impl Hooks for Context {
    fn client_tick_pre(&self, host: &mut dyn ClientHost, _: &mut ClientTickPreEvent) {
        let own = host.mod_screen() == Some(ID);
        let active = creative(host);
        let down = active && host.is_key_down(ALT);
        let (open, pending) = {
            let mut s = self.0.lock().unwrap();
            let pressed = down && !s.alt;
            if !active {
                *s = State::default();
            }
            s.alt = down;
            if !own {
                s.origin = None;
            }
            if own || !host.mouse_grabbed() {
                s.support = None;
            }
            (pressed && host.mouse_grabbed(), s.pending.take())
        };
        if own && active {
            match pending {
                Some(menu::Hit::Mode(i)) => {
                    if let Err(msg) = host.send_chat(&menu::command(i)) {
                        let _ = host.chat_line(Text::literal(msg));
                    }
                }
                Some(menu::Hit::Slot(i)) if i < 9 => {
                    let _ = host.select_hotbar_slot(i);
                }
                Some(menu::Hit::Slot(i)) => {
                    if !host.swap_inventory_slots(i, i % 9) {
                        let _ = host.chat_line(Text::literal("Slot swap unavailable"));
                    }
                }
                _ => {}
            }
        }
        if own && !down {
            host.close_screen();
        } else if open {
            host.mod_screen_open(ID);
        }
    }

    fn gui_render_post(&self, host: &dyn ClientHost, event: &mut GuiRenderPostEvent<'_>) {
        if host.mod_screen() != Some(ID) || !creative(host) {
            return;
        }
        menu::draw(host, event, &mut self.0.lock().unwrap());
    }

    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn ClientHost,
        e: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        if e.button == 0 && host.mod_screen() == Some(ID) && creative(host) {
            let mut s = self.0.lock().unwrap();
            if let Some(hit) = s.origin.and_then(|o| menu::hit(o, host.cursor())) {
                match hit {
                    menu::Hit::Toggle(i) if available(i) => {
                        s.enabled[i] = !s.enabled[i];
                    }
                    menu::Hit::Toggle(_) => {}
                    menu::Hit::Reset => s.enabled = [false; 9],
                    other => s.pending = Some(other),
                }
                s.blocked = [false; 2];
                s.support = None;
                return Flow::Cancel;
            }
        }
        Flow::Continue
    }

    fn screen_mouse_scrolled_pre(
        &self,
        host: &dyn ClientHost,
        e: &mut ScreenMouseScrolledPreEvent<'_>,
    ) -> Flow {
        if host.mod_screen() != Some(ID) || !creative(host) || e.scroll[1] == 0. {
            return Flow::Continue;
        }
        let mut s = self.0.lock().unwrap();
        let slot = match s.pending {
            Some(menu::Hit::Slot(i)) if i < 9 => i,
            None => host.local_selected_slot().unwrap_or(0),
            _ => return Flow::Cancel,
        };
        s.pending = Some(menu::Hit::Slot(
            (slot + if e.scroll[1] > 0. { 8 } else { 1 }) % 9,
        ));
        Flow::Cancel
    }

    fn client_click_input(
        &self,
        host: &mut dyn ClientHost,
        e: &mut ClientClickInputEvent,
    ) -> Option<ClickInput> {
        if !host.mouse_grabbed() || !creative(host) {
            return None;
        }
        let mut s = self.0.lock().unwrap();
        if !s.enabled.contains(&true) {
            return None;
        }
        let v = e.vanilla;
        let attack = v.attack_clicks > 0;
        let line =
            if !e.held_repeat && (attack || v.use_clicks > 0) && s.enabled[2..8].contains(&true) {
                features::command(host, s.enabled, attack)
            } else {
                None
            };
        let suppressed = features::suppress(v, &mut s.blocked, line.as_ref().map(|_| attack));
        if let Some(line) = line {
            drop(s);
            if let Err(msg) = host.send_chat(&line) {
                let _ = host.chat_line(Text::literal(msg));
            }
            return suppressed;
        }
        if suppressed.is_some() {
            return suppressed;
        }
        let target = match host.crosshair_target() {
            Some(CrosshairTarget::Block { pos, .. }) => Some(pos),
            _ => None,
        };
        let block = s.enabled[0]
            && e.vanilla.use_down
            && host
                .local_held_stack(Hand::Main)
                .and_then(|stack| host.item_block(stack.item()))
                .is_some();
        s.adjust(e.held_repeat, e.vanilla, target, block)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const A: Option<BlockPos> = Some(BlockPos::new(1, 2, 3));
    const B: Option<BlockPos> = Some(BlockPos::new(2, 2, 3));
    fn placing() -> ClickInput {
        ClickInput {
            use_down: true,
            use_delay: 4,
            right_click_delay: 4,
            ..Default::default()
        }
    }
    #[test]
    fn fast_place_only_on_new_support() {
        let mut s = State::default();
        s.enabled[0] = true;
        assert_eq!(s.adjust(true, placing(), A, true), None);
        assert_eq!(s.adjust(true, placing(), A, true), None);
        let changed = s.adjust(true, placing(), B, true).unwrap();
        assert_eq!((changed.use_delay, changed.right_click_delay), (0, 0));
        assert_eq!(s.adjust(true, placing(), A, false), None);
        assert_eq!(s.adjust(true, placing(), B, true), None);
    }
    #[test]
    fn release_resets_support() {
        let mut s = State::default();
        s.enabled[0] = true;
        s.adjust(true, placing(), A, true);
        s.adjust(true, ClickInput::default(), None, true);
        assert_eq!(s.adjust(true, placing(), B, true), None);
    }
    #[test]
    fn bulldozer_only_queues_one_block_attack() {
        let mut s = State::default();
        let click = ClickInput {
            attack_down: true,
            ..Default::default()
        };
        assert_eq!(s.adjust(false, click, A, false), None);
        s.enabled[1] = true;
        assert_eq!(s.adjust(true, click, A, false), None);
        assert_eq!(s.adjust(false, click, None, false), None);
        let queued = s.adjust(false, click, A, false).unwrap();
        assert_eq!(queued.attack_clicks, 1);
        assert_eq!(s.adjust(false, queued, A, false), None);
    }
    #[test]
    fn gaps_and_edges_do_not_toggle() {
        let o = [10., 30.];
        assert_eq!(menu::hit(o, [10., 30.]), Some(menu::Hit::Toggle(8)));
        assert_eq!(menu::hit(o, [10., 50.]), None);
        assert_eq!(menu::hit(o, [38., 117.]), Some(menu::Hit::Slot(9)));
        assert_eq!(menu::hit(o, [217., 196.]), Some(menu::Hit::Slot(8)));
        assert_eq!(menu::hit(o, [218., 196.]), None);
    }
}
