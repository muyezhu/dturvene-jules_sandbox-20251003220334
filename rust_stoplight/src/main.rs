use std::sync::mpsc;
use std::thread;
use std::time::Duration;

#[derive(Debug, PartialEq, Clone, Copy)]
enum StoplightState {
    Red,
    Green,
    Yellow,
}

#[derive(Debug, PartialEq)]
enum StoplightEvent {
    TimerTick,
}

struct StoplightFsm {
    state: StoplightState,
    timer_ticks_in_state: u32, // Counter for how long we've been in the current state
}

impl StoplightFsm {
    fn new() -> Self {
        StoplightFsm {
            state: StoplightState::Red, // Initial state
            timer_ticks_in_state: 0,
        }
    }

    // Constants for state durations (in TimerTicks)
    const RED_DURATION: u32 = 5;
    const GREEN_DURATION: u32 = 4;
    const YELLOW_DURATION: u32 = 1;

    fn handle_event(&mut self, event: StoplightEvent) {
        match event {
            StoplightEvent::TimerTick => {
                self.timer_ticks_in_state += 1;
                let mut next_state = self.state; // Default to current state

                match self.state {
                    StoplightState::Red => {
                        if self.timer_ticks_in_state >= Self::RED_DURATION {
                            next_state = StoplightState::Green;
                        }
                    }
                    StoplightState::Green => {
                        if self.timer_ticks_in_state >= Self::GREEN_DURATION {
                            next_state = StoplightState::Yellow;
                        }
                    }
                    StoplightState::Yellow => {
                        if self.timer_ticks_in_state >= Self::YELLOW_DURATION {
                            next_state = StoplightState::Red;
                        }
                    }
                }

                if self.state != next_state {
                    println!("Stoplight changing from {:?} to {:?}", self.state, next_state);
                    self.state = next_state;
                    self.timer_ticks_in_state = 0; // Reset timer for new state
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

#[derive(Debug, PartialEq, Clone, Copy)]
enum CrosswalkEvent {
    TimerTick,
    ButtonPress,
}

struct CrosswalkFsm {
    state: CrosswalkState,
    timer_ticks_in_state: u32,
    button_pressed_waiting_for_red: bool, // Flag to remember if button was pressed
}

impl CrosswalkFsm {
    fn new() -> Self {
        CrosswalkFsm {
            state: CrosswalkState::DontWalk,
            timer_ticks_in_state: 0,
            button_pressed_waiting_for_red: false,
        }
    }

    // Constants for state durations
    const WALK_DURATION: u32 = 3; // How long "Walk" stays on
    const BLINKING_DURATION: u32 = 2; // How long "DontWalk" blinks

    fn handle_event(&mut self, event: CrosswalkEvent, stoplight_state: StoplightState) {
        let mut next_state = self.state;
        match event {
            CrosswalkEvent::TimerTick => {
                self.timer_ticks_in_state += 1;
                match self.state {
                    CrosswalkState::Walk => {
                        if self.timer_ticks_in_state >= Self::WALK_DURATION {
                            next_state = CrosswalkState::BlinkingDontWalk;
                        }
                    }
                    CrosswalkState::BlinkingDontWalk => {
                        if self.timer_ticks_in_state >= Self::BLINKING_DURATION {
                            next_state = CrosswalkState::DontWalk;
                        }
                    }
                    CrosswalkState::DontWalk => {
                        // If button was pressed and light is now Red, transition to Walk
                        if self.button_pressed_waiting_for_red && stoplight_state == StoplightState::Red {
                            next_state = CrosswalkState::Walk;
                            self.button_pressed_waiting_for_red = false; // Reset flag
                        }
                    }
                }
            }
            CrosswalkEvent::ButtonPress => {
                println!("Crosswalk button pressed.");
                if self.state == CrosswalkState::DontWalk {
                    if stoplight_state == StoplightState::Red {
                        // If light is already red, transition immediately
                        next_state = CrosswalkState::Walk;
                    } else {
                        // Otherwise, set flag and wait for StoplightIsRed event (or for timer tick when light is red)
                        self.button_pressed_waiting_for_red = true;
                        println!("Crosswalk waiting for stoplight to be Red.");
                    }
                }
                // If already Walk or Blinking, button press is ignored or could reset timer (not implemented here)
            }
        }

        if self.state != next_state {
            println!("Crosswalk changing from {:?} to {:?}", self.state, next_state);
            self.state = next_state;
            self.timer_ticks_in_state = 0; // Reset timer for new state
        } else if event == CrosswalkEvent::TimerTick && self.state == CrosswalkState::DontWalk && self.button_pressed_waiting_for_red && stoplight_state == StoplightState::Red {
            // Special case: TimerTick while waiting for red, and light is now red
             println!("Crosswalk changing from {:?} to {:?}", self.state, CrosswalkState::Walk);
            self.state = CrosswalkState::Walk;
            self.timer_ticks_in_state = 0;
            self.button_pressed_waiting_for_red = false;
        }
    }
}

fn main() {
    // --- Channel Setup ---
    // Timer -> Stoplight
    let (timer_to_stoplight_tx, timer_to_stoplight_rx) = mpsc::channel::<StoplightEvent>();

    // Timer -> Crosswalk
    let (timer_to_crosswalk_tx, timer_to_crosswalk_rx) = mpsc::channel::<CrosswalkEvent>();

    // Stoplight -> Crosswalk (to broadcast its state)
    // We use a broadcast channel for this because the crosswalk needs the *latest* state, not a queue of old states.
    // However, for simplicity with std::sync::mpsc, we'll send a message every time the state changes.
    // A more advanced solution might use `tokio::sync::broadcast` or a shared `Arc<Mutex<>>`.
    let (stoplight_to_crosswalk_tx, stoplight_to_crosswalk_rx) = mpsc::channel::<StoplightState>();

    // Main thread (for simulating button press) -> Crosswalk
    let (button_to_crosswalk_tx, button_to_crosswalk_rx) = mpsc::channel::<CrosswalkEvent>();

    println!("Channels created. Spawning threads...");

    // --- Timer Thread ---
    let timer_thread = thread::spawn(move || {
        println!("Timer thread started.");
        loop {
            // Send a tick to the stoplight FSM
            if timer_to_stoplight_tx.send(StoplightEvent::TimerTick).is_err() {
                println!("Timer thread: Stoplight receiver has disconnected. Shutting down.");
                break;
            }

            // Send a tick to the crosswalk FSM
            if timer_to_crosswalk_tx.send(CrosswalkEvent::TimerTick).is_err() {
                println!("Timer thread: Crosswalk receiver has disconnected. Shutting down.");
                break;
            }

            thread::sleep(Duration::from_secs(1));
        }
    });

    // --- Stoplight Thread ---
    let stoplight_thread = thread::spawn(move || {
        println!("Stoplight thread started.");
        let mut fsm = StoplightFsm::new();
        println!("Initial Stoplight State: {:?}", fsm.state);

        // Send initial state
        stoplight_to_crosswalk_tx.send(fsm.state).unwrap();

        for event in timer_to_stoplight_rx {
            fsm.handle_event(event);
            println!("Stoplight is now: {:?}", fsm.state);

            // Broadcast the new state to the crosswalk thread
            if stoplight_to_crosswalk_tx.send(fsm.state).is_err() {
                println!("Stoplight thread: Crosswalk receiver has disconnected. Shutting down.");
                break;
            }
        }
        }
    });

    // --- Crosswalk Thread ---
    let crosswalk_thread = thread::spawn(move || {
        println!("Crosswalk thread started.");
        let mut fsm = CrosswalkFsm::new();
        // The crosswalk needs to know the stoplight's state. It will be received from the channel.
        let mut stoplight_state = stoplight_to_crosswalk_rx.recv().unwrap_or(StoplightState::Red);
        println!("Initial Crosswalk State: {:?}, synchronized with Stoplight: {:?}", fsm.state, stoplight_state);

        loop {
            // Use non-blocking `try_recv` to check all channels without stopping.
            // 1. Check for stoplight state updates (highest priority)
            if let Ok(new_state) = stoplight_to_crosswalk_rx.try_recv() {
                if stoplight_state != new_state {
                    println!("Crosswalk received new stoplight state: {:?}", new_state);
                    stoplight_state = new_state;
                    // If the light is no longer red, the crosswalk must immediately become DontWalk.
                    if stoplight_state != StoplightState::Red {
                        if fsm.state == CrosswalkState::Walk || fsm.state == CrosswalkState::BlinkingDontWalk {
                             println!("Stoplight is no longer Red, forcing Crosswalk to DontWalk.");
                             fsm.state = CrosswalkState::DontWalk;
                             fsm.timer_ticks_in_state = 0;
                             fsm.button_pressed_waiting_for_red = false; // Cancel any pending request
                             println!("Crosswalk is now: {:?}", fsm.state);
                        }
                    }
                }
            }

            // 2. Check for button presses
            if let Ok(event) = button_to_crosswalk_rx.try_recv() {
                fsm.handle_event(event, stoplight_state);
                println!("Crosswalk is now: {:?}", fsm.state);
            }

            // 3. Check for timer ticks
            if let Ok(event) = timer_to_crosswalk_rx.try_recv() {
                fsm.handle_event(event, stoplight_state);
                println!("Crosswalk is now: {:?}", fsm.state);
            }
            
            // Add a small sleep to prevent the loop from spinning too fast and consuming 100% CPU.
            thread::sleep(Duration::from_millis(50));
        }
    });

    // --- Main Thread: Simulation Control ---
    println!("Main thread: Simulation will run for 20 seconds.");
    println!("Main thread: Simulating a crosswalk button press in 3 seconds...");
    thread::sleep(Duration::from_secs(3));
    
    button_to_crosswalk_tx.send(CrosswalkEvent::ButtonPress).unwrap();
    println!("Main thread: Sent ButtonPress event to crosswalk thread.");

    // Let the simulation run for a while longer
    thread::sleep(Duration::from_secs(17));

    // The program will now exit. In a real application, you'd want a graceful
    // shutdown signal for all threads and to `.join()` them. For this simulation,
    // abruptly ending after a set time is sufficient to observe the behavior.
    println!("Main thread: Simulation finished.");

    // Note: The spawned threads are daemon-like and will be terminated when the main thread exits.
    // To wait for them to finish, you would uncomment the following lines:
    // timer_thread.join().unwrap();
    // stoplight_thread.join().unwrap();
    // crosswalk_thread.join().unwrap();
}