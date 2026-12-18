use mod_api::{self, *};
use std::sync::Mutex;

const ID: &str = "creative_context";
const ALT: &str = "key.keyboard.left.alt";
const LABELS: [&str; 2] = ["Fast Place", "Bulldozer"];

#[derive(Default)]
struct State {
    enabled: [bool; 2],
    alt: bool,
    origin: Option<[f32; 2]>,
    support: Option<BlockPos>,
}

fn creative(host: &dyn ClientHost) -> bool {
    host.local_player().and_then(|p| p.game_mode(host)) == Some(GameMode::Creative)
}

impl State {
    fn hit(&self, [x, y]: [f32; 2]) -> Option<usize> {
        let [left, top] = self.origin?;
        let dy = y - top;
        let row = (dy / 23.) as usize;
        ((left..left + 116.).contains(&x) && dy >= 0. && row < LABELS.len() && dy % 23. < 21.)
            .then_some(row)
    }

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
        let open = {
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
            pressed && host.mouse_grabbed()
        };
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
        let [w, h] = event.batch.size();
        let x = (w * 0.5 - 155.).max(6.).floor();
        let y = (h * 0.5 - 22.).floor();
        let mut s = self.0.lock().unwrap();
        s.origin = Some([x, y]);
        let hover = s.hit(host.cursor());
        event.batch.fill([x - 4., y - 20., 124., 68.], 0xd51b1d24);
        event
            .batch
            .text("Capabilities", [x + 4., y - 14.], 0xffeeeeee, true);
        for (i, label) in LABELS.iter().enumerate() {
            let top = y + i as f32 * 23.;
            let on = s.enabled[i];
            if hover == Some(i) {
                event.batch.fill([x - 1., top - 1., 118., 23.], 0xffeeeeee);
            }
            event.batch.fill(
                [x, top, 116., 21.],
                if on { 0xff306d47 } else { 0xff43454c },
            );
            event
                .batch
                .text(label, [x + 6., top + 6.], 0xffffffff, true);
            event.batch.text(
                if on { "ON" } else { "OFF" },
                [x + 92., top + 6.],
                0xffffffff,
                false,
            );
        }
    }

    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn ClientHost,
        e: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        if e.button == 0 && host.mod_screen() == Some(ID) && creative(host) {
            let mut s = self.0.lock().unwrap();
            if let Some(i) = s.hit(host.cursor()) {
                s.enabled[i] = !s.enabled[i];
                s.support = None;
                return Flow::Cancel;
            }
        }
        Flow::Continue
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
        let s = State {
            origin: Some([10., 30.]),
            ..Default::default()
        };
        assert_eq!(s.hit([10., 30.]), Some(0));
        assert_eq!(s.hit([10., 51.]), None);
        assert_eq!(s.hit([10., 53.]), Some(1));
        assert_eq!(s.hit([126., 53.]), None);
        assert_eq!(s.hit([10., 76.]), None);
    }
}
