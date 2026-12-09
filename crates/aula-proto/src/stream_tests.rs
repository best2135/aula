#![allow(clippy::unwrap_used)]

use super::*;
use std::time::Duration;

const RED: Rgb = Rgb::new(255, 0, 0);
const BLUE: Rgb = Rgb::new(0, 0, 255);
const BLACK: Rgb = Rgb::new(0, 0, 0);

/// 84 distinct LED indexes, as on the F75.
fn keys84() -> Vec<u8> {
    (1..=84).collect()
}

fn frame84(color: impl Fn(u8) -> Rgb) -> Frame {
    Frame::from_entries(keys84().into_iter().map(|u| (u, color(u))))
}

fn rainbow84() -> Frame {
    // Red steps by 3, so no two colors are within the default threshold
    // of 2 on every channel: 84 genuinely distinct sent colors.
    frame84(|u| {
        let i = u32::from(u - 1);
        Rgb::new((i * 3) as u8, ((i * 5) % 256) as u8, ((i * 7) % 256) as u8)
    })
}

/// Decode the per-key packets of a plan into `(color, keys)` groups.
fn decode(plan: &Plan) -> Vec<(Rgb, Vec<u8>)> {
    let mut stream: Vec<u8> = Vec::new();
    for packet in &plan.packets {
        if packet.byte4() >> 4 != 0x1 {
            continue; // not a per-key packet (e.g. solid)
        }
        let len = usize::from(packet.byte4() & 0x0f);
        stream.extend_from_slice(&packet.payload()[..len]);
    }
    let mut groups = Vec::new();
    let mut i = 0;
    while i < stream.len() {
        let color = Rgb::new(stream[i], stream[i + 1], stream[i + 2]);
        let count = usize::from(stream[i + 3]);
        let keys = stream[i + 4..i + 4 + count].to_vec();
        groups.push((color, keys));
        i += 4 + count;
    }
    groups
}

fn all_decoded_keys(plan: &Plan) -> Vec<u8> {
    let mut keys: Vec<u8> = decode(plan).into_iter().flat_map(|(_, ks)| ks).collect();
    keys.sort_unstable();
    keys
}

#[test]
fn rainbow_84_keys_keyframe_is_30_packets_minimal() {
    // 84 distinct colors need 84 groups at 4 + 1 bytes each = 420 bytes,
    // and ceil(420 / 14) = 30 packets is the floor for any grouping.
    let mut planner = Planner::new();
    let plan = planner.plan(&rainbow84(), Duration::ZERO);
    assert_eq!(plan.kind, PlanKind::Keyframe);
    assert_eq!(plan.packets.len(), 30);
    assert_eq!(plan.packets.len(), (84usize * 5).div_ceil(14));
    assert_eq!(decode(&plan).len(), 84);
    assert_eq!(all_decoded_keys(&plan), keys84());
}

#[test]
fn one_key_change_is_1_packet_delta() {
    let mut planner = Planner::new();
    let blank = frame84(|_| BLACK);
    let first = planner.plan(&blank, Duration::ZERO);
    assert_eq!(first.kind, PlanKind::Solid);
    assert_eq!(first.packets.len(), 1);

    let mut next = blank;
    next.set(42, RED);
    let plan = planner.plan(&next, Duration::from_millis(10));
    assert_eq!(plan.kind, PlanKind::Delta);
    assert_eq!(plan.packets.len(), 1);
    assert_eq!(decode(&plan), vec![(RED, vec![42])]);

    let again = planner.plan(&next, Duration::from_millis(20));
    assert_eq!(again.kind, PlanKind::Nothing);
    assert!(again.packets.is_empty());
}

#[test]
fn two_color_split_42_42_is_5_packets_via_solid() {
    // Per-key alone: two groups of 4 + 42 bytes = 92 bytes, ceil(92/14)
    // = 7 packets. Solid plus the other color: 1 + ceil(46/14) = 5.
    let frame = frame84(|u| if u <= 42 { RED } else { BLUE });
    let mut planner = Planner::new();
    let plan = planner.plan(&frame, Duration::ZERO);
    assert_eq!(plan.kind, PlanKind::Solid);
    assert_eq!(plan.packets.len(), 5);
    assert_eq!(plan.packets[0], solid(RED));
    assert_eq!(decode(&plan), vec![(BLUE, keys84()[42..].to_vec())]);
    assert_eq!(planner.shown(), Some(&frame));
}

#[test]
fn uniform_84_keys_is_1_solid_packet() {
    let mut planner = Planner::new();
    let plan = planner.plan(&frame84(|_| RED), Duration::ZERO);
    assert_eq!(plan.kind, PlanKind::Solid);
    assert_eq!(plan.packets, vec![solid(RED)]);
}

#[test]
fn delta_to_uniform_is_1_solid_packet() {
    let mut planner = Planner::new();
    let _ = planner.plan(&rainbow84(), Duration::ZERO);
    let plan = planner.plan(&frame84(|_| RED), Duration::from_millis(10));
    assert_eq!(plan.kind, PlanKind::Solid);
    assert_eq!(plan.packets, vec![solid(RED)]);
}

#[test]
fn near_colors_group_together_3_keys_in_1_packet() {
    // Ungrouped these are 3 groups, 15 bytes, ceil(15/14) = 2 packets.
    // All within threshold 2 of the first color, so one group of
    // 4 + 3 = 7 bytes fits one packet, sent as the first color.
    let base = Rgb::new(100, 100, 100);
    let frame = Frame::from_entries([
        (20, base),
        (21, Rgb::new(102, 99, 101)),
        (22, Rgb::new(99, 102, 100)),
    ]);
    let mut planner = Planner::new();
    let plan = planner.plan(&frame, Duration::ZERO);
    assert_eq!(plan.packets.len(), 1);
    assert_eq!(decode(&plan), vec![(base, vec![20, 21, 22])]);
    assert_eq!(planner.shown().unwrap().get(21), Some(base));
}

#[test]
fn delta_at_threshold_is_unchanged_beyond_it_sends() {
    let base = Rgb::new(100, 100, 100);
    let mut planner = Planner::new();
    let _ = planner.plan(&Frame::from_entries([(10, base)]), Duration::ZERO);

    // Delta of 2 per channel: at the default threshold, counts unchanged.
    let near_frame = Frame::from_entries([(10, Rgb::new(102, 98, 100))]);
    let plan = planner.plan(&near_frame, Duration::from_millis(1));
    assert_eq!(plan.kind, PlanKind::Nothing);
    // The shown frame still holds the color actually sent, so the drift
    // is not absorbed: a further step of 1 (delta 3 from sent) must send.
    assert_eq!(planner.shown().unwrap().get(10), Some(base));

    let drifted = Frame::from_entries([(10, Rgb::new(103, 100, 100))]);
    let plan = planner.plan(&drifted, Duration::from_millis(2));
    assert_eq!(plan.kind, PlanKind::Delta);
    assert_eq!(decode(&plan), vec![(Rgb::new(103, 100, 100), vec![10])]);
}

#[test]
fn threshold_zero_groups_only_exact_colors() {
    let frame = Frame::from_entries([(20, Rgb::new(100, 100, 100)), (21, Rgb::new(101, 100, 100))]);
    let mut planner = Planner::new().with_threshold(0);
    let plan = planner.plan(&frame, Duration::ZERO);
    assert_eq!(decode(&plan).len(), 2);
}

#[test]
fn keyframe_timer_as_data_expires_at_interval_and_on_request() {
    let frame = Frame::from_entries([(1, RED), (2, BLUE)]);
    assert_eq!(
        Planner::DEFAULT_KEYFRAME_INTERVAL,
        Duration::from_millis(900)
    );
    let mut planner = Planner::new().with_keyframe_interval(Duration::from_secs(2));

    let plan = planner.plan(&frame, Duration::ZERO);
    assert_eq!(plan.kind, PlanKind::Keyframe);

    let plan = planner.plan(&frame, Duration::from_secs(1));
    assert_eq!(plan.kind, PlanKind::Nothing);

    // At exactly the interval the keyframe is due again.
    let plan = planner.plan(&frame, Duration::from_secs(2));
    assert_eq!(plan.kind, PlanKind::Keyframe);
    assert_eq!(all_decoded_keys(&plan), vec![1, 2]);

    let plan = planner.plan(&frame, Duration::from_secs(3));
    assert_eq!(plan.kind, PlanKind::Nothing);

    planner.request_keyframe();
    let plan = planner.plan(&frame, Duration::from_millis(3100));
    assert_eq!(plan.kind, PlanKind::Keyframe);
}

#[test]
fn removed_key_is_sent_black() {
    let mut planner = Planner::new();
    let _ = planner.plan(&Frame::from_entries([(9, RED)]), Duration::ZERO);
    let plan = planner.plan(&Frame::new(), Duration::from_millis(1));
    assert_eq!(plan.kind, PlanKind::Delta);
    assert_eq!(decode(&plan), vec![(BLACK, vec![9])]);

    let plan = planner.plan(&Frame::new(), Duration::from_millis(2));
    assert_eq!(plan.kind, PlanKind::Nothing);
}

#[test]
fn empty_first_frame_is_1_solid_black_packet() {
    let mut planner = Planner::new();
    let plan = planner.plan(&Frame::new(), Duration::ZERO);
    assert_eq!(plan.kind, PlanKind::Solid);
    assert_eq!(plan.packets, vec![solid(BLACK)]);

    let plan = planner.plan(&Frame::new(), Duration::from_millis(1));
    assert_eq!(plan.kind, PlanKind::Nothing);
}

#[test]
fn frame_stores_by_led_and_iterates_in_order() {
    let mut frame = Frame::new();
    assert!(frame.is_empty());
    frame.set(30, BLUE);
    frame.set(10, RED);
    frame[20] = Some(BLACK);
    assert_eq!(frame.len(), 3);
    assert_eq!(frame.get(10), Some(RED));
    assert_eq!(
        frame.iter().collect::<Vec<_>>(),
        vec![(10, RED), (20, BLACK), (30, BLUE)]
    );
    frame.remove(20);
    assert_eq!(frame.get(20), None);
    assert_eq!(frame.len(), 2);
}
