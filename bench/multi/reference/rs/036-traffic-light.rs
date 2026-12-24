#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Light {
    Red,
    Green,
    Yellow,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Event {
    Tick,
    Fault,
    Repair,
}

fn run_light(start: Light, events: &[Event]) -> Light {
    events.iter().fold(start, |light, event| match (event, light) {
        (Event::Tick, Light::Red) => Light::Green,
        (Event::Tick, Light::Green) => Light::Yellow,
        (Event::Tick, Light::Yellow) => Light::Red,
        (Event::Tick, Light::Off) => Light::Off,
        (Event::Fault, _) => Light::Off,
        (Event::Repair, Light::Off) => Light::Red,
        (Event::Repair, l) => l,
    })
}
