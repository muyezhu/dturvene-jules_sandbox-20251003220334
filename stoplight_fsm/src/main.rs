use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

#[derive(Debug, PartialEq, Clone, Copy)]
enum StoplightState {
    Red,
    Green,
    Yellow,
}

#[derive(Debug)]
enum StoplightEvent {
    TimerTick,
}

struct StoplightFsm {
    state: StoplightState,
    timer_ticks_in_state: u32,
}

impl StoplightFsm {
    fn new() -> Self {
        Self {
            state: StoplightState::Red,
            timer_ticks_in_state: 0,
        }
    }

    const RED_DURATION: u32 = 5;
    const GREEN_DURATION: u32 = 4;
    const YELLOW_DURATION: u32 = 1;

    /// Handles a stoplight event and returns `Some(new_state)` if the state changed.
    fn handle_event(&mut self, event: StoplightEvent) -> Option<StoplightState> {
        match event {
            StoplightEvent::TimerTick => {
                self.timer_ticks_in_state += 1;

                let next_state = match self.state {
                    StoplightState::Red if self.timer_ticks_in_state >= Self::RED_DURATION => {
                        StoplightState::Green
                    }
                    StoplightState::Green if self.timer_ticks_in_state >= Self::GREEN_DURATION => {
                        StoplightState::Yellow
                    }
                    StoplightState::Yellow
                        if self.timer_ticks_in_state >= Self::YELLOW_DURATION =>
                    {
                        StoplightState::Red
                    }
                    _ => self.state,
                };

                if self.state != next_state {
                    println!(
                        "Stoplight changing from {:?} to {:?}",
                        self.state, next_state
                    );
                    self.state = next_state;
                    self.timer_ticks_in_state = 0;
                    Some(next_state)
                } else {
                    None
                }
            }
        }
    }
}

#[derive(Debug, PartialEq, Clone, Copy)]
enum CrosswalkState {
    DontWalk,
    Walk,
    BlinkingDontWalk,
}

#[derive(Debug)]
enum CrosswalkEvent {
    TimerTick,
    ButtonPress,
    StoplightStateChange(StoplightState),
}

struct CrosswalkFsm {
    state: CrosswalkState,
    timer_ticks_in_state: u32,
    button_pressed_waiting_for_red: bool,
}

impl CrosswalkFsm {
    fn new() -> Self {
        Self {
            state: CrosswalkState::DontWalk,
            timer_ticks_in_state: 0,
            button_pressed_waiting_for_red: false,
        }
    }

    const WALK_DURATION: u32 = 3;
    const BLINKING_DURATION: u32 = 2;

    fn handle_event(&mut self, event: CrosswalkEvent, current_stoplight_state: StoplightState) {
        let mut next_state = self.state;

        match event {
            CrosswalkEvent::TimerTick => {
                self.timer_ticks_in_state += 1;

                match self.state {
                    CrosswalkState::Walk if self.timer_ticks_in_state >= Self::WALK_DURATION => {
                        next_state = CrosswalkState::BlinkingDontWalk;
                    }
                    CrosswalkState::BlinkingDontWalk
                        if self.timer_ticks_in_state >= Self::BLINKING_DURATION =>
                    {
                        next_state = CrosswalkState::DontWalk;
                    }
                    CrosswalkState::DontWalk
                        if self.button_pressed_waiting_for_red
                            && current_stoplight_state == StoplightState::Red =>
                    {
                        next_state = CrosswalkState::Walk;
                        self.button_pressed_waiting_for_red = false;
                    }
                    _ => {}
                }
            }
            CrosswalkEvent::ButtonPress => {
                println!("Crosswalk button pressed");
                if self.state == CrosswalkState::DontWalk {
                    if current_stoplight_state == StoplightState::Red {
                        next_state = CrosswalkState::Walk;
                    } else {
                        self.button_pressed_waiting_for_red = true;
                        println!("Crosswalk waiting for stoplight to be Red");
                    }
                }
            }
            CrosswalkEvent::StoplightStateChange(new_state) => {
                if new_state == StoplightState::Red {
                    if self.state == CrosswalkState::DontWalk && self.button_pressed_waiting_for_red
                    {
                        next_state = CrosswalkState::Walk;
                        self.button_pressed_waiting_for_red = false;
                    }
                } else if self.state == CrosswalkState::Walk
                    || self.state == CrosswalkState::BlinkingDontWalk
                {
                    next_state = CrosswalkState::DontWalk;
                    self.button_pressed_waiting_for_red = false;
                    println!(
                        "Stoplight changed to {:?}, forcing Crosswalk to DontWalk",
                        new_state
                    );
                }
            }
        }

        if self.state != next_state {
            println!(
                "Crosswalk changing from {:?} to {:?}",
                self.state, next_state
            );
            self.state = next_state;
            self.timer_ticks_in_state = 0;
        }
    }
}

enum StoplightThreadMessage {
    Event(StoplightEvent),
}

enum CrosswalkThreadMessage {
    Event(CrosswalkEvent),
}

fn stoplight_thread(
    receiver: Receiver<StoplightThreadMessage>,
    crosswalk_sender: Sender<CrosswalkThreadMessage>,
) {
    let mut stoplight_fsm = StoplightFsm::new();
    println!(
        "Stoplight thread started with state {:?}",
        stoplight_fsm.state
    );

    while let Ok(message) = receiver.recv() {
        match message {
            StoplightThreadMessage::Event(event) => {
                if let Some(new_state) = stoplight_fsm.handle_event(event) {
                    let _ = crosswalk_sender.send(CrosswalkThreadMessage::Event(
                        CrosswalkEvent::StoplightStateChange(new_state),
                    ));
                }
                println!("Stoplight state: {:?}", stoplight_fsm.state);
            }
        }
    }

    println!("Stoplight thread exiting");
}

fn crosswalk_thread(receiver: Receiver<CrosswalkThreadMessage>) {
    let mut crosswalk_fsm = CrosswalkFsm::new();
    let mut stoplight_state = StoplightState::Red;

    println!(
        "Crosswalk thread started with state {:?}",
        crosswalk_fsm.state
    );

    while let Ok(message) = receiver.recv() {
        match message {
            CrosswalkThreadMessage::Event(event) => match event {
                CrosswalkEvent::TimerTick => {
                    crosswalk_fsm.handle_event(CrosswalkEvent::TimerTick, stoplight_state);
                }
                CrosswalkEvent::ButtonPress => {
                    crosswalk_fsm.handle_event(CrosswalkEvent::ButtonPress, stoplight_state);
                }
                CrosswalkEvent::StoplightStateChange(new_state) => {
                    stoplight_state = new_state;
                    crosswalk_fsm.handle_event(
                        CrosswalkEvent::StoplightStateChange(new_state),
                        stoplight_state,
                    );
                }
            },
        }

        println!("Crosswalk state: {:?}", crosswalk_fsm.state);
    }

    println!("Crosswalk thread exiting");
}

fn timer_thread(
    stoplight_sender: Sender<StoplightThreadMessage>,
    crosswalk_sender: Sender<CrosswalkThreadMessage>,
    total_ticks: u32,
    button_press_tick: Option<u32>,
) {
    println!("Timer thread started");

    for tick in 0..total_ticks {
        println!("\n=== Timer tick {} ===", tick);

        let _ = stoplight_sender.send(StoplightThreadMessage::Event(StoplightEvent::TimerTick));
        let _ = crosswalk_sender.send(CrosswalkThreadMessage::Event(CrosswalkEvent::TimerTick));

        if Some(tick) == button_press_tick {
            let _ =
                crosswalk_sender.send(CrosswalkThreadMessage::Event(CrosswalkEvent::ButtonPress));
        }

        thread::sleep(Duration::from_millis(500));
    }

    println!("Timer thread finished");
}

fn main() {
    let (stoplight_tx, stoplight_rx) = mpsc::channel();
    let (crosswalk_tx, crosswalk_rx) = mpsc::channel();

    let crosswalk_tx_for_stoplight = crosswalk_tx.clone();
    let stoplight_handle = thread::spawn(move || {
        stoplight_thread(stoplight_rx, crosswalk_tx_for_stoplight);
    });

    let crosswalk_handle = thread::spawn(move || {
        crosswalk_thread(crosswalk_rx);
    });

    let timer_stoplight_tx = stoplight_tx.clone();
    let timer_crosswalk_tx = crosswalk_tx.clone();
    let timer_handle = thread::spawn(move || {
        timer_thread(timer_stoplight_tx, timer_crosswalk_tx, 20, Some(3));
    });

    // Drop the original senders in main so threads exit after timer_thread completes.
    drop(stoplight_tx);
    drop(crosswalk_tx);

    timer_handle.join().expect("Timer thread panicked");
    stoplight_handle.join().expect("Stoplight thread panicked");
    crosswalk_handle.join().expect("Crosswalk thread panicked");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stoplight_cycle() {
        let mut fsm = StoplightFsm::new();
        assert_eq!(fsm.state, StoplightState::Red);

        for _ in 0..StoplightFsm::RED_DURATION {
            fsm.handle_event(StoplightEvent::TimerTick);
        }
        assert_eq!(fsm.state, StoplightState::Green);

        for _ in 0..StoplightFsm::GREEN_DURATION {
            fsm.handle_event(StoplightEvent::TimerTick);
        }
        assert_eq!(fsm.state, StoplightState::Yellow);

        for _ in 0..StoplightFsm::YELLOW_DURATION {
            fsm.handle_event(StoplightEvent::TimerTick);
        }
        assert_eq!(fsm.state, StoplightState::Red);
    }

    #[test]
    fn test_crosswalk_button_press_when_stoplight_red() {
        let mut crosswalk_fsm = CrosswalkFsm::new();
        assert_eq!(crosswalk_fsm.state, CrosswalkState::DontWalk);

        crosswalk_fsm.handle_event(CrosswalkEvent::ButtonPress, StoplightState::Red);
        assert_eq!(crosswalk_fsm.state, CrosswalkState::Walk);

        for _ in 0..CrosswalkFsm::WALK_DURATION {
            crosswalk_fsm.handle_event(CrosswalkEvent::TimerTick, StoplightState::Red);
        }
        assert_eq!(crosswalk_fsm.state, CrosswalkState::BlinkingDontWalk);

        for _ in 0..CrosswalkFsm::BLINKING_DURATION {
            crosswalk_fsm.handle_event(CrosswalkEvent::TimerTick, StoplightState::Red);
        }
        assert_eq!(crosswalk_fsm.state, CrosswalkState::DontWalk);
    }

    #[test]
    fn test_crosswalk_button_press_when_stoplight_green_then_red() {
        let mut crosswalk_fsm = CrosswalkFsm::new();

        crosswalk_fsm.handle_event(CrosswalkEvent::ButtonPress, StoplightState::Green);
        assert_eq!(crosswalk_fsm.state, CrosswalkState::DontWalk);
        assert!(crosswalk_fsm.button_pressed_waiting_for_red);

        crosswalk_fsm.handle_event(CrosswalkEvent::TimerTick, StoplightState::Green);
        assert_eq!(crosswalk_fsm.state, CrosswalkState::DontWalk);
        assert!(crosswalk_fsm.button_pressed_waiting_for_red);

        crosswalk_fsm.handle_event(
            CrosswalkEvent::StoplightStateChange(StoplightState::Red),
            StoplightState::Red,
        );
        assert_eq!(crosswalk_fsm.state, CrosswalkState::Walk);
        assert!(!crosswalk_fsm.button_pressed_waiting_for_red);
    }

    #[test]
    fn test_crosswalk_forced_to_dont_walk_if_stoplight_not_red() {
        let mut crosswalk_fsm = CrosswalkFsm::new();

        crosswalk_fsm.handle_event(CrosswalkEvent::ButtonPress, StoplightState::Red);
        assert_eq!(crosswalk_fsm.state, CrosswalkState::Walk);

        crosswalk_fsm.handle_event(
            CrosswalkEvent::StoplightStateChange(StoplightState::Green),
            StoplightState::Green,
        );
        assert_eq!(crosswalk_fsm.state, CrosswalkState::DontWalk);

        crosswalk_fsm.handle_event(CrosswalkEvent::ButtonPress, StoplightState::Red);
        for _ in 0..CrosswalkFsm::WALK_DURATION {
            crosswalk_fsm.handle_event(CrosswalkEvent::TimerTick, StoplightState::Red);
        }
        assert_eq!(crosswalk_fsm.state, CrosswalkState::BlinkingDontWalk);

        crosswalk_fsm.handle_event(
            CrosswalkEvent::StoplightStateChange(StoplightState::Green),
            StoplightState::Green,
        );
        assert_eq!(crosswalk_fsm.state, CrosswalkState::DontWalk);
    }

    #[test]
    fn test_crosswalk_button_press_ignored_if_not_dont_walk() {
        let mut crosswalk_fsm = CrosswalkFsm::new();

        crosswalk_fsm.handle_event(CrosswalkEvent::ButtonPress, StoplightState::Red);
        assert_eq!(crosswalk_fsm.state, CrosswalkState::Walk);
        let current_ticks = crosswalk_fsm.timer_ticks_in_state;

        crosswalk_fsm.handle_event(CrosswalkEvent::ButtonPress, StoplightState::Red);
        assert_eq!(crosswalk_fsm.state, CrosswalkState::Walk);
        assert_eq!(crosswalk_fsm.timer_ticks_in_state, current_ticks);

        for _ in 0..CrosswalkFsm::WALK_DURATION {
            crosswalk_fsm.handle_event(CrosswalkEvent::TimerTick, StoplightState::Red);
        }
        assert_eq!(crosswalk_fsm.state, CrosswalkState::BlinkingDontWalk);
        let blinking_ticks = crosswalk_fsm.timer_ticks_in_state;

        crosswalk_fsm.handle_event(CrosswalkEvent::ButtonPress, StoplightState::Red);
        assert_eq!(crosswalk_fsm.state, CrosswalkState::BlinkingDontWalk);
        assert_eq!(crosswalk_fsm.timer_ticks_in_state, blinking_ticks);
    }
}
