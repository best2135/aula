#![allow(clippy::unwrap_used)]

use std::cell::RefCell;
use std::sync::mpsc;

use aula_input::RecordedStep;
use aula_proto::COLOR_TABLE_LEN;
use aula_proto::ColorTable;
use aula_proto::KeyAction;
use aula_proto::Keymap;
use aula_proto::Layer;
use aula_proto::MATRIX_LEN;
use aula_proto::RGB_TABLE_LEN;
use aula_proto::Rgb;
use aula_proto::RgbTable;
use aula_proto::f75_default_color_table;
use aula_proto::f75_default_fn_layer;
use aula_proto::f75_default_led_block;
use aula_proto::f75_default_normal_layer;
use aula_proto::f75_default_rgb_table;

use super::*;

/// In-memory `ConfigIo`: serves canned blocks, records every call
/// and everything written, and can be told to fail every transfer.
struct MockConfigIo {
    led: LedBlock,
    normal_layer: Keymap,
    fn_layer: Keymap,
    colors: ColorTable,
    palette: RgbTable,
    macro_buffer: Vec<u8>,
    fail: bool,
    calls: RefCell<Vec<String>>,
    written_led: RefCell<Option<LedBlock>>,
    written_normal: RefCell<Option<Keymap>>,
    written_fn: RefCell<Option<Keymap>>,
    written_colors: RefCell<Vec<(u8, ColorTable)>>,
    written_palette: RefCell<Option<RgbTable>>,
    written_macro: RefCell<Option<Vec<u8>>>,
}

impl MockConfigIo {
    fn new() -> MockConfigIo {
        MockConfigIo {
            led: f75_default_led_block(),
            normal_layer: f75_default_normal_layer(),
            fn_layer: f75_default_fn_layer(),
            colors: f75_default_color_table(),
            palette: f75_default_rgb_table(),
            macro_buffer: vec![4, 5, 6, 7],
            fail: false,
            calls: RefCell::new(Vec::new()),
            written_led: RefCell::new(None),
            written_normal: RefCell::new(None),
            written_fn: RefCell::new(None),
            written_colors: RefCell::new(Vec::new()),
            written_palette: RefCell::new(None),
            written_macro: RefCell::new(None),
        }
    }

    fn failing() -> MockConfigIo {
        let mut mock = MockConfigIo::new();
        mock.fail = true;
        mock
    }

    fn calls(&self) -> Vec<String> {
        self.calls.borrow().clone()
    }

    fn log(&self, entry: String) {
        self.calls.borrow_mut().push(entry);
    }

    fn outcome<T>(&self, value: T) -> Result<T, aula_hid::Error> {
        if self.fail {
            Err(aula_hid::Error::Protocol(
                "mock transfer failure".to_owned(),
            ))
        } else {
            Ok(value)
        }
    }
}

impl ConfigIo for MockConfigIo {
    fn read_led_block(&self) -> Result<LedBlock, aula_hid::Error> {
        self.log("read_led_block".to_owned());
        self.outcome(self.led)
    }

    fn read_keymap(&self, layer: Layer) -> Result<Keymap, aula_hid::Error> {
        self.log(format!("read_keymap:{layer:?}"));
        self.outcome(match layer {
            Layer::Normal => self.normal_layer,
            Layer::Fn => self.fn_layer,
        })
    }

    fn read_color_table(&self, group: u8) -> Result<ColorTable, aula_hid::Error> {
        self.log(format!("read_color_table:{group}"));
        self.outcome(self.colors)
    }

    fn read_rgb_table(&self) -> Result<RgbTable, aula_hid::Error> {
        self.log("read_rgb_table".to_owned());
        self.outcome(self.palette)
    }

    fn read_macro_buffer(&self) -> Result<Vec<u8>, aula_hid::Error> {
        self.log("read_macro_buffer".to_owned());
        self.outcome(self.macro_buffer.clone())
    }

    fn write_led_block(&self, block: &LedBlock) -> Result<(), aula_hid::Error> {
        self.log("write_led_block".to_owned());
        let result = self.outcome(());
        if result.is_ok() {
            *self.written_led.borrow_mut() = Some(*block);
        }
        result
    }

    fn write_keymap(&self, layer: Layer, keymap: &Keymap) -> Result<(), aula_hid::Error> {
        self.log(format!("write_keymap:{layer:?}"));
        let result = self.outcome(());
        if result.is_ok() {
            match layer {
                Layer::Normal => *self.written_normal.borrow_mut() = Some(*keymap),
                Layer::Fn => *self.written_fn.borrow_mut() = Some(*keymap),
            }
        }
        result
    }

    fn write_color_table(&self, group: u8, colors: &ColorTable) -> Result<(), aula_hid::Error> {
        self.log(format!("write_color_table:{group}"));
        let result = self.outcome(());
        if result.is_ok() {
            self.written_colors.borrow_mut().push((group, *colors));
        }
        result
    }

    fn write_rgb_table(&self, table: &RgbTable) -> Result<(), aula_hid::Error> {
        self.log("write_rgb_table".to_owned());
        let result = self.outcome(());
        if result.is_ok() {
            *self.written_palette.borrow_mut() = Some(*table);
        }
        result
    }

    fn write_macro_buffer(&self, buffer: &[u8]) -> Result<(), aula_hid::Error> {
        self.log(format!("write_macro_buffer:{}", buffer.len()));
        let result = self.outcome(());
        if result.is_ok() {
            *self.written_macro.borrow_mut() = Some(buffer.to_vec());
        }
        result
    }
}

fn sample_led() -> LedBlock {
    let mut led = f75_default_led_block();
    led.custom_flag = 1;
    led
}

fn sample_keymap(usage: u8) -> Keymap {
    let mut keymap = Keymap::parse(&vec![0u8; MATRIX_LEN]).unwrap();
    assert!(keymap.set(0, KeyAction::keyboard(usage)));
    keymap
}

fn sample_colors() -> ColorTable {
    let mut colors = ColorTable::parse(&vec![0u8; COLOR_TABLE_LEN]).unwrap();
    assert!(colors.set(0, Rgb::new(10, 20, 30)));
    colors
}

fn sample_palette() -> RgbTable {
    let mut palette = RgbTable::parse(&vec![0u8; RGB_TABLE_LEN]).unwrap();
    palette.palettes[0][0] = Rgb::new(1, 2, 3);
    palette.trailer[0] = 0xff;
    palette
}

fn sample_config() -> DeviceConfig {
    DeviceConfig {
        led: sample_led(),
        normal_layer: sample_keymap(4),
        fn_layer: sample_keymap(5),
        colors: sample_colors(),
        palette: sample_palette(),
    }
}

#[test]
fn recorded_steps_empty_input_gives_empty_actions() {
    assert_eq!(
        recorded_steps_to_actions(&[]),
        Vec::<aula_proto::Action>::new()
    );
}

#[test]
fn recorded_steps_convert_every_kind_in_order() {
    let steps = [
        RecordedStep::KeyDown(4),
        RecordedStep::DelayMs(100),
        RecordedStep::KeyUp(4),
        RecordedStep::DelayMs(150),
        RecordedStep::KeyDown(5),
        RecordedStep::KeyUp(5),
    ];
    assert_eq!(
        recorded_steps_to_actions(&steps),
        vec![
            aula_proto::Action::KeyDown { usage: 4 },
            aula_proto::Action::Delay(100),
            aula_proto::Action::KeyUp { usage: 4 },
            aula_proto::Action::Delay(150),
            aula_proto::Action::KeyDown { usage: 5 },
            aula_proto::Action::KeyUp { usage: 5 },
        ]
    );
}

#[test]
fn recorded_steps_pass_modifier_usages_through_as_key_actions() {
    // The conversion is unconditional: a modifier usage recorded as
    // a key step becomes a plain key action here; building a valid
    // macro action list is the encoder's job, not this one's.
    assert_eq!(
        recorded_steps_to_actions(&[RecordedStep::KeyDown(0xe0), RecordedStep::KeyUp(0xe0)]),
        vec![
            aula_proto::Action::KeyDown { usage: 0xe0 },
            aula_proto::Action::KeyUp { usage: 0xe0 },
        ]
    );
}

#[test]
fn device_op_error_from_hid_error_and_display() {
    let err = DeviceOpError::from(aula_hid::Error::Timeout);
    assert!(matches!(err, DeviceOpError::Hid(aula_hid::Error::Timeout)));
    assert!(err.to_string().contains("timed out"));
    assert!(std::error::Error::source(&err).is_some());
    assert_eq!(
        DeviceOpError::NotConnected.to_string(),
        "keyboard is not connected"
    );
    assert!(DeviceOpError::PreviewMode.to_string().contains("preview"));
    assert!(
        DeviceOpError::WritesDisabled
            .to_string()
            .contains("disabled")
    );
    assert!(DeviceOpError::LoopStopped.to_string().contains("stopped"));
}

#[test]
fn read_led_block_returns_mock_value() {
    let mock = MockConfigIo::new();
    let (tx, rx) = mpsc::sync_channel(1);
    let applied = execute_config_req(
        ConfigReq::ReadLedBlock { reply: tx },
        true,
        true,
        Some(&mock),
    );
    assert!(!applied);
    assert_eq!(rx.recv().unwrap().unwrap(), mock.led);
    assert_eq!(mock.calls(), ["read_led_block"]);
}

#[test]
fn read_keymap_returns_the_requested_layer() {
    let mock = MockConfigIo::new();
    let (tx, rx) = mpsc::sync_channel(1);
    execute_config_req(
        ConfigReq::ReadKeymap {
            layer: Layer::Normal,
            reply: tx,
        },
        true,
        true,
        Some(&mock),
    );
    assert_eq!(rx.recv().unwrap().unwrap(), mock.normal_layer);
    let (tx, rx) = mpsc::sync_channel(1);
    execute_config_req(
        ConfigReq::ReadKeymap {
            layer: Layer::Fn,
            reply: tx,
        },
        true,
        true,
        Some(&mock),
    );
    assert_eq!(rx.recv().unwrap().unwrap(), mock.fn_layer);
    assert_eq!(mock.calls(), ["read_keymap:Normal", "read_keymap:Fn"]);
}

#[test]
fn read_color_table_passes_the_group_through() {
    let mock = MockConfigIo::new();
    let (tx, rx) = mpsc::sync_channel(1);
    execute_config_req(
        ConfigReq::ReadColorTable {
            group: 3,
            reply: tx,
        },
        true,
        true,
        Some(&mock),
    );
    assert_eq!(rx.recv().unwrap().unwrap(), mock.colors);
    assert_eq!(mock.calls(), ["read_color_table:3"]);
}

#[test]
fn read_rgb_table_returns_mock_value() {
    let mock = MockConfigIo::new();
    let (tx, rx) = mpsc::sync_channel(1);
    execute_config_req(
        ConfigReq::ReadRgbTable { reply: tx },
        true,
        true,
        Some(&mock),
    );
    assert_eq!(rx.recv().unwrap().unwrap(), mock.palette);
    assert_eq!(mock.calls(), ["read_rgb_table"]);
}

#[test]
fn read_macro_buffer_returns_mock_bytes_and_is_not_a_write() {
    let mock = MockConfigIo::new();
    let (tx, rx) = mpsc::sync_channel(1);
    // Writes disabled: a read still works and forces no keyframe.
    let applied = execute_config_req(
        ConfigReq::ReadMacroBuffer { reply: tx },
        true,
        false,
        Some(&mock),
    );
    assert!(!applied);
    assert_eq!(rx.recv().unwrap().unwrap(), mock.macro_buffer);
    assert_eq!(mock.calls(), ["read_macro_buffer"]);
}

#[test]
fn read_macro_buffer_hid_error_surfaces_to_the_caller() {
    let mock = MockConfigIo::failing();
    let (tx, rx) = mpsc::sync_channel(1);
    let applied = execute_config_req(
        ConfigReq::ReadMacroBuffer { reply: tx },
        true,
        true,
        Some(&mock),
    );
    assert!(!applied);
    assert!(matches!(rx.recv().unwrap(), Err(DeviceOpError::Hid(_))));
}

#[test]
fn read_macro_buffer_preview_mode_never_touches_io() {
    let mock = MockConfigIo::new();
    let (tx, rx) = mpsc::sync_channel(1);
    let applied = execute_config_req(
        ConfigReq::ReadMacroBuffer { reply: tx },
        false,
        true,
        Some(&mock),
    );
    assert!(!applied);
    assert!(matches!(
        rx.recv().unwrap(),
        Err(DeviceOpError::PreviewMode)
    ));
    assert!(mock.calls().is_empty());
}

#[test]
fn read_macro_buffer_not_connected_is_rejected() {
    let io: Option<&MockConfigIo> = None;
    let (tx, rx) = mpsc::sync_channel(1);
    let applied = execute_config_req(ConfigReq::ReadMacroBuffer { reply: tx }, true, true, io);
    assert!(!applied);
    assert!(matches!(
        rx.recv().unwrap(),
        Err(DeviceOpError::NotConnected)
    ));
}

#[test]
fn read_device_config_assembles_every_block_in_order() {
    let mock = MockConfigIo::new();
    let (tx, rx) = mpsc::sync_channel(1);
    let applied = execute_config_req(
        ConfigReq::ReadDeviceConfig { reply: tx },
        true,
        true,
        Some(&mock),
    );
    assert!(!applied);
    assert_eq!(
        rx.recv().unwrap().unwrap(),
        DeviceConfig {
            led: mock.led,
            normal_layer: mock.normal_layer,
            fn_layer: mock.fn_layer,
            colors: mock.colors,
            palette: mock.palette,
        }
    );
    assert_eq!(
        mock.calls(),
        [
            "read_led_block",
            "read_keymap:Normal",
            "read_keymap:Fn",
            "read_color_table:0",
            "read_rgb_table",
        ]
    );
}

#[test]
fn write_led_block_stores_the_block_and_reports_applied() {
    let mock = MockConfigIo::new();
    let (tx, rx) = mpsc::sync_channel(1);
    let block = sample_led();
    let applied = execute_config_req(
        ConfigReq::WriteLedBlock { block, reply: tx },
        true,
        true,
        Some(&mock),
    );
    assert!(applied);
    rx.recv().unwrap().unwrap();
    assert_eq!(*mock.written_led.borrow(), Some(block));
}

#[test]
fn write_keymap_stores_each_layer_separately() {
    let mock = MockConfigIo::new();
    let normal = sample_keymap(4);
    let (tx, rx) = mpsc::sync_channel(1);
    let applied = execute_config_req(
        ConfigReq::write_keymap(Layer::Normal, normal, tx),
        true,
        true,
        Some(&mock),
    );
    assert!(applied);
    rx.recv().unwrap().unwrap();
    let layered = sample_keymap(5);
    let (tx, rx) = mpsc::sync_channel(1);
    execute_config_req(
        ConfigReq::write_keymap(Layer::Fn, layered, tx),
        true,
        true,
        Some(&mock),
    );
    rx.recv().unwrap().unwrap();
    assert_eq!(*mock.written_normal.borrow(), Some(normal));
    assert_eq!(*mock.written_fn.borrow(), Some(layered));
}

#[test]
fn write_color_table_records_group_and_colors() {
    let mock = MockConfigIo::new();
    let colors = sample_colors();
    let (tx, rx) = mpsc::sync_channel(1);
    let applied = execute_config_req(
        ConfigReq::WriteColorTable {
            group: 2,
            colors,
            reply: tx,
        },
        true,
        true,
        Some(&mock),
    );
    assert!(applied);
    rx.recv().unwrap().unwrap();
    assert_eq!(*mock.written_colors.borrow(), vec![(2, colors)]);
}

#[test]
fn write_rgb_table_stores_the_table() {
    let mock = MockConfigIo::new();
    let table = sample_palette();
    let (tx, rx) = mpsc::sync_channel(1);
    let applied = execute_config_req(
        ConfigReq::WriteRgbTable { table, reply: tx },
        true,
        true,
        Some(&mock),
    );
    assert!(applied);
    rx.recv().unwrap().unwrap();
    assert_eq!(*mock.written_palette.borrow(), Some(table));
}

#[test]
fn write_macro_buffer_stores_the_bytes() {
    let mock = MockConfigIo::new();
    let (tx, rx) = mpsc::sync_channel(1);
    let applied = execute_config_req(
        ConfigReq::WriteMacroBuffer {
            buffer: vec![1, 2, 3, 4],
            reply: tx,
        },
        true,
        true,
        Some(&mock),
    );
    assert!(applied);
    rx.recv().unwrap().unwrap();
    assert_eq!(*mock.written_macro.borrow(), Some(vec![1, 2, 3, 4]));
    assert_eq!(mock.calls(), ["write_macro_buffer:4"]);
}

#[test]
fn apply_with_macro_writes_everything_in_order() {
    let mock = MockConfigIo::new();
    let config = sample_config();
    let (tx, rx) = mpsc::sync_channel(1);
    let applied = execute_config_req(
        ConfigReq::ApplyDeviceConfig {
            config: Box::new(config),
            macro_buffer: Some(vec![9, 8, 7]),
            reply: tx,
        },
        true,
        true,
        Some(&mock),
    );
    assert!(applied);
    rx.recv().unwrap().unwrap();
    assert_eq!(*mock.written_led.borrow(), Some(config.led));
    assert_eq!(*mock.written_normal.borrow(), Some(config.normal_layer));
    assert_eq!(*mock.written_fn.borrow(), Some(config.fn_layer));
    assert_eq!(*mock.written_colors.borrow(), vec![(0, config.colors)]);
    assert_eq!(*mock.written_palette.borrow(), Some(config.palette));
    assert_eq!(*mock.written_macro.borrow(), Some(vec![9, 8, 7]));
    assert_eq!(
        mock.calls(),
        [
            "write_led_block",
            "write_keymap:Normal",
            "write_keymap:Fn",
            "write_color_table:0",
            "write_rgb_table",
            "write_macro_buffer:3",
        ]
    );
}

#[test]
fn apply_without_macro_skips_the_macro_buffer() {
    let mock = MockConfigIo::new();
    let config = sample_config();
    let (tx, rx) = mpsc::sync_channel(1);
    let applied = execute_config_req(
        ConfigReq::ApplyDeviceConfig {
            config: Box::new(config),
            macro_buffer: None,
            reply: tx,
        },
        true,
        true,
        Some(&mock),
    );
    assert!(applied);
    rx.recv().unwrap().unwrap();
    assert_eq!(*mock.written_macro.borrow(), Option::<Vec<u8>>::None);
    assert_eq!(
        mock.calls(),
        [
            "write_led_block",
            "write_keymap:Normal",
            "write_keymap:Fn",
            "write_color_table:0",
            "write_rgb_table",
        ]
    );
}

#[test]
fn preview_mode_read_never_touches_io() {
    let mock = MockConfigIo::new();
    let (tx, rx) = mpsc::sync_channel(1);
    let applied = execute_config_req(
        ConfigReq::ReadLedBlock { reply: tx },
        false,
        true,
        Some(&mock),
    );
    assert!(!applied);
    assert!(matches!(
        rx.recv().unwrap(),
        Err(DeviceOpError::PreviewMode)
    ));
    assert!(mock.calls().is_empty());
}

#[test]
fn preview_mode_write_never_touches_io_even_when_writes_enabled() {
    let mock = MockConfigIo::new();
    let (tx, rx) = mpsc::sync_channel(1);
    let applied = execute_config_req(
        ConfigReq::WriteLedBlock {
            block: sample_led(),
            reply: tx,
        },
        false,
        true,
        Some(&mock),
    );
    assert!(!applied);
    assert!(matches!(
        rx.recv().unwrap(),
        Err(DeviceOpError::PreviewMode)
    ));
    assert!(mock.calls().is_empty());
}

#[test]
fn preview_mode_takes_priority_over_writes_disabled() {
    let mock = MockConfigIo::new();
    let (tx, rx) = mpsc::sync_channel(1);
    execute_config_req(
        ConfigReq::WriteMacroBuffer {
            buffer: vec![1],
            reply: tx,
        },
        false,
        false,
        Some(&mock),
    );
    assert!(matches!(
        rx.recv().unwrap(),
        Err(DeviceOpError::PreviewMode)
    ));
    assert!(mock.calls().is_empty());
}

#[test]
fn writes_disabled_write_never_touches_io() {
    let mock = MockConfigIo::new();
    let (tx, rx) = mpsc::sync_channel(1);
    let applied = execute_config_req(
        ConfigReq::WriteRgbTable {
            table: sample_palette(),
            reply: tx,
        },
        true,
        false,
        Some(&mock),
    );
    assert!(!applied);
    assert!(matches!(
        rx.recv().unwrap(),
        Err(DeviceOpError::WritesDisabled)
    ));
    assert!(mock.calls().is_empty());
}

#[test]
fn writes_disabled_apply_never_touches_io() {
    let mock = MockConfigIo::new();
    let (tx, rx) = mpsc::sync_channel(1);
    execute_config_req(
        ConfigReq::ApplyDeviceConfig {
            config: Box::new(sample_config()),
            macro_buffer: Some(vec![1, 2]),
            reply: tx,
        },
        true,
        false,
        Some(&mock),
    );
    assert!(matches!(
        rx.recv().unwrap(),
        Err(DeviceOpError::WritesDisabled)
    ));
    assert!(mock.calls().is_empty());
}

#[test]
fn writes_disabled_takes_priority_over_not_connected() {
    let io: Option<&MockConfigIo> = None;
    let (tx, rx) = mpsc::sync_channel(1);
    execute_config_req(
        ConfigReq::WriteMacroBuffer {
            buffer: vec![1],
            reply: tx,
        },
        true,
        false,
        io,
    );
    assert!(matches!(
        rx.recv().unwrap(),
        Err(DeviceOpError::WritesDisabled)
    ));
}

#[test]
fn reads_still_work_when_writes_are_disabled() {
    let mock = MockConfigIo::new();
    let (tx, rx) = mpsc::sync_channel(1);
    execute_config_req(
        ConfigReq::ReadRgbTable { reply: tx },
        true,
        false,
        Some(&mock),
    );
    assert_eq!(rx.recv().unwrap().unwrap(), mock.palette);
}

#[test]
fn not_connected_read_is_rejected_without_touching_io() {
    let io: Option<&MockConfigIo> = None;
    let (tx, rx) = mpsc::sync_channel(1);
    let applied = execute_config_req(ConfigReq::ReadDeviceConfig { reply: tx }, true, true, io);
    assert!(!applied);
    assert!(matches!(
        rx.recv().unwrap(),
        Err(DeviceOpError::NotConnected)
    ));
}

#[test]
fn not_connected_write_is_rejected_when_writes_are_enabled() {
    let io: Option<&MockConfigIo> = None;
    let (tx, rx) = mpsc::sync_channel(1);
    execute_config_req(
        ConfigReq::write_keymap(Layer::Fn, sample_keymap(5), tx),
        true,
        true,
        io,
    );
    assert!(matches!(
        rx.recv().unwrap(),
        Err(DeviceOpError::NotConnected)
    ));
}

#[test]
fn hid_error_on_read_surfaces_to_the_caller() {
    let mock = MockConfigIo::failing();
    let (tx, rx) = mpsc::sync_channel(1);
    let applied = execute_config_req(
        ConfigReq::ReadLedBlock { reply: tx },
        true,
        true,
        Some(&mock),
    );
    assert!(!applied);
    assert!(matches!(rx.recv().unwrap(), Err(DeviceOpError::Hid(_))));
}

#[test]
fn hid_error_on_write_surfaces_and_is_not_applied() {
    let mock = MockConfigIo::failing();
    let (tx, rx) = mpsc::sync_channel(1);
    let applied = execute_config_req(
        ConfigReq::WriteLedBlock {
            block: sample_led(),
            reply: tx,
        },
        true,
        true,
        Some(&mock),
    );
    assert!(!applied);
    assert!(matches!(rx.recv().unwrap(), Err(DeviceOpError::Hid(_))));
    assert_eq!(*mock.written_led.borrow(), Option::<LedBlock>::None);
}

#[test]
fn apply_stops_at_the_first_failed_write() {
    let mock = MockConfigIo::failing();
    let (tx, rx) = mpsc::sync_channel(1);
    let applied = execute_config_req(
        ConfigReq::ApplyDeviceConfig {
            config: Box::new(sample_config()),
            macro_buffer: Some(vec![1, 2, 3]),
            reply: tx,
        },
        true,
        true,
        Some(&mock),
    );
    assert!(!applied);
    assert!(matches!(rx.recv().unwrap(), Err(DeviceOpError::Hid(_))));
    assert_eq!(mock.calls(), ["write_led_block"]);
}
