//! Serialized device-configuration reads and writes.
//!
//! The loop thread is the only thread that talks to the dongle, so a
//! config transfer runs there: [`EngineHandle`] methods queue a
//! [`ConfigReq`] and the runner executes it between ticks (see
//! `runner::Runner::drain_commands`), which pauses `0x88` streaming
//! for the duration of the transfer. [`execute_config_req`] holds
//! the guard logic — preview mode and disabled writes are rejected
//! before the device is ever touched — and performs the `ConfigIo`
//! calls itself, so the whole path is testable against an in-memory
//! mock without opening hardware.

use std::fmt;
use std::sync::mpsc;
use std::time::Duration;

use aula_proto::ColorTable;
use aula_proto::Keymap;
use aula_proto::Layer;
use aula_proto::LedBlock;
use aula_proto::RgbTable;

/// The keyboard's stored configuration: the LED settings block, both
/// keymap layers, the per-key color table (group 0) and the RGB
/// palette table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeviceConfig {
    pub led: LedBlock,
    pub normal_layer: Keymap,
    pub fn_layer: Keymap,
    pub colors: ColorTable,
    pub palette: RgbTable,
}

/// Why a device-config operation did not complete.
#[derive(Debug)]
pub enum DeviceOpError {
    /// No connection to the keyboard is open.
    NotConnected,
    /// Preview-only mode (`connect: false`): nothing is opened, so
    /// there is no device to read from or write to.
    PreviewMode,
    /// The operation writes to the device but `Config::writes_enabled`
    /// is false. Checked before the device is touched.
    WritesDisabled,
    /// The loop thread has already stopped, so the request could not
    /// be queued.
    LoopStopped,
    /// A device transfer failed.
    Hid(aula_hid::Error),
}

impl fmt::Display for DeviceOpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DeviceOpError::NotConnected => f.write_str("keyboard is not connected"),
            DeviceOpError::PreviewMode => f.write_str("preview-only mode: no device is connected"),
            DeviceOpError::WritesDisabled => f.write_str("device writes are disabled"),
            DeviceOpError::LoopStopped => f.write_str("engine loop has stopped"),
            DeviceOpError::Hid(err) => write!(f, "device transfer failed: {err}"),
        }
    }
}

impl std::error::Error for DeviceOpError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            DeviceOpError::Hid(err) => Some(err),
            _ => None,
        }
    }
}

impl From<aula_hid::Error> for DeviceOpError {
    fn from(err: aula_hid::Error) -> DeviceOpError {
        DeviceOpError::Hid(err)
    }
}

/// One key press or release, stamped on the loop clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimedKeyEvent {
    /// HID keyboard usage ID.
    pub usage: u8,
    /// `true` for a press, `false` for a release.
    pub down: bool,
    /// Loop-clock time of the event.
    pub at: Duration,
}

/// Convert a recorded macro's steps to wire macro actions: key downs
/// and ups map to [`aula_proto::Action::KeyDown`] /
/// [`aula_proto::Action::KeyUp`] and delays to
/// [`aula_proto::Action::Delay`], in order.
pub fn recorded_steps_to_actions(steps: &[aula_input::RecordedStep]) -> Vec<aula_proto::Action> {
    steps
        .iter()
        .map(|step| match *step {
            aula_input::RecordedStep::KeyDown(usage) => aula_proto::Action::KeyDown { usage },
            aula_input::RecordedStep::KeyUp(usage) => aula_proto::Action::KeyUp { usage },
            aula_input::RecordedStep::DelayMs(ms) => aula_proto::Action::Delay(ms),
        })
        .collect()
}

/// The device transfers a config operation needs, mirroring
/// [`aula_hid::Connection`]. The runner calls these on the loop
/// thread; tests substitute an in-memory mock.
pub(crate) trait ConfigIo {
    fn read_led_block(&self) -> Result<LedBlock, aula_hid::Error>;
    fn read_keymap(&self, layer: Layer) -> Result<Keymap, aula_hid::Error>;
    fn read_color_table(&self, group: u8) -> Result<ColorTable, aula_hid::Error>;
    fn read_rgb_table(&self) -> Result<RgbTable, aula_hid::Error>;
    fn read_macro_buffer(&self) -> Result<Vec<u8>, aula_hid::Error>;
    fn write_led_block(&self, block: &LedBlock) -> Result<(), aula_hid::Error>;
    fn write_keymap(&self, layer: Layer, keymap: &Keymap) -> Result<(), aula_hid::Error>;
    fn write_color_table(&self, group: u8, colors: &ColorTable) -> Result<(), aula_hid::Error>;
    fn write_rgb_table(&self, table: &RgbTable) -> Result<(), aula_hid::Error>;
    fn write_macro_buffer(&self, buffer: &[u8]) -> Result<(), aula_hid::Error>;
}

impl ConfigIo for aula_hid::Connection {
    fn read_led_block(&self) -> Result<LedBlock, aula_hid::Error> {
        self.read_led_block()
    }

    fn read_keymap(&self, layer: Layer) -> Result<Keymap, aula_hid::Error> {
        self.read_keymap(layer)
    }

    fn read_color_table(&self, group: u8) -> Result<ColorTable, aula_hid::Error> {
        self.read_color_table(group)
    }

    fn read_rgb_table(&self) -> Result<RgbTable, aula_hid::Error> {
        self.read_rgb_table()
    }

    fn read_macro_buffer(&self) -> Result<Vec<u8>, aula_hid::Error> {
        self.read_macro_buffer()
    }

    fn write_led_block(&self, block: &LedBlock) -> Result<(), aula_hid::Error> {
        self.write_led_block(block)
    }

    fn write_keymap(&self, layer: Layer, keymap: &Keymap) -> Result<(), aula_hid::Error> {
        self.write_keymap(layer, keymap)
    }

    fn write_color_table(&self, group: u8, colors: &ColorTable) -> Result<(), aula_hid::Error> {
        self.write_color_table(group, colors)
    }

    fn write_rgb_table(&self, table: &RgbTable) -> Result<(), aula_hid::Error> {
        self.write_rgb_table(table)
    }

    fn write_macro_buffer(&self, buffer: &[u8]) -> Result<(), aula_hid::Error> {
        self.write_macro_buffer(buffer)
    }
}

/// One config operation queued on the loop thread. Each variant
/// carries the one-shot reply sender the caller is waiting on.
pub(crate) enum ConfigReq {
    ReadDeviceConfig {
        reply: mpsc::SyncSender<Result<DeviceConfig, DeviceOpError>>,
    },
    ReadLedBlock {
        reply: mpsc::SyncSender<Result<LedBlock, DeviceOpError>>,
    },
    ReadKeymap {
        layer: Layer,
        reply: mpsc::SyncSender<Result<Keymap, DeviceOpError>>,
    },
    ReadColorTable {
        group: u8,
        reply: mpsc::SyncSender<Result<ColorTable, DeviceOpError>>,
    },
    ReadRgbTable {
        reply: mpsc::SyncSender<Result<RgbTable, DeviceOpError>>,
    },
    ReadMacroBuffer {
        reply: mpsc::SyncSender<Result<Vec<u8>, DeviceOpError>>,
    },
    WriteLedBlock {
        block: LedBlock,
        reply: mpsc::SyncSender<Result<(), DeviceOpError>>,
    },
    WriteKeymap {
        layer: Layer,
        keymap: Box<Keymap>,
        reply: mpsc::SyncSender<Result<(), DeviceOpError>>,
    },
    WriteColorTable {
        group: u8,
        colors: ColorTable,
        reply: mpsc::SyncSender<Result<(), DeviceOpError>>,
    },
    WriteRgbTable {
        table: RgbTable,
        reply: mpsc::SyncSender<Result<(), DeviceOpError>>,
    },
    WriteMacroBuffer {
        buffer: Vec<u8>,
        reply: mpsc::SyncSender<Result<(), DeviceOpError>>,
    },
    ApplyDeviceConfig {
        config: Box<DeviceConfig>,
        macro_buffer: Option<Vec<u8>>,
        reply: mpsc::SyncSender<Result<(), DeviceOpError>>,
    },
}

impl ConfigReq {
    /// Wrap a config in the boxed form `ApplyDeviceConfig` carries.
    pub(crate) fn apply(
        config: DeviceConfig,
        macro_buffer: Option<Vec<u8>>,
        reply: mpsc::SyncSender<Result<(), DeviceOpError>>,
    ) -> ConfigReq {
        ConfigReq::ApplyDeviceConfig {
            config: Box::new(config),
            macro_buffer,
            reply,
        }
    }

    /// Wrap a keymap in the boxed form `WriteKeymap` carries.
    pub(crate) fn write_keymap(
        layer: Layer,
        keymap: Keymap,
        reply: mpsc::SyncSender<Result<(), DeviceOpError>>,
    ) -> ConfigReq {
        ConfigReq::WriteKeymap {
            layer,
            keymap: Box::new(keymap),
            reply,
        }
    }

    /// Whether this operation writes to the device.
    fn is_write(&self) -> bool {
        matches!(
            self,
            ConfigReq::WriteLedBlock { .. }
                | ConfigReq::WriteKeymap { .. }
                | ConfigReq::WriteColorTable { .. }
                | ConfigReq::WriteRgbTable { .. }
                | ConfigReq::WriteMacroBuffer { .. }
                | ConfigReq::ApplyDeviceConfig { .. }
        )
    }

    /// Answer the request with an error without touching the device.
    fn reply_error(self, err: DeviceOpError) {
        match self {
            ConfigReq::ReadDeviceConfig { reply } => {
                let _ = reply.send(Err(err));
            }
            ConfigReq::ReadLedBlock { reply } => {
                let _ = reply.send(Err(err));
            }
            ConfigReq::ReadKeymap { reply, .. } => {
                let _ = reply.send(Err(err));
            }
            ConfigReq::ReadColorTable { reply, .. } => {
                let _ = reply.send(Err(err));
            }
            ConfigReq::ReadRgbTable { reply } => {
                let _ = reply.send(Err(err));
            }
            ConfigReq::ReadMacroBuffer { reply } => {
                let _ = reply.send(Err(err));
            }
            ConfigReq::WriteLedBlock { reply, .. } => {
                let _ = reply.send(Err(err));
            }
            ConfigReq::WriteKeymap { reply, .. } => {
                let _ = reply.send(Err(err));
            }
            ConfigReq::WriteColorTable { reply, .. } => {
                let _ = reply.send(Err(err));
            }
            ConfigReq::WriteRgbTable { reply, .. } => {
                let _ = reply.send(Err(err));
            }
            ConfigReq::WriteMacroBuffer { reply, .. } => {
                let _ = reply.send(Err(err));
            }
            ConfigReq::ApplyDeviceConfig { reply, .. } => {
                let _ = reply.send(Err(err));
            }
        }
    }
}

fn read_device_config<T: ConfigIo>(io: &T) -> Result<DeviceConfig, DeviceOpError> {
    Ok(DeviceConfig {
        led: io.read_led_block()?,
        normal_layer: io.read_keymap(Layer::Normal)?,
        fn_layer: io.read_keymap(Layer::Fn)?,
        colors: io.read_color_table(0)?,
        palette: io.read_rgb_table()?,
    })
}

fn apply_device_config<T: ConfigIo>(
    io: &T,
    config: &DeviceConfig,
    macro_buffer: Option<&[u8]>,
) -> Result<(), DeviceOpError> {
    io.write_led_block(&config.led)?;
    io.write_keymap(Layer::Normal, &config.normal_layer)?;
    io.write_keymap(Layer::Fn, &config.fn_layer)?;
    io.write_color_table(0, &config.colors)?;
    io.write_rgb_table(&config.palette)?;
    if let Some(buffer) = macro_buffer {
        io.write_macro_buffer(buffer)?;
    }
    Ok(())
}

/// Run one queued config operation and answer its reply sender.
/// Returns `true` when a write (or apply) succeeded, so the runner
/// can force a keyframe: the keyboard now shows something this
/// loop did not stream.
///
/// Guards, in order: preview mode (`connect` false) and writes with
/// `writes_enabled` false are rejected before `io` is touched, then
/// a missing connection answers [`DeviceOpError::NotConnected`].
pub(crate) fn execute_config_req<T: ConfigIo>(
    req: ConfigReq,
    connect: bool,
    writes_enabled: bool,
    io: Option<&T>,
) -> bool {
    if !connect {
        req.reply_error(DeviceOpError::PreviewMode);
        return false;
    }
    if req.is_write() && !writes_enabled {
        req.reply_error(DeviceOpError::WritesDisabled);
        return false;
    }
    let Some(io) = io else {
        req.reply_error(DeviceOpError::NotConnected);
        return false;
    };
    match req {
        ConfigReq::ReadDeviceConfig { reply } => {
            let _ = reply.send(read_device_config(io));
            false
        }
        ConfigReq::ReadLedBlock { reply } => {
            let _ = reply.send(io.read_led_block().map_err(DeviceOpError::from));
            false
        }
        ConfigReq::ReadKeymap { layer, reply } => {
            let _ = reply.send(io.read_keymap(layer).map_err(DeviceOpError::from));
            false
        }
        ConfigReq::ReadColorTable { group, reply } => {
            let _ = reply.send(io.read_color_table(group).map_err(DeviceOpError::from));
            false
        }
        ConfigReq::ReadRgbTable { reply } => {
            let _ = reply.send(io.read_rgb_table().map_err(DeviceOpError::from));
            false
        }
        ConfigReq::ReadMacroBuffer { reply } => {
            let _ = reply.send(io.read_macro_buffer().map_err(DeviceOpError::from));
            false
        }
        ConfigReq::WriteLedBlock { block, reply } => {
            let result = io.write_led_block(&block).map_err(DeviceOpError::from);
            let applied = result.is_ok();
            let _ = reply.send(result);
            applied
        }
        ConfigReq::WriteKeymap {
            layer,
            keymap,
            reply,
        } => {
            let result = io.write_keymap(layer, &keymap).map_err(DeviceOpError::from);
            let applied = result.is_ok();
            let _ = reply.send(result);
            applied
        }
        ConfigReq::WriteColorTable {
            group,
            colors,
            reply,
        } => {
            let result = io
                .write_color_table(group, &colors)
                .map_err(DeviceOpError::from);
            let applied = result.is_ok();
            let _ = reply.send(result);
            applied
        }
        ConfigReq::WriteRgbTable { table, reply } => {
            let result = io.write_rgb_table(&table).map_err(DeviceOpError::from);
            let applied = result.is_ok();
            let _ = reply.send(result);
            applied
        }
        ConfigReq::WriteMacroBuffer { buffer, reply } => {
            let result = io.write_macro_buffer(&buffer).map_err(DeviceOpError::from);
            let applied = result.is_ok();
            let _ = reply.send(result);
            applied
        }
        ConfigReq::ApplyDeviceConfig {
            config,
            macro_buffer,
            reply,
        } => {
            let result = apply_device_config(io, &config, macro_buffer.as_deref());
            let applied = result.is_ok();
            let _ = reply.send(result);
            applied
        }
    }
}

#[cfg(test)]
#[path = "config_rpc_tests.rs"]
mod tests;
