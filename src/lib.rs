use mod_api::{self, *};
use std::sync::{
    Mutex,
    atomic::{AtomicU8, AtomicU16, Ordering::Relaxed},
};
mod hotbars;
pub use hotbars::refresh;
use hotbars::{BANK, Edit};
static LEVEL: AtomicU8 = AtomicU8::new(0);
static SPEED: AtomicU16 = AtomicU16::new(100);
type Action = ([i32; 3], bool, String);
static REQUEST: Mutex<Option<Action>> = Mutex::new(None);
pub fn needs_rows() -> bool {
    BANK.lock().unwrap().edit.is_some()
}
pub fn client_tick(level: u8, building: bool) -> (f32, Option<Action>) {
    LEVEL.store(level, Relaxed);
    let request = REQUEST.lock().unwrap().take();
    if !building {
        SPEED.store(100, Relaxed);
    }
    (f32::from(SPEED.load(Relaxed)) / 100., request)
}
fn can_open(mode: Option<GameMode>, permission: u8) -> bool {
    mode.is_some_and(|m| m == GameMode::Creative || permission > 0)
}
fn allowed(host: &dyn ClientHost) -> bool {
    can_open(
        host.local_player().and_then(|p| p.game_mode(host)),
        LEVEL.load(Relaxed),
    )
}

const ID: &str = "creative_context";
const ALT: &str = "key.keyboard.left.alt";
mod features;
mod menu;
fn available(i: usize) -> bool {
    i < 5
}

#[derive(Default)]
struct State {
    enabled: [bool; 5],
    dragging: Option<usize>,
    sliding: bool,
    confirm: bool,
    blocked: [bool; 2],
    pending: Option<menu::Hit>,
    alt: bool,
    origin: Option<[f32; 2]>,
    anchor: Option<[f32; 2]>,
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
        let active = allowed(host);
        if host.local_player().is_none() {
            LEVEL.store(0, Relaxed);
        }
        if !creative(host) {
            SPEED.store(100, Relaxed);
            *REQUEST.lock().unwrap() = None;
            *BANK.lock().unwrap() = Default::default();
        }
        let down = active && host.is_key_down(ALT);
        let (open, pending) = {
            let mut s = self.0.lock().unwrap();
            let pressed = down && !s.alt;
            if !creative(host) {
                s.enabled.fill(false);
                s.blocked.fill(false);
                s.support = None;
                s.dragging = None;
                s.confirm = false;
                s.sliding = false;
            }
            if !active {
                *s = State::default();
            }
            s.alt = down;
            if !own {
                s.origin = None;
                s.anchor = None;
                s.dragging = None;
                s.sliding = false;
                s.confirm = false;
            }
            if own || host.current_screen().is_some() {
                *REQUEST.lock().unwrap() = None;
                s.support = None;
            }
            (pressed && host.current_screen().is_none(), s.pending.take())
        };
        if own && creative(host) {
            let mut bank = BANK.lock().unwrap();
            if bank.icons.is_empty() && bank.edit.is_none() {
                bank.edit = Some(Edit::Preview);
            }
        }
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
                _ => {}
            }
        }
        if own && !down {
            host.close_screen();
        } else if open {
            if host.mod_screen_open(ID) && creative(host) {
                BANK.lock().unwrap().edit = Some(Edit::Preview);
            }
        }
    }

    fn gui_layer_post(&self, host: &dyn ClientHost, event: &mut GuiLayerPostEvent<'_>) {
        if event.layer == "minecraft:hotbar" && host.mod_screen() == Some(ID) {
            self.0.lock().unwrap().anchor = event.draw.hotbar_origin();
        }
    }

    fn gui_render_post(&self, host: &dyn ClientHost, event: &mut GuiRenderPostEvent<'_>) {
        if host.mod_screen() != Some(ID) || !allowed(host) {
            return;
        }
        menu::draw(host, event, &mut self.0.lock().unwrap());
    }

    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn ClientHost,
        e: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        if e.button == 0 && host.mod_screen() == Some(ID) && allowed(host) {
            let mut s = self.0.lock().unwrap();
            if let Some(hit) = s.origin.and_then(|o| menu::hit(o, host.cursor())) {
                if hit != menu::Hit::Clear {
                    s.confirm = false;
                }
                match hit {
                    menu::Hit::Mode(i) => {
                        s.pending = menu::modes(host).get(i).copied().map(menu::Hit::Mode)
                    }
                    _ if !creative(host) => {}
                    menu::Hit::Toggle(i) if available(i) => s.enabled[i] = !s.enabled[i],
                    menu::Hit::Toggle(_) => {}
                    menu::Hit::Speed(value) => {
                        SPEED.store(value, Relaxed);
                        s.sliding = true;
                    }
                    menu::Hit::Step(delta) => menu::step(delta),
                    menu::Hit::Slot(i) => s.dragging = Some(i as usize),
                    menu::Hit::Clear => {
                        if s.confirm {
                            BANK.lock().unwrap().edit = Some(Edit::Clear);
                        }
                        s.confirm = !s.confirm;
                    }
                }
                s.blocked = [false; 2];
                s.support = None;
                return Flow::Cancel;
            }
        }
        Flow::Continue
    }

    fn screen_mouse_button_released_pre(
        &self,
        host: &dyn ClientHost,
        e: &mut ScreenMouseButtonReleasedPreEvent<'_>,
    ) -> Flow {
        if e.button != 0 || host.mod_screen() != Some(ID) || !creative(host) {
            return Flow::Continue;
        }
        let mut s = self.0.lock().unwrap();
        s.sliding = false;
        if let Some(from) = s.dragging.take()
            && let Some(menu::Hit::Slot(to)) = s.origin.and_then(|o| menu::hit(o, host.cursor()))
        {
            let mut bank = BANK.lock().unwrap();
            let to = to as usize;
            if from != to {
                bank.edit = Some(Edit::Move(bank.index(from), bank.index(to)));
            } else if to >= 72 {
                s.pending = Some(menu::Hit::Slot((to % 9) as u8));
            } else {
                bank.edit = Some(Edit::Select(bank.index(to) / 9));
            }
        }
        Flow::Cancel
    }
    fn screen_mouse_dragged_pre(
        &self,
        host: &dyn ClientHost,
        e: &mut ScreenMouseDraggedPreEvent<'_>,
    ) -> Flow {
        if e.button != 0 || host.mod_screen() != Some(ID) || !creative(host) {
            return Flow::Continue;
        }
        let s = self.0.lock().unwrap();
        if s.sliding
            && let Some([_, top]) = s.origin
        {
            SPEED.store(menu::percent(host.cursor()[1] - top), Relaxed);
        }
        Flow::Cancel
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
        s.dragging = None;
        s.confirm = false;
        let delta = if e.scroll[1] > 0. { 1 } else { -1 };
        if s.origin.is_some_and(|[x, _]| host.cursor()[0] >= x + 216.) {
            menu::step(delta * 10);
        } else {
            BANK.lock().unwrap().select(delta as isize);
        }
        Flow::Cancel
    }

    fn client_click_input(
        &self,
        host: &mut dyn ClientHost,
        e: &mut ClientClickInputEvent,
    ) -> Option<ClickInput> {
        if host.current_screen().is_some() || !creative(host) {
            return None;
        }
        let mut s = self.0.lock().unwrap();
        if !s.enabled.contains(&true) {
            return None;
        }
        let v = e.vanilla;
        let request = if !e.held_repeat
            && v.use_clicks > 0
            && v.attack_clicks == 0
            && s.enabled[2..].contains(&true)
        {
            features::placement(host, s.enabled)
        } else {
            None
        };
        let suppressed = features::suppress(v, &mut s.blocked, request.as_ref().map(|_| false));
        if request.is_some() {
            *REQUEST.lock().unwrap() = request;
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
    fn operator_can_open_but_missing_player_cannot() {
        assert!(!can_open(None, 4));
        assert!(can_open(Some(GameMode::Creative), 0));
        for mode in [GameMode::Survival, GameMode::Adventure, GameMode::Spectator] {
            assert!(!can_open(Some(mode), 0));
            assert!(can_open(Some(mode), 1));
            assert!(can_open(Some(mode), 4));
        }
    }
    #[test]
    fn gaps_and_edges_do_not_toggle() {
        let o = [10., 30.];
        assert_eq!(menu::hit(o, [10., 30.]), Some(menu::Hit::Toggle(7)));
        assert_eq!(menu::hit(o, [10., 50.]), None);
        assert_eq!(menu::hit(o, [38., 53.]), Some(menu::Hit::Slot(0)));
        assert_eq!(menu::hit(o, [217., 232.]), Some(menu::Hit::Slot(80)));
        assert_eq!(menu::hit(o, [218., 232.]), None);
        assert_eq!(menu::percent(0.), 999);
        assert_eq!(menu::percent(190.), 10);
    }
}
