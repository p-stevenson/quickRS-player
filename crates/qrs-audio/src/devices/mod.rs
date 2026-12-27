//! Which devices to use, and keeping it right as devices come and go.
//!
//! The devices are the user's to pick: nothing is opened that wasn't chosen, and nothing takes the place of a chosen
//! device that isn't there. `plan` turns the choices (a device / off / not chosen yet, for input and output, and the
//! guitar's channel) into an engine route. `Audio` runs it: it opens the engine on that route, watches for devices
//! being plugged in or out (a chosen one that comes back is opened again), and reports what happened.

pub mod rank;
pub mod rs_setup;

use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crossbeam_channel::{Receiver, Sender, unbounded};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

use crate::backend::{self, Backend, BufferSize, DeviceEvent, DeviceInfo};
use crate::engine::{Engine, Event, InputRoute, Route};
use crate::rt::NO_CHANNEL;
use rank::{RankedInput, rank_inputs};

/// A device the user picked (matched by id, then by name, so it's found again after a driver update).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DevicePref {
    pub backend: Backend,
    pub id: String,
    pub name: String,
}

impl DevicePref {
    pub fn of(d: &DeviceInfo) -> DevicePref {
        DevicePref {
            backend: d.id.backend,
            id: d.id.id.clone(),
            name: d.name.clone(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "lowercase")]
pub enum Choice {
    /// Not chosen yet: nothing is opened. (config.json's "auto", which used to pick a device by itself: a file from
    /// before asks for a choice.)
    #[default]
    #[serde(rename = "auto")]
    Unset,
    Device(DevicePref),
    /// No input / no sound.
    Off,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioPrefs {
    pub input: Choice,
    /// The guitar channel (0-based; -1 mixes a two-channel input's); None: not chosen yet, nothing is listened to.
    pub channel: Option<i32>,
    pub output: Choice,
    /// WASAPI exclusive mode (lowest latency; other programs go quiet meanwhile).
    pub exclusive: bool,
    /// Buffer in frames (ASIO / exclusive WASAPI); None = the driver's or device's default.
    pub buffer: Option<u32>,
}

impl AudioPrefs {
    /// Whether the input or the output hasn't been chosen yet ("none" is a choice).
    pub fn unset(&self) -> bool {
        self.input == Choice::Unset || self.output == Choice::Unset
    }
}

/// What `plan` decided, and why.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub route: Route,
    pub input: Option<RankedInput>,
    pub output: Option<DeviceInfo>,
    /// What's in the way of the chosen input, or output, in plain words ("Line (NUX Audio) isn't connected...").
    pub input_note: Option<String>,
    pub output_note: Option<String>,
}

impl Plan {
    /// An input is open but which of its channels the guitar is on hasn't been chosen.
    pub fn needs_channel(&self) -> bool {
        self.route.input.as_ref().is_some_and(|i| i.channel == NO_CHANNEL)
    }
}

fn find<'a>(devices: &'a [DeviceInfo], p: &DevicePref, input: bool) -> Option<&'a DeviceInfo> {
    let ok = |d: &&DeviceInfo| {
        if input {
            d.input_channels > 0
        } else {
            d.output_channels > 0
        }
    };
    devices
        .iter()
        .filter(ok)
        .find(|d| d.id.backend == p.backend && d.id.id == p.id)
        .or_else(|| {
            devices
                .iter()
                .filter(ok)
                .find(|d| d.id.backend == p.backend && d.name == p.name)
        })
}

/// The channel to listen to on an input with `count` channels: the one chosen. Every channel mixed only counts on a
/// two-channel input: an interface with more has loopback channels among them (what the computer plays), and mixing
/// those into a guitar that's heard is a feedback loop.
fn channel_for(chosen: Option<i32>, count: u16) -> i32 {
    match chosen {
        _ if count == 1 => 0,
        Some(c) if c >= 0 => c,
        Some(-1) if count == 2 => -1,
        _ => NO_CHANNEL,
    }
}

/// The route for these preferences and devices.
pub fn plan(prefs: &AudioPrefs, devices: &[DeviceInfo]) -> Plan {
    let gone = |p: &DevicePref| Some(format!("{} isn't connected: waiting for it", p.name));
    let (mut input, mut input_note) = match &prefs.input {
        Choice::Off | Choice::Unset => (None, None),
        Choice::Device(p) => match find(devices, p, true) {
            Some(d) => (
                rank_inputs(devices).into_iter().find(|r| r.device.id == d.id),
                None,
            ),
            None => (None, gone(p)),
        },
    };
    let (output, output_note) = match &prefs.output {
        Choice::Off | Choice::Unset => (None, None),
        Choice::Device(p) => match find(devices, p, false) {
            Some(d) => (Some(d.clone()), None),
            None => (None, gone(p)),
        },
    };
    // only one ASIO driver can run: an ASIO output with a different ASIO input can't work
    if let (Some(i), Some(o)) = (&input, &output)
        && i.device.id.backend == Backend::Asio
        && o.id.backend == Backend::Asio
        && i.device.id != o.id
    {
        input_note = Some(format!(
            "only one ASIO driver can run at a time: {} can't be used with {}",
            i.device.name, o.name
        ));
        input = None;
    }
    let route = Route {
        input: input.as_ref().map(|i| InputRoute {
            device: i.device.id.clone(),
            channel: channel_for(prefs.channel, i.device.input_channels),
        }),
        output: output.as_ref().map(|o| o.id.clone()),
        exclusive: prefs.exclusive,
        buffer: prefs.buffer.map(BufferSize::Frames).unwrap_or_default(),
        base_channel: 0,
    };
    Plan {
        route,
        input,
        output,
        input_note,
        output_note,
    }
}

/// What the app may want to tell the user.
#[derive(Clone, Debug, PartialEq)]
pub enum AudioEvent {
    Engine(Event),
    /// The device list changed (plugged in / out).
    DevicesChanged,
    /// A chosen device came back or went, and the route changed with it: what's in use now.
    Switched {
        input: Option<String>,
        output: Option<String>,
    },
}

struct State {
    prefs: AudioPrefs,
    devices: Vec<DeviceInfo>,
    plan: Plan,
    /// The first listing and route are done (`Audio::start`).
    ready: bool,
}

pub struct Audio {
    pub engine: Arc<Engine>,
    state: Arc<Mutex<State>>,
    tx: Sender<Msg>,
    events: Receiver<AudioEvent>,
    thread: Option<JoinHandle<()>>,
}

enum Msg {
    Prefs(AudioPrefs),
    Rescan,
    Stop,
}

/// Devices, refreshing ASIO only when no ASIO stream is running (loading another ASIO driver can disturb it).
fn scan(previous: &[DeviceInfo], asio_busy: bool) -> Vec<DeviceInfo> {
    let mut list = backend::enumerate_except(if asio_busy { Some(Backend::Asio) } else { None });
    if asio_busy {
        list.extend(previous.iter().filter(|d| d.id.backend == Backend::Asio).cloned());
    }
    list
}

/// The devices as they are now. `state` isn't held while they're listed: a driver or Windows' audio service can take
/// seconds to answer, and the app reads `state` every frame. (Only the manager's thread, which calls this, changes
/// the devices and the plan.)
fn scan_again(state: &Mutex<State>) -> Vec<DeviceInfo> {
    let (previous, busy) = {
        let s = state.lock();
        (s.devices.clone(), route_uses_asio(&s.plan.route))
    };
    let t0 = Instant::now();
    let devices = scan(&previous, busy);
    if t0.elapsed() > Duration::from_secs(1) {
        log::warn!(
            "audio: listing the devices took {:.1} s",
            t0.elapsed().as_secs_f64()
        );
    }
    devices
}

impl Audio {
    /// Start on the devices chosen. It returns at once: the devices are listed and the route
    /// opened on the device manager's thread, which says `DevicesChanged` when they are (P54.8, D233: listing the
    /// ASIO drivers loads each in a helper process, seconds with a slow or busy driver, and the app's window
    /// waited for it). Until then there are no devices and no route.
    pub fn start(prefs: AudioPrefs) -> Audio {
        let engine = Arc::new(Engine::new());
        let state = Arc::new(Mutex::new(State {
            prefs,
            devices: Vec::new(),
            plan: Plan::default(),
            ready: false,
        }));
        let (tx, rx) = unbounded();
        let (ev_tx, ev_rx) = unbounded();
        let (e2, s2) = (engine.clone(), state.clone());
        let thread = std::thread::Builder::new()
            .name("qrs-devices".into())
            .spawn(move || manager(e2, s2, rx, ev_tx))
            .expect("spawn device manager");
        Audio {
            engine,
            state,
            tx,
            events: ev_rx,
            thread: Some(thread),
        }
    }

    pub fn prefs(&self) -> AudioPrefs {
        self.state.lock().prefs.clone()
    }

    /// Whether the devices have been listed and the route opened (it's done on the device manager's thread).
    pub fn ready(&self) -> bool {
        self.state.lock().ready
    }

    /// Wait (up to `timeout`) until `ready` (the command line's tools, which use the route straight away).
    pub fn wait_ready(&self, timeout: Duration) -> bool {
        let t0 = Instant::now();
        while !self.ready() {
            if t0.elapsed() > timeout {
                return false;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        true
    }

    /// New preferences: re-plan and reopen if the route changes.
    pub fn set_prefs(&self, p: AudioPrefs) {
        let _ = self.tx.send(Msg::Prefs(p));
    }

    pub fn rescan(&self) {
        let _ = self.tx.send(Msg::Rescan);
    }

    pub fn devices(&self) -> Vec<DeviceInfo> {
        self.state.lock().devices.clone()
    }

    pub fn ranked_inputs(&self) -> Vec<RankedInput> {
        rank_inputs(&self.state.lock().devices)
    }

    pub fn outputs(&self) -> Vec<DeviceInfo> {
        self.state
            .lock()
            .devices
            .iter()
            .filter(|d| d.output_channels > 0)
            .cloned()
            .collect()
    }

    pub fn plan(&self) -> Plan {
        self.state.lock().plan.clone()
    }

    pub fn events(&self) -> Vec<AudioEvent> {
        self.events.try_iter().collect()
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        let _ = self.tx.send(Msg::Stop);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn apply(engine: &Engine, s: &mut State, events: &Sender<AudioEvent>, announce: bool) {
    let p = plan(&s.prefs, &s.devices);
    if p.route != s.plan.route {
        if same_but_channel(&p.route, &s.plan.route) {
            // only the guitar channel changed: no need to reopen anything
            engine.set_channel(p.route.input.as_ref().map(|i| i.channel).unwrap_or(0));
        } else {
            engine.open(p.route.clone());
            if announce {
                let _ = events.send(AudioEvent::Switched {
                    input: p.input.as_ref().map(|i| i.device.label()),
                    output: p.output.as_ref().map(|o| o.label()),
                });
            }
        }
    }
    s.plan = p;
}

fn manager(engine: Arc<Engine>, state: Arc<Mutex<State>>, rx: Receiver<Msg>, events: Sender<AudioEvent>) {
    #[cfg(windows)]
    crate::backend::wasapi::com_init();
    let (dev_tx, dev_rx) = unbounded::<DeviceEvent>();
    #[cfg(windows)]
    let _watcher = crate::backend::wasapi::watch(dev_tx.clone());
    let _ = &dev_tx;
    let mut pending_since: Option<Instant> = None;
    let mut last_poll = Instant::now();
    let mut asio_names = backend::asio_driver_names();
    // the first listing and route (`Audio::start`): the lock isn't held while the devices are listed
    let devices = scan(&[], false);
    {
        let mut s = state.lock();
        s.devices = devices;
        s.plan = plan(&s.prefs, &s.devices);
        engine.open(s.plan.route.clone());
        s.ready = true;
    }
    let _ = events.send(AudioEvent::DevicesChanged);
    loop {
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(Msg::Stop) => return,
            Ok(Msg::Prefs(p)) => {
                let mut s = state.lock();
                s.prefs = p;
                apply(&engine, &mut s, &events, false);
            }
            Ok(Msg::Rescan) => {
                let devices = scan_again(&state);
                let mut s = state.lock();
                s.devices = devices;
                apply(&engine, &mut s, &events, false);
                let _ = events.send(AudioEvent::DevicesChanged);
            }
            Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
            Err(_) => return,
        }
        for ev in engine.events() {
            let _ = events.send(AudioEvent::Engine(ev));
        }
        // device notifications: wait for them to settle (a USB device brings several endpoints at once)
        let mut got = false;
        while dev_rx.try_recv().is_ok() {
            got = true;
        }
        if got {
            pending_since = Some(Instant::now());
        }
        // ASIO doesn't notify: look at the installed drivers now and then (in the registry: listing the devices
        // would load every driver). An interface's own endpoints come and go with WASAPI notifications above.
        if last_poll.elapsed() > Duration::from_secs(5) {
            last_poll = Instant::now();
            let names = backend::asio_driver_names();
            if names != asio_names {
                asio_names = names;
                pending_since = Some(Instant::now());
            }
        }
        if pending_since.is_some_and(|t| t.elapsed() > Duration::from_millis(600)) {
            pending_since = None;
            let devices = scan_again(&state);
            let mut s = state.lock();
            s.devices = devices;
            apply(&engine, &mut s, &events, true);
            let _ = events.send(AudioEvent::DevicesChanged);
        }
    }
}

/// The same devices and settings, only another input channel.
fn same_but_channel(a: &Route, b: &Route) -> bool {
    match (&a.input, &b.input) {
        (Some(x), Some(y)) if x.device == y.device => {
            let mut a = a.clone();
            if let Some(i) = a.input.as_mut() {
                i.channel = y.channel;
            }
            a == *b
        }
        _ => false,
    }
}

fn route_uses_asio(r: &Route) -> bool {
    r.input
        .as_ref()
        .is_some_and(|i| i.device.backend == Backend::Asio)
        || r.output.as_ref().is_some_and(|o| o.backend == Backend::Asio)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::{Bus, DeviceId, Hardware};

    fn dev(backend: Backend, name: &str, ins: u16, outs: u16, default_out: bool, bus: Bus) -> DeviceInfo {
        DeviceInfo {
            id: DeviceId {
                backend,
                id: format!("id:{name}"),
            },
            name: name.into(),
            input_channels: ins,
            output_channels: outs,
            input_channel_names: vec![],
            default_rate: 48000,
            is_default_input: false,
            is_default_output: default_out,
            hardware: Hardware {
                bus,
                adapter_name: name.into(),
                ..Default::default()
            },
        }
    }

    fn owner() -> Vec<DeviceInfo> {
        vec![
            dev(Backend::Wasapi, "Line (NUX Audio)", 2, 0, false, Bus::Usb),
            dev(
                Backend::Wasapi,
                "Microphone (Anker PowerConf C200)",
                2,
                0,
                false,
                Bus::Usb,
            ),
            dev(
                Backend::Wasapi,
                "Speakers (Realtek(R) Audio)",
                0,
                2,
                true,
                Bus::Pci,
            ),
            dev(Backend::Wasapi, "Speakers (NUX Audio)", 0, 2, false, Bus::Usb),
            dev(Backend::Asio, "NUX Audio", 2, 2, false, Bus::Unknown),
        ]
    }

    fn on(backend: Backend, name: &str) -> Choice {
        Choice::Device(DevicePref {
            backend,
            id: format!("id:{name}"),
            name: name.into(),
        })
    }

    fn nux(channel: Option<i32>) -> AudioPrefs {
        AudioPrefs {
            input: on(Backend::Asio, "NUX Audio"),
            channel,
            output: on(Backend::Asio, "NUX Audio"),
            ..Default::default()
        }
    }

    #[test]
    fn nothing_is_opened_until_it_is_chosen() {
        let p = plan(&AudioPrefs::default(), &owner());
        assert_eq!(p, Plan::default());
        assert!(AudioPrefs::default().unset());
        // an input chosen on its own leaves the output alone, and the other way round
        let input = AudioPrefs {
            output: Choice::Unset,
            ..nux(Some(0))
        };
        assert!(plan(&input, &owner()).output.is_none() && input.unset());
        let output = AudioPrefs {
            input: Choice::Unset,
            ..nux(Some(0))
        };
        assert!(plan(&output, &owner()).input.is_none() && output.unset());
        assert!(!nux(None).unset());
    }

    #[test]
    fn the_channel_is_the_one_chosen_and_never_a_guess() {
        let ch = |c, n| {
            let mut d = owner();
            d.iter_mut()
                .filter(|d| d.id.backend == Backend::Asio)
                .for_each(|d| d.input_channels = n);
            let p = plan(&nux(c), &d);
            (p.route.input.as_ref().unwrap().channel, p.needs_channel())
        };
        assert_eq!(ch(None, 2), (NO_CHANNEL, true));
        assert_eq!(ch(Some(0), 2), (0, false));
        assert_eq!(ch(Some(5), 8), (5, false));
        // one channel: nothing to choose
        assert_eq!(ch(None, 1), (0, false));
        // every channel mixed: two channels only (more have the computer's own sound among them)
        assert_eq!(ch(Some(-1), 2), (-1, false));
        assert_eq!(ch(Some(-1), 4), (NO_CHANNEL, true));
    }

    #[test]
    fn nothing_takes_the_place_of_a_device_that_isnt_there() {
        let gone = on(Backend::Wasapi, "Focusrite USB");
        let prefs = AudioPrefs {
            input: gone.clone(),
            channel: Some(0),
            output: gone,
            ..Default::default()
        };
        let p = plan(&prefs, &owner());
        assert!(p.route.input.is_none() && p.route.output.is_none());
        assert!(p.input_note.unwrap().contains("isn't connected"));
        assert!(p.output_note.unwrap().contains("isn't connected"));
        // it's back: used again
        let mut all = owner();
        all.push(dev(Backend::Wasapi, "Focusrite USB", 2, 2, false, Bus::Usb));
        let p = plan(&prefs, &all);
        assert!(p.route.input.is_some() && p.route.output.is_some());
    }

    /// A name that only another kind of driver has isn't the device chosen.
    #[test]
    fn a_device_is_found_by_name_on_its_own_backend_only() {
        let mut prefs = nux(Some(0));
        let renamed = |b| {
            Choice::Device(DevicePref {
                backend: b,
                id: "old".into(),
                name: "NUX Audio".into(),
            })
        };
        prefs.input = renamed(Backend::Asio);
        assert!(plan(&prefs, &owner()).input.is_some());
        prefs.input = renamed(Backend::Wasapi);
        assert!(plan(&prefs, &owner()).input.is_none());
    }

    #[test]
    fn two_asio_drivers_cant_run_at_once() {
        let mut all = owner();
        all.push(dev(Backend::Asio, "Other", 2, 2, false, Bus::Unknown));
        let prefs = AudioPrefs {
            output: on(Backend::Asio, "Other"),
            ..nux(Some(0))
        };
        let p = plan(&prefs, &all);
        assert!(p.input.is_none() && p.output.is_some());
        assert!(p.input_note.unwrap().contains("only one ASIO driver"));
    }

    #[test]
    fn off_means_off() {
        let prefs = AudioPrefs {
            input: Choice::Off,
            output: Choice::Off,
            ..Default::default()
        };
        let p = plan(&prefs, &owner());
        assert!(p.route.input.is_none() && p.route.output.is_none() && !prefs.unset());
    }

    #[test]
    fn a_channel_change_is_not_a_new_route() {
        let a = plan(&nux(Some(0)), &owner()).route;
        let b = plan(&nux(Some(1)), &owner()).route;
        assert!(a != b && same_but_channel(&b, &a));
        let mut c = b.clone();
        c.exclusive = true;
        assert!(!same_but_channel(&c, &a));
        assert!(!same_but_channel(&Route::default(), &a));
    }

    #[test]
    fn prefs_roundtrip_json() {
        let prefs = nux(Some(1));
        let j = serde_json::to_string(&prefs).unwrap();
        assert!(j.contains("\"mode\":\"device\""));
        let back: AudioPrefs = serde_json::from_str(&j).unwrap();
        assert_eq!(back, prefs);
        let partial: AudioPrefs = serde_json::from_str("{\"exclusive\": true}").unwrap();
        assert!(partial.exclusive && partial.input == Choice::Unset);
        // a config.json from when devices were picked by themselves: still to choose
        let old: AudioPrefs = serde_json::from_str(
            r#"{"input": {"mode": "auto"}, "output": {"mode": "auto"}, "output_follows_input": true}"#,
        )
        .unwrap();
        assert_eq!(old, AudioPrefs::default());
    }
}
