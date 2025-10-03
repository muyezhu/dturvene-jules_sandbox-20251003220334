use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;
use std::time::Duration;

// Timer events
#[derive(Debug, Clone)]
enum TimerEvent {
    Tick(u64), // Tick with current time in seconds
}

// Stoplight states
#[derive(Debug, Clone, Copy, PartialEq)]
enum StoplightState {
    Green,
    Yellow,
    Red,
}

// Crosswalk states
#[derive(Debug, Clone, Copy, PartialEq)]
enum CrosswalkState {
    Walk,
    DontWalk,
    Flashing,
}

// Messages from stoplight to crosswalk
#[derive(Debug, Clone)]
enum StoplightToCrosswalk {
    StateChanged(StoplightState),
}

// Messages from crosswalk to stoplight
#[derive(Debug, Clone)]
enum CrosswalkToStoplight {
    RequestCrossing,
    CrossingComplete,
}

// Timer thread - generates timer events at regular intervals
fn timer_thread(
    stoplight_tx: Sender<TimerEvent>,
    crosswalk_tx: Sender<TimerEvent>,
) {
    let mut tick_count = 0u64;
    
    loop {
        thread::sleep(Duration::from_secs(1));
        tick_count += 1;
        
        let event = TimerEvent::Tick(tick_count);
        
        // Send timer events to both state machines
        if stoplight_tx.send(event.clone()).is_err() {
            break;
        }
        if crosswalk_tx.send(event).is_err() {
            break;
        }
        
        println!("[Timer] Tick: {}", tick_count);
    }
}

// Stoplight state machine thread
fn stoplight_thread(
    timer_rx: Receiver<TimerEvent>,
    crosswalk_rx: Receiver<CrosswalkToStoplight>,
    crosswalk_tx: Sender<StoplightToCrosswalk>,
) {
    let mut state = StoplightState::Green;
    let mut state_start_time = 0u64;
    let mut pending_crossing_request = false;
    
    // Durations for each state (in seconds)
    const GREEN_DURATION: u64 = 10;
    const YELLOW_DURATION: u64 = 3;
    const RED_DURATION: u64 = 12;
    
    println!("[Stoplight] Starting in GREEN state");
    
    loop {
        // Check for timer events
        if let Ok(TimerEvent::Tick(current_time)) = timer_rx.try_recv() {
            let elapsed = current_time - state_start_time;
            
            let should_transition = match state {
                StoplightState::Green => {
                    // Transition to yellow if time elapsed or crossing requested
                    elapsed >= GREEN_DURATION || (pending_crossing_request && elapsed >= 3)
                }
                StoplightState::Yellow => elapsed >= YELLOW_DURATION,
                StoplightState::Red => elapsed >= RED_DURATION,
            };
            
            if should_transition {
                // State transition logic
                let new_state = match state {
                    StoplightState::Green => StoplightState::Yellow,
                    StoplightState::Yellow => StoplightState::Red,
                    StoplightState::Red => StoplightState::Green,
                };
                
                state = new_state;
                state_start_time = current_time;
                pending_crossing_request = false;
                
                println!("[Stoplight] State changed to: {:?}", state);
                
                // Notify crosswalk of state change
                if crosswalk_tx.send(StoplightToCrosswalk::StateChanged(state)).is_err() {
                    break;
                }
            }
        }
        
        // Check for crosswalk requests
        if let Ok(msg) = crosswalk_rx.try_recv() {
            match msg {
                CrosswalkToStoplight::RequestCrossing => {
                    println!("[Stoplight] Received crossing request");
                    if state == StoplightState::Green {
                        pending_crossing_request = true;
                    }
                }
                CrosswalkToStoplight::CrossingComplete => {
                    println!("[Stoplight] Crossing complete notification received");
                }
            }
        }
        
        thread::sleep(Duration::from_millis(100));
    }
}

// Crosswalk state machine thread
fn crosswalk_thread(
    timer_rx: Receiver<TimerEvent>,
    stoplight_rx: Receiver<StoplightToCrosswalk>,
    stoplight_tx: Sender<CrosswalkToStoplight>,
) {
    let mut state = CrosswalkState::DontWalk;
    let mut state_start_time = 0u64;
    let mut current_time;
    let mut stoplight_state = StoplightState::Green;
    let mut crossing_requested = false;
    let mut flash_count = 0;
    
    const WALK_DURATION: u64 = 7;
    const FLASH_DURATION: u64 = 3;
    
    println!("[Crosswalk] Starting in DON'T WALK state");
    
    loop {
        // Check for timer events
        if let Ok(TimerEvent::Tick(time)) = timer_rx.try_recv() {
            current_time = time;
            
            // Simulate pedestrian button press every 15 seconds
            if time % 15 == 0 && state == CrosswalkState::DontWalk && !crossing_requested {
                println!("[Crosswalk] Pedestrian button pressed!");
                crossing_requested = true;
                if stoplight_tx.send(CrosswalkToStoplight::RequestCrossing).is_err() {
                    break;
                }
            }
            
            // Handle state transitions
            match state {
                CrosswalkState::Walk => {
                    if current_time - state_start_time >= WALK_DURATION {
                        state = CrosswalkState::Flashing;
                        state_start_time = current_time;
                        flash_count = 0;
                        println!("[Crosswalk] State changed to: FLASHING");
                    }
                }
                CrosswalkState::Flashing => {
                    // Flash every 0.5 seconds (we check every second)
                    flash_count += 1;
                    println!("[Crosswalk] Flashing... ({})", flash_count);
                    
                    if current_time - state_start_time >= FLASH_DURATION {
                        state = CrosswalkState::DontWalk;
                        state_start_time = current_time;
                        println!("[Crosswalk] State changed to: DON'T WALK");
                        
                        // Notify stoplight that crossing is complete
                        if stoplight_tx.send(CrosswalkToStoplight::CrossingComplete).is_err() {
                            break;
                        }
                    }
                }
                CrosswalkState::DontWalk => {
                    // Wait for red light to activate walk signal
                    if stoplight_state == StoplightState::Red && crossing_requested {
                        state = CrosswalkState::Walk;
                        state_start_time = current_time;
                        crossing_requested = false;
                        println!("[Crosswalk] State changed to: WALK");
                    }
                }
            }
        }
        
        // Check for stoplight state changes
        if let Ok(StoplightToCrosswalk::StateChanged(new_state)) = stoplight_rx.try_recv() {
            println!("[Crosswalk] Received stoplight state: {:?}", new_state);
            stoplight_state = new_state;
        }
        
        thread::sleep(Duration::from_millis(100));
    }
}

fn main() {
    println!("=== Traffic Intersection Simulation ===");
    println!("The simulation shows a stoplight and crosswalk system.");
    println!("- Stoplight cycles: Green (10s) -> Yellow (3s) -> Red (12s)");
    println!("- Pedestrian button is automatically pressed every 15 seconds");
    println!("- Crosswalk activates when stoplight is red");
    println!("======================================\n");
    
    // Create channels for inter-thread communication
    let (timer_to_stoplight_tx, timer_to_stoplight_rx) = channel();
    let (timer_to_crosswalk_tx, timer_to_crosswalk_rx) = channel();
    let (crosswalk_to_stoplight_tx, crosswalk_to_stoplight_rx) = channel();
    let (stoplight_to_crosswalk_tx, stoplight_to_crosswalk_rx) = channel();
    
    // Spawn timer thread
    let timer_handle = thread::spawn(move || {
        timer_thread(timer_to_stoplight_tx, timer_to_crosswalk_tx);
    });
    
    // Spawn stoplight thread
    let stoplight_handle = thread::spawn(move || {
        stoplight_thread(
            timer_to_stoplight_rx,
            crosswalk_to_stoplight_rx,
            stoplight_to_crosswalk_tx,
        );
    });
    
    // Spawn crosswalk thread
    let crosswalk_handle = thread::spawn(move || {
        crosswalk_thread(
            timer_to_crosswalk_rx,
            stoplight_to_crosswalk_rx,
            crosswalk_to_stoplight_tx,
        );
    });
    
    // Wait for threads to complete (they run indefinitely in this example)
    timer_handle.join().unwrap();
    stoplight_handle.join().unwrap();
    crosswalk_handle.join().unwrap();
}