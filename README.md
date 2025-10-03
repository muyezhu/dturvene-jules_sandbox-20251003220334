# Traffic Intersection Simulation

A Rust program demonstrating multi-threaded communication using channels to simulate a traffic intersection with synchronized stoplight and crosswalk state machines.

## Overview

The program consists of three threads:

1. **Timer Thread**: Generates timer events every second and broadcasts them to both state machines
2. **Stoplight Thread**: Manages traffic light states (Green → Yellow → Red)
3. **Crosswalk Thread**: Manages pedestrian crossing states (Walk → Flashing → Don't Walk)

## Features

- **Thread Communication**: Uses Rust's `std::sync::mpsc` channels for inter-thread messaging
- **State Machines**: Both stoplight and crosswalk implement proper state transitions
- **Synchronization**: Crosswalk only activates when stoplight is red
- **Automatic Simulation**: Pedestrian button is "pressed" every 15 seconds
- **Request Handling**: Stoplight can respond to crossing requests by shortening green phase

## State Durations

- **Stoplight**:
  - Green: 10 seconds (can be shortened to 3 seconds if crossing requested)
  - Yellow: 3 seconds
  - Red: 12 seconds

- **Crosswalk**:
  - Walk: 7 seconds
  - Flashing: 3 seconds
  - Don't Walk: Until next crossing cycle

## Message Types

- `TimerEvent`: Tick events with current time
- `StoplightToCrosswalk`: State change notifications
- `CrosswalkToStoplight`: Crossing requests and completion notifications

## Running the Program

```bash
cargo run
```

The simulation will run indefinitely, printing state changes and events to the console.

## Example Output

```
[Timer] Tick: 1
[Stoplight] State changed to: Yellow
[Crosswalk] Received stoplight state: Yellow
[Timer] Tick: 15
[Crosswalk] Pedestrian button pressed!
[Stoplight] State changed to: Red
[Crosswalk] State changed to: WALK
```