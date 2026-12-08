use std::cell::RefCell;
use std::ops::Deref;
use std::rc::Rc;

use anyhow::{Result, anyhow, bail};
use libpulse_binding as pulse;
use libpulse_binding::callbacks::ListResult;
use libpulse_binding::context::introspect::{SinkInfo, SourceInfo};
use libpulse_binding::context::{Context, FlagSet, State};
use libpulse_binding::mainloop::standard::{IterateResult, Mainloop};
use libpulse_binding::proplist::Proplist;
use log::warn;

pub(crate) struct PulseAudioConfiguration;
pub struct PulseRuntime {
    main_loop: Rc<RefCell<Mainloop>>,
    context: Rc<RefCell<Context>>,
}

impl PulseRuntime {
    fn connect() -> Result<Self> {
        // Connect to the PulseAudio Server..
        let app_name: &str = env!("CARGO_PKG_NAME");

        let mut proplist =
            Proplist::new().ok_or_else(|| anyhow!("Failed to create PulseAudio proplist"))?;
        proplist
            .set_str(pulse::proplist::properties::APPLICATION_NAME, app_name)
            .map_err(|_| anyhow!("Failed to set PulseAudio application name"))?;

        let main_loop =
            Rc::new(RefCell::new(Mainloop::new().ok_or_else(|| {
                anyhow!("Failed to create PulseAudio mainloop")
            })?));
        let context = Rc::new(RefCell::new(
            Context::new_with_proplist(main_loop.borrow().deref(), app_name, &proplist)
                .ok_or_else(|| anyhow!("Unable to create PulseAudio context"))?,
        ));

        context
            .borrow_mut()
            .connect(None, FlagSet::NOFLAGS, None)
            .map_err(|e| anyhow!("Failed to connect PulseAudio context: {e}"))?;

        // Construct PulseRuntime immediately so Drop always disconnects context on early Err.
        let runtime = PulseRuntime { main_loop, context };

        loop {
            match runtime.main_loop.borrow_mut().iterate(true) {
                IterateResult::Success(_) => {}
                IterateResult::Quit(_) | IterateResult::Err(_) => {
                    bail!("Failed to iterate PulseAudio mainloop while connecting");
                }
            }

            match runtime.context.borrow().get_state() {
                State::Unconnected
                | State::Connecting
                | State::Authorizing
                | State::SettingName => {}
                State::Ready => {
                    break;
                }
                State::Failed | State::Terminated => {
                    bail!("PulseAudio connection failed or terminated");
                }
            }
        }

        // At this point, we're connected and ready to go :)
        Ok(runtime)
    }

    fn disconnect(&self) {
        self.context.borrow_mut().disconnect();
    }
}

impl Drop for PulseRuntime {
    fn drop(&mut self) {
        // We need to disconnect our context before we go out of scope, otherwise we'll
        // segfault when libpulse tries to drop.
        self.context.borrow_mut().disconnect();
    }
}

impl PulseAudioConfiguration {
    pub(crate) fn get_outputs() -> Vec<String> {
        let pulse = match PulseRuntime::connect() {
            Ok(pulse) => pulse,
            Err(e) => {
                warn!("PulseAudio output discovery unavailable: {e}");
                return Vec::new();
            }
        };

        let found: Vec<String> = vec![];
        let wrapped = Rc::new(RefCell::new(found));
        let insider = wrapped.clone();

        let op = {
            pulse.context.borrow_mut().introspect().get_sink_info_list(
                move |sink_list: ListResult<&SinkInfo>| {
                    if let ListResult::Item(item) = sink_list
                        && let Some(name) = &item.name
                    {
                        insider.borrow_mut().push(name.to_string());
                    }
                },
            )
        };

        // Block here until the above closure has completed..
        while op.get_state() == pulse::operation::State::Running {
            match pulse.main_loop.borrow_mut().iterate(true) {
                IterateResult::Success(_) => {}
                IterateResult::Quit(_) | IterateResult::Err(_) => break,
            }
        }

        pulse.disconnect();

        wrapped.deref().borrow().clone()
    }

    pub(crate) fn get_inputs() -> Vec<String> {
        let pulse = match PulseRuntime::connect() {
            Ok(pulse) => pulse,
            Err(e) => {
                warn!("PulseAudio input discovery unavailable: {e}");
                return Vec::new();
            }
        };

        // Basically identical to the above, except getting the Sources..
        let found: Vec<String> = vec![];
        let wrapped = Rc::new(RefCell::new(found));
        let insider = wrapped.clone();

        let op = {
            pulse
                .context
                .borrow_mut()
                .introspect()
                .get_source_info_list(
                    move |source_list: ListResult<&SourceInfo>| match source_list {
                        ListResult::Item(item) => {
                            if let Some(name) = &item.name {
                                insider.borrow_mut().push(name.to_string());
                            }
                        }
                        ListResult::End => {}
                        ListResult::Error => {}
                    },
                )
        };

        // Block here until the above closure has completed..
        while op.get_state() == pulse::operation::State::Running {
            match pulse.main_loop.borrow_mut().iterate(true) {
                IterateResult::Success(_) => {}
                IterateResult::Quit(_) | IterateResult::Err(_) => break,
            }
        }

        pulse.disconnect();

        wrapped.deref().borrow().clone()
    }
}
