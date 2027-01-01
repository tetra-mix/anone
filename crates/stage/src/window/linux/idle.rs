//! How long the person has done nothing, by ext-idle-notify. Wayland tells no more than when they stop and when they go on.

use std::{
    sync::{Arc, Mutex},
    sync::{
        OnceLock,
        mpsc::{self, RecvTimeoutError},
    },
    time::{Duration, Instant},
};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_registry::WlRegistry, wl_seat::WlSeat},
};
use wayland_protocols::ext::idle_notify::v1::client::{
    ext_idle_notification_v1::{Event, ExtIdleNotificationV1},
    ext_idle_notifier_v1::ExtIdleNotifierV1,
};

/// Less than that counts as doing something.
const PAUSE: Duration = Duration::from_secs(1);
/// Longer than that is no answer.
const ANSWERS: Duration = Duration::from_millis(500);

/// Since when the person does nothing. None: they do something.
type Rest = Arc<Mutex<Option<Instant>>>;

struct Listener(Rest);

impl Dispatch<ExtIdleNotificationV1, ()> for Listener {
    fn event(state: &mut Self, _: &ExtIdleNotificationV1, event: Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        *state.0.lock().unwrap() = match event {
            Event::Idled => Instant::now().checked_sub(PAUSE),
            _ => None,
        };
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for Listener {
    fn event(
        _: &mut Self,
        _: &WlRegistry,
        _: <WlRegistry as Proxy>::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

delegate_noop!(Listener: ignore WlSeat);
delegate_noop!(Listener: ExtIdleNotifierV1);

/// None where the system does not tell.
pub fn idle() -> Option<Duration> {
    static REST: OnceLock<Option<Rest>> = OnceLock::new();
    let rest = REST.get_or_init(listen).as_ref()?;
    Some(rest.lock().unwrap().map_or(Duration::ZERO, |since| since.elapsed()))
}

/// With a connection and a thread of its own, so that it does not get in the way of GTK.
fn listen() -> Option<Rest> {
    let rest = Rest::default();
    let (ready, is_ready) = mpsc::channel();
    let listener = Listener(rest.clone());
    let listens = move || {
        let begin = || {
            let connection = Connection::connect_to_env().ok()?;
            let (globals, queue) = registry_queue_init::<Listener>(&connection).ok()?;
            let handle = queue.handle();
            // The first version takes a film for someone who does something, and so do the other systems.
            let notifier: ExtIdleNotifierV1 = globals.bind(&handle, 1..=1, ()).ok()?;
            let seat: WlSeat = globals.bind(&handle, 1..=1, ()).ok()?;
            notifier.get_idle_notification(PAUSE.as_millis() as u32, &seat, &handle, ());
            Some(queue)
        };
        let begun = begin();
        let _ = ready.send(begun.is_some());
        let (Some(mut queue), mut listener) = (begun, listener) else { return };
        while queue.blocking_dispatch(&mut listener).is_ok() {}
    };
    std::thread::Builder::new().name("idle".into()).spawn(listens).ok()?;
    match is_ready.recv_timeout(ANSWERS) {
        Ok(true) => Some(rest),
        Ok(false) | Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => None,
    }
}

/// Whether the desktop has layers. GTK cannot be asked before it runs, and then it is too late to run it in another way.
pub fn has_layers() -> bool {
    let look = || {
        let connection = Connection::connect_to_env().ok()?;
        let (globals, _queue) = registry_queue_init::<Listener>(&connection).ok()?;
        Some(globals.contents().with_list(|all| all.iter().any(|global| global.interface == "zwlr_layer_shell_v1")))
    };
    look().unwrap_or(false)
}
