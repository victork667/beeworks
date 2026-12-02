pub mod commands;
pub mod encoding;
pub mod error;
pub mod frame;
pub mod registers;
pub mod telemetry;

pub use commands::{
    decode_register_replies, encode_download_header_envelope, encode_read_register,
    encode_read_registers, regs, AxisCalibration, AxisCode, CardInfo, CardState, DatumDirection,
    DeviceCommand, DocumentOp, EngraveDirection, FactoryConfig, LayerParams, MotorControlMode,
    PulseEdge, RealtimeCommand, RegisterReply, SignalPolarity, TubeType, WorkMode, WorkState,
};
pub use encoding::{
    decode_i32_um, decode_u14, decode_u32_5byte, encode_i32_um, encode_power_pct, encode_u14,
    encode_u32_5byte, swap_bit0_bit7, swap_bit3_bit4, WireProfile,
};
pub use error::{LaserError, Result};
pub use frame::{
    checksum16, chunk_payload, AckCode, FramingMode, TransportPacket, DEFAULT_CHUNK_SIZE,
    MAX_UDP_RX_BUFFER,
};
pub use registers::{
    all_catalog_registers, encode_write_register, encode_write_registers, lookup_register,
    registers_in_group, AccessMode, RegisterDef, RegisterDiff, RegisterGroup, RegisterSnapshot,
    RegisterSnapshotEntry, ValueScale, REGISTER_CATALOG,
};
pub use telemetry::{
    calc_pulse_unit_um, calc_rotary_pulse_unit_um, calc_rotary_pulses_per_round,
    validate_axis_calibration, validate_factory_config, BacklashEntry, DecodedCardIdentity,
    LiveTelemetry, SmallCircleSpeedLimit,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn u14_roundtrip_and_bounds() {
        for v in [0u16, 1, 127, 128, 0x0200, 16383] {
            let enc = encode_u14(v).unwrap();
            assert_eq!(enc[0] & 0x80, 0);
            assert_eq!(enc[1] & 0x80, 0);
            assert_eq!(decode_u14(enc).unwrap(), v);
        }
        assert!(encode_u14(0x4000).is_err());
        assert!(decode_u14([0x80, 0x00]).is_err());
    }

    #[test]
    fn u32_and_i32_5byte_roundtrip() {
        for v in [0u32, 1, 0x7F, 0x3FFF, 0x0003_8000, 1_000_000, u32::MAX] {
            let enc = encode_u32_5byte(v);
            assert!(enc.iter().all(|&b| (b & 0x80) == 0));
            assert_eq!(decode_u32_5byte(enc).unwrap(), v);
        }
        for um in [-250_000i32, -1, 0, 1, 500_000] {
            let enc = encode_i32_um(um);
            assert_eq!(decode_i32_um(enc).unwrap(), um);
        }
        assert!(decode_u32_5byte([0x10, 0, 0, 0, 0]).is_err());
        assert!(decode_u32_5byte([0, 0x80, 0, 0, 0]).is_err());
    }

    #[test]
    fn swizzle_roundtrip_all_profiles() {
        let sample: Vec<u8> = (0u8..=255).collect();
        for profile in [
            WireProfile::PhSoft34,
            WireProfile::PhSoft38,
            WireProfile::PhSoftRaw,
            WireProfile::RuidaSwizzle0x88,
        ] {
            let enc = profile.encode_payload(&sample);
            let dec = profile.decode_payload(&enc);
            assert_eq!(dec, sample);
        }
    }

    #[test]
    fn com5_live_captured_phsoft34_vectors_match() {
        let plain_tx = encode_read_register(0x0200).unwrap();
        assert_eq!(plain_tx, [0xDA, 0x00, 0x04, 0x00]);
        let wire_tx = WireProfile::PhSoft34.encode_payload(&plain_tx);
        assert_eq!(wire_tx, vec![0xF0, 0x36, 0x32, 0x36]);

        let wire_rx = [0xF0, 0x37, 0x32, 0x36, 0x36, 0x36, 0x24, 0x36, 0x36];
        let plain_rx = WireProfile::PhSoft34.decode_payload(&wire_rx);
        assert_eq!(
            plain_rx,
            vec![0xDA, 0x01, 0x04, 0x00, 0x00, 0x00, 0x0E, 0x00, 0x00]
        );

        let replies = decode_register_replies(&plain_rx).unwrap();
        assert_eq!(replies.len(), 1);
        assert_eq!(
            replies[0],
            RegisterReply {
                register: 0x0200,
                raw_u32: 0x0003_8000,
                raw_bytes: [0x00, 0x00, 0x0E, 0x00, 0x00],
            }
        );
    }

    #[test]
    fn write_register_roundtrips_with_decode_register_replies() {
        let frame = encode_write_register(0x0026, 900_000).unwrap();
        let decoded = decode_register_replies(&frame).unwrap();
        assert_eq!(decoded.len(), 1);
        assert_eq!(decoded[0].register, 0x0026);
        assert_eq!(decoded[0].raw_u32, 900_000);
    }

    #[test]
    fn card_identity_decodes_com5_live_values() {
        let make = |reg, val| RegisterReply {
            register: reg,
            raw_u32: val,
            raw_bytes: encode_u32_5byte(val),
        };
        let replies = vec![
            make(0x0183, 0x3936_3838),
            make(0x0184, 0x0000_3639),
            make(0x0185, 0x3030_3030),
            make(0x0186, 0x3030_0000),
            make(0x0187, 0x3030_3030),
            make(0x0188, 0x3030_3030),
            make(0x01C0, 0x0000_0065),
            make(0x0189, 0x0000_0000),
            make(0x0307, 2004),
            make(0x01E5, 580),
        ];
        let id = DecodedCardIdentity::from_replies(&replies);
        assert_eq!(id.machine_key, "968869");
        assert_eq!(id.secondary_code, "000000");
        assert_eq!(id.tertiary_code, "00000000");
        assert_eq!(id.date_code_a, Some(0x65));
        assert_eq!(id.status_mode, Some(4));
        assert_eq!(id.board_revision_offset, Some(5));
        assert_eq!(id.lock_periods, Some(0));
    }

    #[test]
    fn live_telemetry_scales_signed_micrometers_to_mm() {
        let make = |reg, val: u32| RegisterReply {
            register: reg,
            raw_u32: val,
            raw_bytes: encode_u32_5byte(val),
        };
        let replies = vec![
            make(0x0200, 0x0003_8000),
            make(0x0223, 125_500),
            make(0x0233, (-15_250i32) as u32),
            make(0x0221, 10_000),
            make(0x0231, 20_000),
            make(0x0026, 1_300_000),
            make(0x0036, 900_000),
        ];
        let tel = LiveTelemetry::from_replies(&replies);
        assert_eq!(tel.status_flags, Some(0x0003_8000));
        assert_eq!(tel.head_x_mm, Some(125.5));
        assert_eq!(tel.head_y_mm, Some(-15.25));
        assert_eq!(tel.origin_x_mm, Some(10.0));
        assert_eq!(tel.origin_y_mm, Some(20.0));
        assert_eq!(tel.work_area_x_mm, Some(1300.0));
        assert_eq!(tel.work_area_y_mm, Some(900.0));
    }

    #[test]
    fn snapshot_diff_detects_modified_added_and_removed_entries() {
        let before = RegisterSnapshot {
            captured_at_unix: 100,
            endpoint: "USB:COM5".to_string(),
            wire_profile: WireProfile::PhSoft34,
            entries: vec![
                RegisterSnapshotEntry {
                    register: 0x0026,
                    name: "work_area_x_um".to_string(),
                    group: "AxisRangeAndLimits".to_string(),
                    raw_u32: Some(1_000_000),
                    error: None,
                },
                RegisterSnapshotEntry {
                    register: 0x0200,
                    name: "status_flags".to_string(),
                    group: "Status".to_string(),
                    raw_u32: Some(1),
                    error: None,
                },
            ],
        };
        let after = RegisterSnapshot {
            captured_at_unix: 200,
            endpoint: "USB:COM5".to_string(),
            wire_profile: WireProfile::PhSoft34,
            entries: vec![
                RegisterSnapshotEntry {
                    register: 0x0026,
                    name: "work_area_x_um".to_string(),
                    group: "AxisRangeAndLimits".to_string(),
                    raw_u32: Some(1_300_000),
                    error: None,
                },
                RegisterSnapshotEntry {
                    register: 0x0036,
                    name: "work_area_y_um".to_string(),
                    group: "AxisRangeAndLimits".to_string(),
                    raw_u32: Some(900_000),
                    error: None,
                },
            ],
        };
        let diff = before.diff(&after);
        assert_eq!(diff.len(), 3);
        assert_eq!(diff[0].register, 0x0026);
        assert_eq!(diff[0].before, Some(1_000_000));
        assert_eq!(diff[0].after, Some(1_300_000));
        assert_eq!(diff[1].register, 0x0036);
        assert_eq!(diff[1].before, None);
        assert_eq!(diff[1].after, Some(900_000));
        assert_eq!(diff[2].register, 0x0200);
        assert_eq!(diff[2].before, Some(1));
        assert_eq!(diff[2].after, None);
    }

    #[test]
    fn calibration_calculators_and_validators() {
        let p = calc_pulse_unit_um(12.5, 100.0, 99.5).unwrap();
        assert!((p - 12.4375).abs() < 1e-9);
        assert!(calc_pulse_unit_um(0.0, 100.0, 99.5).is_err());

        let ppr = calc_rotary_pulses_per_round(6400, 48.0, 16.0).unwrap();
        assert!((ppr - 19200.0).abs() < 1e-9);
        let rot_um = calc_rotary_pulse_unit_um(ppr, 80.0).unwrap();
        assert!((rot_um - 13.089969).abs() < 1e-6);

        let mut axis = AxisCalibration {
            axis: AxisCode::X,
            pulse_unit_um: 12.5,
            range_mm: 1300.0,
            max_start_speed_mms: 20.0,
            max_acc_mms2: 5000.0,
            max_speed_mms: 500.0,
            key_move_speed_mms: 100.0,
            datum_direction: DatumDirection::Negative,
            key_direction: DatumDirection::Positive,
            limit_offset_mm: 2.0,
            reset_enabled: true,
            pulse_edge: PulseEdge::Falling,
        };
        assert!(validate_axis_calibration(&axis).is_ok());

        let mut cfg = FactoryConfig {
            tube_type: TubeType::GlassTube,
            laser_freq_hz: 20_000,
            laser_max_power_pct: 95.0,
            limit_signal_polarity: SignalPolarity::ActiveLow,
            motor_control_mode: MotorControlMode::PwmAndDir,
            io_cover_protect: true,
            io_exhaust_fan: true,
            io_water_protect: true,
            axes: vec![axis.clone()],
        };
        assert!(validate_factory_config(&cfg).is_ok());

        cfg.axes.push(axis.clone());
        assert!(validate_factory_config(&cfg).is_err());

        axis.key_move_speed_mms = 600.0;
        assert!(validate_axis_calibration(&axis).is_err());
    }

    #[test]
    fn packet_framing_and_checksum_validation() {
        let payload = vec![0xDA, 0x00, 0x04, 0x00];
        let pkt = TransportPacket::from_payload(payload.clone());
        for profile in [
            WireProfile::PhSoft34,
            WireProfile::PhSoft38,
            WireProfile::PhSoftRaw,
            WireProfile::RuidaSwizzle0x88,
        ] {
            let wire = pkt.to_wire_bytes(profile);
            let parsed = TransportPacket::from_wire_bytes(&wire, profile).unwrap();
            assert_eq!(parsed.payload, payload);

            let mut corrupted = wire.clone();
            corrupted[3] ^= 0x01;
            assert!(matches!(
                TransportPacket::from_wire_bytes(&corrupted, profile),
                Err(LaserError::ChecksumMismatch { .. })
            ));
        }
        assert!(TransportPacket::from_wire_bytes(&[0x00], WireProfile::PhSoft34).is_err());
    }

    #[test]
    fn chunking_respects_1024_limit() {
        let data = vec![0xAA; 2500];
        let chunks = chunk_payload(&data, DEFAULT_CHUNK_SIZE);
        assert_eq!(chunks.len(), 3);
        assert_eq!(chunks[0].len(), 1024);
        assert_eq!(chunks[1].len(), 1024);
        assert_eq!(chunks[2].len(), 452);
    }

    #[test]
    fn layer_params_enforces_lasersoft_rules() {
        let mut layer = LayerParams {
            pen_index: 0,
            work_mode: WorkMode::Engrave,
            is_output: true,
            air_blow: true,
            use_laser1: true,
            use_laser2: false,
            speed_mms: 200.0,
            laser1_work_power_pct: 40.0,
            laser1_corner_power_pct: 20.0,
            laser2_work_power_pct: 0.0,
            laser2_corner_power_pct: 0.0,
            overlap_mm: 0.0,
            laser_on_delay_ms: 0.0,
            laser_off_delay_ms: 0.0,
            scan_gap_mm: 0.08,
            engrave_direction: EngraveDirection::XSwing,
        };
        assert!(layer.validate(false).is_ok());
        assert!(matches!(
            layer.validate(true),
            Err(LaserError::UnclosedShapeInEngrave)
        ));
        layer.work_mode = WorkMode::Cut;
        assert!(layer.validate(true).is_ok());
        layer.laser1_corner_power_pct = 50.0;
        assert!(matches!(
            layer.validate(false),
            Err(LaserError::InvalidParameter(_))
        ));
    }

    #[test]
    fn lasersoft_realtime_and_document_opcodes_match_reference() {
        assert_eq!(
            DeviceCommand::ListDocuments.encode_command().unwrap(),
            vec![0xDA, 0x00, 0x04, 0x05]
        );
        assert_eq!(
            DeviceCommand::Realtime(RealtimeCommand::StartWork)
                .encode_command()
                .unwrap(),
            vec![0xD8, 0x43]
        );
        assert_eq!(
            DeviceCommand::Realtime(RealtimeCommand::RunBox)
                .encode_command()
                .unwrap(),
            vec![0xD8, 0x40]
        );
        assert_eq!(
            DeviceCommand::Realtime(RealtimeCommand::ClipBox)
                .encode_command()
                .unwrap(),
            vec![0xD8, 0x41]
        );
        assert_eq!(
            DeviceCommand::Realtime(RealtimeCommand::PauseContinue)
                .encode_command()
                .unwrap(),
            vec![0xD8, 0x44]
        );
        assert_eq!(
            DeviceCommand::Realtime(RealtimeCommand::Stop)
                .encode_command()
                .unwrap(),
            vec![0xD8, 0x44, 0xD8, 0x45]
        );
        assert_eq!(
            DeviceCommand::Realtime(RealtimeCommand::Datum)
                .encode_command()
                .unwrap(),
            vec![0xD8, 0x5E]
        );
        assert_eq!(
            DeviceCommand::DocumentControl {
                op: DocumentOp::Start,
                filename: Some("2".to_string()),
            }
            .encode_command()
            .unwrap(),
            vec![0xE8, 0x00, 0x00, 0x02, 0x00, 0x02]
        );
        assert_eq!(
            DeviceCommand::DocumentControl {
                op: DocumentOp::Start,
                filename: Some("BEEWORK".to_string()),
            }
            .encode_command()
            .unwrap(),
            vec![0xD8, 0x43]
        );
        assert_eq!(
            DeviceCommand::DocumentControl {
                op: DocumentOp::Delete,
                filename: Some("3".to_string()),
            }
            .encode_command()
            .unwrap(),
            vec![0xE8, 0x03, 0x00, 0x03]
        );
        assert_eq!(
            DeviceCommand::DocumentControl {
                op: DocumentOp::Format,
                filename: None,
            }
            .encode_command()
            .unwrap(),
            vec![0xE8, 0x00, 0x00, 0x00, 0x00, 0x00]
        );

        assert!(DeviceCommand::GetDeviceStatus.expects_usb_rx_reply());
        assert!(!DeviceCommand::Realtime(RealtimeCommand::StartWork).expects_usb_rx_reply());
        assert!(!DeviceCommand::DocumentControl {
            op: DocumentOp::Start,
            filename: None,
        }
        .expects_usb_rx_reply());
    }

    #[test]
    fn download_header_envelope_builds_paramdl_phase1_and_validates_name() {
        let env = encode_download_header_envelope("TESTJOB", 120.0, 80.0).unwrap();
        assert_eq!(&env[..2], &[0xE8, 0x02]);
        // 2 (E8 02) + 30 (preview meta) + 3200 (160x160 1bpp) = 3232 before E7 01
        assert_eq!(&env[3232..3234], &[0xE7, 0x01]);
        assert_eq!(&env[3234..], b"TESTJOB\x00\x00");

        assert!(encode_download_header_envelope("   ", 10.0, 10.0).is_err());
        assert!(encode_download_header_envelope(&"A".repeat(33), 10.0, 10.0).is_err());
    }
}
