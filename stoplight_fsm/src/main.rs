use crossbeam_channel::{bounded, select_biased, Receiver, Sender};
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StoplightState {
    Red,
    Green,
    Yellow,
}

#[derive(Debug, Clone, Copy)]
enum StoplightEvent {
    TimerTick,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct StoplightFsm {
    state: StoplightState,
    timer_ticks_in_state: u32,
}

impl Default for StoplightFsm {
    fn default() -> Self {
        Self {
            state: StoplightState::Red,
            timer_ticks_in_state: 0,
        }
    }
}

impl StoplightFsm {
    const RED_DURATION: u32 = 5;
    const GREEN_DURATION: u32 = 4;
    const YELLOW_DURATION: u32 = 1;

    fn step(&self, event: StoplightEvent) -> (Self, Option<StoplightState>) {
        match event {
            StoplightEvent::TimerTick => {
                let mut next = *self;
                next.timer_ticks_in_state = next.timer_ticks_in_state.saturating_add(1);

                let transition = match self.state {
                    StoplightState::Red if next.timer_ticks_in_state >= Self::RED_DURATION => {
                        Some(StoplightState::Green)
                    }
                    StoplightState::Green if next.timer_ticks_in_state >= Self::GREEN_DURATION => {
                        Some(StoplightState::Yellow)
                    }
                    StoplightState::Yellow
                        if next.timer_ticks_in_state >= Self::YELLOW_DURATION =>
                    {
                        Some(StoplightState::Red)
                    }
                    _ => None,
                };

                if let Some(new_state) = transition {
                    next.state = new_state;
                    next.timer_ticks_in_state = 0;
                    (next, Some(new_state))
                } else {
                    (next, None)
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CrosswalkState {
    DontWalk,
    Walk,
    BlinkingDontWalk,
}

#[derive(Debug, Clone, Copy)]
enum CrosswalkEvent {
    TimerTick,
    ButtonPress,
    StoplightStateChange(StoplightState),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CrosswalkFsm {
    state: CrosswalkState,
    timer_ticks_in_state: u32,
    button_pressed_waiting_for_red: bool,
}

impl Default for CrosswalkFsm {
    fn default() -> Self {
        Self {
            state: CrosswalkState::DontWalk,
            timer_ticks_in_state: 0,
            button_pressed_waiting_for_red: false,
        }
    }
}

impl CrosswalkFsm {
    const WALK_DURATION: u32 = 3;
    const BLINKING_DURATION: u32 = 2;

    fn step(
        &self,
        event: CrosswalkEvent,
        current_stoplight_state: StoplightState,
    ) -> (Self, Option<CrosswalkState>) {
        let mut next = *self;

        let transition = match event {
            CrosswalkEvent::TimerTick => {
                next.timer_ticks_in_state = next.timer_ticks_in_state.saturating_add(1);
                match self.state {
                    CrosswalkState::Walk if next.timer_ticks_in_state >= Self::WALK_DURATION => {
                        Some(CrosswalkState::BlinkingDontWalk)
                    }
                    CrosswalkState::BlinkingDontWalk
                        if next.timer_ticks_in_state >= Self::BLINKING_DURATION =>
                    {
                        Some(CrosswalkState::DontWalk)
                    }
                    CrosswalkState::DontWalk
                        if self.button_pressed_waiting_for_red
                            && current_stoplight_state == StoplightState::Red =>
                    {
                        next.button_pressed_waiting_for_red = false;
                        Some(CrosswalkState::Walk)
                    }
                    _ => None,
                }
            }
            CrosswalkEvent::ButtonPress => {
                if self.state == CrosswalkState::DontWalk {
                    if current_stoplight_state == StoplightState::Red {
                        Some(CrosswalkState::Walk)
                    } else {
                        next.button_pressed_waiting_for_red = true;
                        None
                    }
                } else {
                    None
                }
            }
            CrosswalkEvent::StoplightStateChange(new_state) => {
                if new_state == StoplightState::Red {
                    if self.state == CrosswalkState::DontWalk && self.button_pressed_waiting_for_red
                    {
                        next.button_pressed_waiting_for_red = false;
                        Some(CrosswalkState::Walk)
                    } else {
                        None
                    }
                } else if matches!(self.state, CrosswalkState::Walk | CrosswalkState::BlinkingDontWalk)
                {
                    next.button_pressed_waiting_for_red = false;
                    Some(CrosswalkState::DontWalk)
                } else {
                    None
                }
            }
        };

        if let Some(new_state) = transition {
            next.state = new_state;
            next.timer_ticks_in_state = 0;
            (next, Some(new_state))
        } else {
            (next, None)
        }
    }
}

#[derive(Debug)]
enum StoplightMsg {
    Event(StoplightEvent),
    Shutdown,
}

#[derive(Debug)]
enum CrosswalkMsg {
    Event(CrosswalkEvent),
    Shutdown,
}

struct CrosswalkInputs {
    from_timer: Receiver<CrosswalkMsg>,
    from_stoplight: Receiver<CrosswalkMsg>,
}

fn stoplight_thread(
    receiver: Receiver<StoplightMsg>,
    crosswalk_sender: Sender<CrosswalkMsg>,
) {
    let mut fsm = StoplightFsm::default();
    println!("Stoplight thread started with state {:?}", fsm.state);

    loop {
        match receiver.recv() {
            Ok(StoplightMsg::Event(event)) => {
                let previous_state = fsm.state;
                let (next_fsm, transition) = fsm.step(event);
                fsm = next_fsm;

                if let Some(new_state) = transition {
                    println!(
                        "Stoplight changing from {:?} to {:?}",
                        previous_state, new_state
                    );
                    if crosswalk_sender
                        .send(CrosswalkMsg::Event(CrosswalkEvent::StoplightStateChange(
                            new_state,
                        )))
                        .is_err()
                    {
                        println!("Crosswalk channel dropped; stopping stoplight thread");
                        break;
                    }
                }

                println!("Stoplight state: {:?}", fsm.state);
            }
            Ok(StoplightMsg::Shutdown) => {
                let _ = crosswalk_sender.send(CrosswalkMsg::Shutdown);
                break;
            }
            Err(_) => {
                let _ = crosswalk_sender.send(CrosswalkMsg::Shutdown);
                break;
            }
        }
    }

    println!("Stoplight thread exiting");
}

fn crosswalk_thread(inputs: CrosswalkInputs) {
    let CrosswalkInputs {
        from_timer,
        from_stoplight,
    } = inputs;

    let mut fsm = CrosswalkFsm::default();
    let mut stoplight_state = StoplightState::Red;

    println!("Crosswalk thread started with state {:?}", fsm.state);

    'event_loop: loop {
        select_biased! {
            recv(from_stoplight) -> msg => {
                match msg {
                    Ok(CrosswalkMsg::Event(CrosswalkEvent::StoplightStateChange(new_state))) => {
                        stoplight_state = new_state;
                        let previous_state = fsm.state;
                        let (next_fsm, transition) =
                            fsm.step(CrosswalkEvent::StoplightStateChange(new_state), stoplight_state);
                        fsm = next_fsm;

                        if let Some(next_state) = transition {
                            println!(
                                "Crosswalk changing from {:?} to {:?}",
                                previous_state, next_state
                            );
                        }

                        println!("Crosswalk state: {:?}", fsm.state);
                    }
                    Ok(CrosswalkMsg::Shutdown) | Err(_) => break 'event_loop,
                    Ok(other) => {
                        // Timer events must not arrive on the stoplight channel.
                        println!("Ignoring unexpected message on stoplight channel: {:?}", other);
                    }
                }
                continue;
            },
            recv(from_timer) -> msg => {
                match msg {
                    Ok(CrosswalkMsg::Event(event)) => {
                        let previous_state = fsm.state;
                        let (next_fsm, transition) = fsm.step(event, stoplight_state);
                        fsm = next_fsm;

                        if let Some(next_state) = transition {
                            if matches!(event, CrosswalkEvent::StoplightStateChange(state) if state != StoplightState::Red)
                                && next_state == CrosswalkState::DontWalk
                            {
                                println!(
                                    "Stoplight changed away from Red; forcing crosswalk from {:?} to {:?}",
                                    previous_state, next_state
                                );
                            } else {
                                println!(
                                    "Crosswalk changing from {:?} to {:?}",
                                    previous_state, next_state
                                );
                            }
                        }

                        println!("Crosswalk state: {:?}", fsm.state);
                    }
                    Ok(CrosswalkMsg::Shutdown) | Err(_) => break 'event_loop,
                }
            }
        }
    }

    println!("Crosswalk thread exiting");
}

fn timer_thread(
    stoplight_sender: Sender<StoplightMsg>,
    crosswalk_timer_sender: Sender<CrosswalkMsg>,
    total_ticks: u32,
    button_press_tick: Option<u32>,
) {
    println!("Timer thread started");

    for tick in 0..total_ticks {
        println!("\n=== Timer tick {} ===", tick);

        if stoplight_sender
            .send(StoplightMsg::Event(StoplightEvent::TimerTick))
            .is_err()
        {
            println!("Stoplight thread unavailable; timer stopping");
            break;
        }

        if crosswalk_timer_sender
            .send(CrosswalkMsg::Event(CrosswalkEvent::TimerTick))
            .is_err()
        {
            println!("Crosswalk thread unavailable; timer stopping");
            break;
        }

        if Some(tick) == button_press_tick
            && crosswalk_timer_sender
                .send(CrosswalkMsg::Event(CrosswalkEvent::ButtonPress))
                .is_err()
        {
            println!("Crosswalk thread unavailable during button press; timer stopping");
            break;
        }

        thread::sleep(Duration::from_millis(500));
    }

    let _ = stoplight_sender.send(StoplightMsg::Shutdown);
    let _ = crosswalk_timer_sender.send(CrosswalkMsg::Shutdown);

    println!("Timer thread finished");
}

fn main() {
    let (stoplight_tx, stoplight_rx) = bounded::<StoplightMsg>(128);
    let (crosswalk_timer_tx, crosswalk_timer_rx) = bounded::<CrosswalkMsg>(128);
    let (crosswalk_stoplight_tx, crosswalk_stoplight_rx) = bounded::<CrosswalkMsg>(128);

    let stoplight_handle = thread::spawn(move || {
        stoplight_thread(stoplight_rx, crosswalk_stoplight_tx);
    });

    let crosswalk_handle = thread::spawn(move || {
        crosswalk_thread(CrosswalkInputs {
            from_timer: crosswalk_timer_rx,
            from_stoplight: crosswalk_stoplight_rx,
        });
    });

    let timer_stoplight_tx = stoplight_tx.clone();
    let timer_crosswalk_tx = crosswalk_timer_tx.clone();
    let timer_handle = thread::spawn(move || {
        timer_thread(timer_stoplight_tx, timer_crosswalk_tx, 20, Some(3));
    });

    drop(stoplight_tx);
    drop(crosswalk_timer_tx);

    timer_handle.join().expect("Timer thread panicked");
    stoplight_handle.join().expect("Stoplight thread panicked");
    crosswalk_handle.join().expect("Crosswalk thread panicked");
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn simulate_tick(
        stoplight: &mut StoplightFsm,
        crosswalk: &mut CrosswalkFsm,
        stoplight_state: &mut StoplightState,
        button_pressed: bool,
    ) {
        let (next_stoplight, transition) = stoplight.step(StoplightEvent::TimerTick);
        *stoplight = next_stoplight;

        if let Some(new_state) = transition {
            *stoplight_state = new_state;
            let (next_crosswalk, _) = crosswalk.step(
                CrosswalkEvent::StoplightStateChange(new_state),
                *stoplight_state,
            );
            *crosswalk = next_crosswalk;
        } else {
            *stoplight_state = stoplight.state;
        }

        let (next_crosswalk, _) =
            crosswalk.step(CrosswalkEvent::TimerTick, *stoplight_state);
        *crosswalk = next_crosswalk;

        if button_pressed {
            let (next_crosswalk, _) =
                crosswalk.step(CrosswalkEvent::ButtonPress, *stoplight_state);
            *crosswalk = next_crosswalk;
        }
    }

    fn deterministic_trace(total_ticks: u32, button_press_ticks: &[u32]) -> Vec<(StoplightState, CrosswalkState)> {
        let mut stoplight = StoplightFsm::default();
        let mut crosswalk = CrosswalkFsm::default();
        let mut stoplight_state = stoplight.state;
        let mut trace = Vec::with_capacity(total_ticks as usize);

        for tick in 0..total_ticks {
            let button = button_press_ticks.contains(&tick);
            simulate_tick(&mut stoplight, &mut crosswalk, &mut stoplight_state, button);
            trace.push((stoplight_state, crosswalk.state));
        }

        trace
    }

    #[test]
    fn test_stoplight_cycle() {
        let mut fsm = StoplightFsm::default();
        assert_eq!(fsm.state, StoplightState::Red);

        for tick in 1..=StoplightFsm::RED_DURATION {
            let (next, transition) = fsm.step(StoplightEvent::TimerTick);
            if tick == StoplightFsm::RED_DURATION {
                assert_eq!(transition, Some(StoplightState::Green));
            } else {
                assert!(transition.is_none());
            }
            fsm = next;
        }
        assert_eq!(fsm.state, StoplightState::Green);

        for tick in 1..=StoplightFsm::GREEN_DURATION {
            let (next, transition) = fsm.step(StoplightEvent::TimerTick);
            if tick == StoplightFsm::GREEN_DURATION {
                assert_eq!(transition, Some(StoplightState::Yellow));
            } else {
                assert!(transition.is_none());
            }
            fsm = next;
        }
        assert_eq!(fsm.state, StoplightState::Yellow);

        for tick in 1..=StoplightFsm::YELLOW_DURATION {
            let (next, transition) = fsm.step(StoplightEvent::TimerTick);
            if tick == StoplightFsm::YELLOW_DURATION {
                assert_eq!(transition, Some(StoplightState::Red));
            } else {
                assert!(transition.is_none());
            }
            fsm = next;
        }
        assert_eq!(fsm.state, StoplightState::Red);
    }

    #[test]
    fn test_crosswalk_button_press_when_stoplight_red() {
        let mut fsm = CrosswalkFsm::default();
        assert_eq!(fsm.state, CrosswalkState::DontWalk);

        let (next, transition) = fsm.step(CrosswalkEvent::ButtonPress, StoplightState::Red);
        assert_eq!(transition, Some(CrosswalkState::Walk));
        fsm = next;
        assert_eq!(fsm.state, CrosswalkState::Walk);

        for tick in 1..=CrosswalkFsm::WALK_DURATION {
            let (next, transition) = fsm.step(CrosswalkEvent::TimerTick, StoplightState::Red);
            if tick == CrosswalkFsm::WALK_DURATION {
                assert_eq!(transition, Some(CrosswalkState::BlinkingDontWalk));
            } else {
                assert!(transition.is_none());
            }
            fsm = next;
        }
        assert_eq!(fsm.state, CrosswalkState::BlinkingDontWalk);

        for tick in 1..=CrosswalkFsm::BLINKING_DURATION {
            let (next, transition) = fsm.step(CrosswalkEvent::TimerTick, StoplightState::Red);
            if tick == CrosswalkFsm::BLINKING_DURATION {
                assert_eq!(transition, Some(CrosswalkState::DontWalk));
            } else {
                assert!(transition.is_none());
            }
            fsm = next;
        }
        assert_eq!(fsm.state, CrosswalkState::DontWalk);
    }

    #[test]
    fn test_crosswalk_button_press_when_stoplight_green_then_red() {
        let mut fsm = CrosswalkFsm::default();

        let (next, transition) = fsm.step(CrosswalkEvent::ButtonPress, StoplightState::Green);
        assert!(transition.is_none());
        fsm = next;
        assert_eq!(fsm.state, CrosswalkState::DontWalk);
        assert!(fsm.button_pressed_waiting_for_red);

        let (next, transition) = fsm.step(CrosswalkEvent::TimerTick, StoplightState::Green);
        assert!(transition.is_none());
        fsm = next;
        assert!(fsm.button_pressed_waiting_for_red);

        let (next, transition) = fsm.step(
            CrosswalkEvent::StoplightStateChange(StoplightState::Red),
            StoplightState::Red,
        );
        assert_eq!(transition, Some(CrosswalkState::Walk));
        fsm = next;
        assert_eq!(fsm.state, CrosswalkState::Walk);
        assert!(!fsm.button_pressed_waiting_for_red);
    }

    #[test]
    fn test_crosswalk_forced_to_dont_walk_if_stoplight_not_red() {
        let mut fsm = CrosswalkFsm::default();

        let (next, transition) = fsm.step(CrosswalkEvent::ButtonPress, StoplightState::Red);
        assert_eq!(transition, Some(CrosswalkState::Walk));
        fsm = next;
        assert_eq!(fsm.state, CrosswalkState::Walk);

        let (next, transition) = fsm.step(
            CrosswalkEvent::StoplightStateChange(StoplightState::Green),
            StoplightState::Green,
        );
        assert_eq!(transition, Some(CrosswalkState::DontWalk));
        fsm = next;
        assert_eq!(fsm.state, CrosswalkState::DontWalk);
        assert!(!fsm.button_pressed_waiting_for_red);

        let (next, transition) = fsm.step(CrosswalkEvent::ButtonPress, StoplightState::Red);
        assert_eq!(transition, Some(CrosswalkState::Walk));
        fsm = next;

        for tick in 1..=CrosswalkFsm::WALK_DURATION {
            let (next, transition) = fsm.step(CrosswalkEvent::TimerTick, StoplightState::Red);
            if tick == CrosswalkFsm::WALK_DURATION {
                assert_eq!(transition, Some(CrosswalkState::BlinkingDontWalk));
            } else {
                assert!(transition.is_none());
            }
            fsm = next;
        }

        let (next, transition) = fsm.step(
            CrosswalkEvent::StoplightStateChange(StoplightState::Green),
            StoplightState::Green,
        );
        assert_eq!(transition, Some(CrosswalkState::DontWalk));
        fsm = next;
        assert_eq!(fsm.state, CrosswalkState::DontWalk);
    }

    #[test]
    fn test_crosswalk_button_press_ignored_if_not_dont_walk() {
        let mut fsm = CrosswalkFsm::default();

        let (next, transition) = fsm.step(CrosswalkEvent::ButtonPress, StoplightState::Red);
        assert_eq!(transition, Some(CrosswalkState::Walk));
        fsm = next;
        let current_ticks = fsm.timer_ticks_in_state;

        let (next, transition) = fsm.step(CrosswalkEvent::ButtonPress, StoplightState::Red);
        assert!(transition.is_none());
        fsm = next;
        assert_eq!(fsm.timer_ticks_in_state, current_ticks);

        for tick in 1..=CrosswalkFsm::WALK_DURATION {
            let (next, transition) = fsm.step(CrosswalkEvent::TimerTick, StoplightState::Red);
            if tick == CrosswalkFsm::WALK_DURATION {
                assert_eq!(transition, Some(CrosswalkState::BlinkingDontWalk));
            } else {
                assert!(transition.is_none());
            }
            fsm = next;
        }
        assert_eq!(fsm.state, CrosswalkState::BlinkingDontWalk);
        let blinking_ticks = fsm.timer_ticks_in_state;

        let (next, transition) = fsm.step(CrosswalkEvent::ButtonPress, StoplightState::Red);
        assert!(transition.is_none());
        fsm = next;
        assert_eq!(fsm.state, CrosswalkState::BlinkingDontWalk);
        assert_eq!(fsm.timer_ticks_in_state, blinking_ticks);
    }

    #[test]
    fn crosswalk_respects_stoplight_transition_order() {
        // Trigger a walk cycle and ensure the crosswalk leaves WALK on the exact tick
        // the stoplight changes away from Red.
        let trace = deterministic_trace(20, &[2]);

        let first_walk_tick = trace
            .iter()
            .position(|(_, cw)| *cw == CrosswalkState::Walk)
            .expect("crosswalk never entered Walk");
        // Walk must coincide with a Red stoplight.
        assert_eq!(trace[first_walk_tick].0, StoplightState::Red);

        let first_non_red_tick = trace
            .iter()
            .position(|(sl, _)| *sl != StoplightState::Red)
            .expect("stoplight never left Red");

        let (_, crosswalk_state) = trace[first_non_red_tick];
        assert_eq!(
            crosswalk_state,
            CrosswalkState::DontWalk,
            "Crosswalk should already be at DontWalk when stoplight first leaves Red"
        );
    }

    #[test]
    fn button_press_same_tick_stoplight_turns_red() {
        let mut stoplight = StoplightFsm::default();
        let mut crosswalk = CrosswalkFsm::default();
        let mut stoplight_state = stoplight.state;

        for _ in 0..StoplightFsm::RED_DURATION {
            simulate_tick(&mut stoplight, &mut crosswalk, &mut stoplight_state, false);
        }
        for _ in 0..StoplightFsm::GREEN_DURATION {
            simulate_tick(&mut stoplight, &mut crosswalk, &mut stoplight_state, false);
        }

        simulate_tick(&mut stoplight, &mut crosswalk, &mut stoplight_state, true);
        assert_eq!(stoplight_state, StoplightState::Red);
        assert_eq!(crosswalk.state, CrosswalkState::Walk);
    }

    #[test]
    fn button_press_same_tick_stoplight_leaves_red() {
        let mut stoplight = StoplightFsm::default();
        let mut crosswalk = CrosswalkFsm::default();
        let mut stoplight_state = stoplight.state;

        simulate_tick(&mut stoplight, &mut crosswalk, &mut stoplight_state, true);
        assert_eq!(crosswalk.state, CrosswalkState::Walk);

        for _ in 0..StoplightFsm::RED_DURATION.saturating_sub(2) {
            simulate_tick(&mut stoplight, &mut crosswalk, &mut stoplight_state, false);
        }

        simulate_tick(&mut stoplight, &mut crosswalk, &mut stoplight_state, true);
        assert_eq!(stoplight_state, StoplightState::Green);
        assert_eq!(crosswalk.state, CrosswalkState::DontWalk);
    }

    proptest! {
        #[test]
        fn crosswalk_never_walks_when_stoplight_not_red(button_flags in proptest::collection::vec(any::<bool>(), 1..40)) {
            let mut stoplight = StoplightFsm::default();
            let mut crosswalk = CrosswalkFsm::default();
            let mut stoplight_state = stoplight.state;

            for button in button_flags {
                simulate_tick(&mut stoplight, &mut crosswalk, &mut stoplight_state, button);

                if crosswalk.state != CrosswalkState::DontWalk {
                    prop_assert_eq!(stoplight_state, StoplightState::Red);
                }

                let max_duration = match crosswalk.state {
                    CrosswalkState::DontWalk => u32::MAX,
                    CrosswalkState::Walk => CrosswalkFsm::WALK_DURATION,
                    CrosswalkState::BlinkingDontWalk => CrosswalkFsm::BLINKING_DURATION,
                };
                prop_assert!(crosswalk.timer_ticks_in_state < max_duration);
            }
        }
    }
}
