pub mod manager;
pub mod serial;
pub mod transport;
pub mod udp;

pub use manager::{ConnectionEndpoint, DeviceManager, DeviceProfile, LaserSession, TransferProgress};
pub use serial::{
    discover_ftdi_ports, is_supported_ftdi, list_all_serial_ports, DiscoveredUsbDevice,
    FtdiSerialTransport, SerialConfig,
};
pub use transport::{
    Direction, LaserTransport, MockErrorKind, MockTransport, WireTap, WireTapEvent,
    DEFAULT_TIMEOUT_MS, FTDI_BAUD_RATE, FTDI_PIDS, FTDI_VID,
};
pub use udp::{
    UdpConfig, UdpNetworkTransport, DEFAULT_DEVICE_UDP_PORT, DEFAULT_LOCAL_UDP_PORT,
};

#[cfg(test)]
mod tests {
    use super::*;
    use bw_protocol::{
        encode_write_register, registers_in_group, DeviceCommand, FramingMode, LaserError,
        RegisterGroup, RegisterReply, TransportPacket, WireProfile,
    };
    use std::net::{Ipv4Addr, UdpSocket};
    use std::sync::atomic::AtomicBool;
    use std::thread;
    use std::time::Duration;

    fn mock_reg_reply_wire(reg: u16, value: u32, profile: WireProfile) -> Vec<u8> {
        let plain = encode_write_register(reg, value).unwrap();
        profile.encode_payload(&plain)
    }

    #[test]
    fn ftdi_vid_pid_filter_matches_lasersoft_driver() {
        assert!(is_supported_ftdi(0x0403, 0x6001));
        assert!(is_supported_ftdi(0x0403, 0x6010));
        assert!(is_supported_ftdi(0x0403, 0x6015));
        assert!(!is_supported_ftdi(0x1A86, 0x7523)); // CH340
        assert!(!is_supported_ftdi(0x0403, 0x9999));
    }

    #[test]
    fn udp_config_rejects_local_ip_collision() {
        let ip = Ipv4Addr::new(192, 168, 1, 100);
        let err = UdpConfig::lasersoft_default(ip, ip).unwrap_err();
        assert!(matches!(err, LaserError::LocalIpCollision(_)));
    }

    #[test]
    fn device_manager_enforces_unique_ip_and_active_selection() {
        let mut mgr = DeviceManager::new();
        let d1 = DeviceProfile {
            id: "m1".to_string(),
            name: "Laser 1".to_string(),
            endpoint: ConnectionEndpoint::Udp(
                UdpConfig::lasersoft_default(
                    Ipv4Addr::new(192, 168, 1, 100),
                    Ipv4Addr::new(192, 168, 1, 10),
                )
                .unwrap(),
            ),
            wire_profile: WireProfile::PhSoft34,
        };
        let d2_dup_ip = DeviceProfile {
            id: "m2".to_string(),
            name: "Laser 2".to_string(),
            endpoint: ConnectionEndpoint::Udp(
                UdpConfig::lasersoft_default(
                    Ipv4Addr::new(192, 168, 1, 100),
                    Ipv4Addr::new(192, 168, 1, 11),
                )
                .unwrap(),
            ),
            wire_profile: WireProfile::PhSoft34,
        };

        mgr.add_device(d1).unwrap();
        assert_eq!(mgr.active_device().unwrap().id, "m1");
        assert!(matches!(
            mgr.add_device(d2_dup_ip),
            Err(LaserError::DuplicateDeviceAddress(_))
        ));
    }

    #[test]
    fn session_com5_raw_stream_phsoft34_register_read() {
        let mut mock = MockTransport::new("MOCK:COM5").with_framing(FramingMode::RawStream);
        mock.push_rx_ok(vec![0xF0, 0x37, 0x32, 0x36, 0x36, 0x36, 0x24, 0x36, 0x36]);

        let mut session = LaserSession::new(mock, WireProfile::PhSoft34);
        session.connect().unwrap();

        let reply = session.read_register(0x0200).unwrap();
        assert_eq!(
            reply,
            RegisterReply {
                register: 0x0200,
                raw_u32: 0x0003_8000,
                raw_bytes: [0x00, 0x00, 0x0E, 0x00, 0x00],
            }
        );
        assert_eq!(
            session.transport_mut().sent_frames[0],
            vec![0xF0, 0x36, 0x32, 0x36]
        );
    }

    #[test]
    fn session_reads_card_identity_and_live_telemetry() {
        let mut mock = MockTransport::new("MOCK:COM5").with_framing(FramingMode::RawStream);
        for reg in registers_in_group(RegisterGroup::CardIdentity) {
            let val = match reg {
                0x0183 => 0x3936_3838,
                0x0184 => 0x0000_3639,
                0x0185 => 0x3030_3030,
                0x0186 => 0x3030_0000,
                _ => 0,
            };
            mock.push_rx_ok(mock_reg_reply_wire(reg, val, WireProfile::PhSoft34));
        }

        let mut tel_regs = registers_in_group(RegisterGroup::Status);
        tel_regs.extend(registers_in_group(RegisterGroup::Telemetry));
        tel_regs.push(0x0026);
        tel_regs.push(0x0036);
        for reg in tel_regs {
            let val = match reg {
                0x0200 => 0x0003_8000,
                0x0223 => 150_250,
                0x0233 => 80_500,
                0x0026 => 1_300_000,
                0x0036 => 900_000,
                _ => 0,
            };
            mock.push_rx_ok(mock_reg_reply_wire(reg, val, WireProfile::PhSoft34));
        }

        let mut session = LaserSession::new(mock, WireProfile::PhSoft34);
        session.connect().unwrap();

        let id = session.read_card_identity();
        assert_eq!(id.machine_key, "968869");
        assert_eq!(id.secondary_code, "000000");

        let tel = session.read_live_telemetry();
        assert_eq!(tel.status_flags, Some(0x0003_8000));
        assert_eq!(tel.head_x_mm, Some(150.25));
        assert_eq!(tel.head_y_mm, Some(80.5));
        assert_eq!(tel.work_area_x_mm, Some(1300.0));
        assert_eq!(tel.work_area_y_mm, Some(900.0));
    }

    #[test]
    fn session_capture_snapshot_and_diff() {
        let mut mock1 = MockTransport::new("MOCK:COM5").with_framing(FramingMode::RawStream);
        for reg in registers_in_group(RegisterGroup::Status) {
            mock1.push_rx_ok(mock_reg_reply_wire(
                reg,
                if reg == 0x0200 { 1 } else { 0 },
                WireProfile::PhSoft34,
            ));
        }
        let mut s1 = LaserSession::new(mock1, WireProfile::PhSoft34);
        s1.connect().unwrap();
        let snap1 = s1.capture_snapshot(&[RegisterGroup::Status]);

        let mut mock2 = MockTransport::new("MOCK:COM5").with_framing(FramingMode::RawStream);
        for reg in registers_in_group(RegisterGroup::Status) {
            mock2.push_rx_ok(mock_reg_reply_wire(
                reg,
                if reg == 0x0200 { 2 } else { 0 },
                WireProfile::PhSoft34,
            ));
        }
        let mut s2 = LaserSession::new(mock2, WireProfile::PhSoft34);
        s2.connect().unwrap();
        let snap2 = s2.capture_snapshot(&[RegisterGroup::Status]);

        let diff = snap1.diff(&snap2);
        assert_eq!(diff.len(), 1);
        assert_eq!(diff[0].register, 0x0200);
        assert_eq!(diff[0].before, Some(1));
        assert_eq!(diff[0].after, Some(2));
    }

    #[test]
    fn session_write_register_verified_enforces_readonly_and_readback() {
        let mut mock = MockTransport::new("MOCK:COM5").with_framing(FramingMode::RawStream);
        mock.push_rx_ok(vec![WireProfile::PhSoft34.encode_byte(0xC6)]);
        mock.push_rx_ok(mock_reg_reply_wire(0x0026, 1_200_000, WireProfile::PhSoft34));
        mock.push_rx_ok(vec![WireProfile::PhSoft34.encode_byte(0xC6)]);
        mock.push_rx_ok(mock_reg_reply_wire(0x0036, 500_000, WireProfile::PhSoft34));

        let mut session = LaserSession::new(mock, WireProfile::PhSoft34);
        session.connect().unwrap();

        assert!(matches!(
            session.write_register_verified(0x0200, 123),
            Err(LaserError::InvalidParameter(_))
        ));

        let ok = session.write_register_verified(0x0026, 1_200_000).unwrap();
        assert_eq!(ok.raw_u32, 1_200_000);

        assert!(matches!(
            session.write_register_verified(0x0036, 900_000),
            Err(LaserError::Transmission(_))
        ));
    }

    #[test]
    fn session_probe_and_chunked_upload_with_mock_transport() {
        let mut mock = MockTransport::new("MOCK:COM3");
        let reply_pkt =
            TransportPacket::from_payload(vec![0xDA, 0x01, 0x04, 0x00, 0, 0, 0x0E, 0, 0]);
        mock.push_rx_ok(reply_pkt.to_wire_bytes(WireProfile::PhSoft34));
        mock.push_rx_ok(vec![WireProfile::PhSoft34.encode_byte(0xC6)]);
        mock.push_rx_ok(vec![WireProfile::PhSoft34.encode_byte(0xC6)]);

        let mut session = LaserSession::new(mock, WireProfile::PhSoft34);
        session.connect().unwrap();
        let resp = session
            .send_command(&DeviceCommand::GetDeviceStatus)
            .unwrap();
        assert_eq!(resp, vec![0xDA, 0x01, 0x04, 0x00, 0, 0, 0x0E, 0, 0]);

        let payload = vec![0x55; 1500];
        let cancel = AtomicBool::new(false);
        let mut events = Vec::new();
        session
            .download_document("TEST.UD", &payload, &cancel, |p| events.push(p))
            .unwrap();

        assert_eq!(events.len(), 2);
        assert_eq!(events[0].bytes_sent, 1024);
        assert_eq!(events[1].bytes_sent, 1500);
        assert_eq!(events[1].total_chunks, 2);
    }

    #[test]
    fn udp_loopback_end_to_end_checksum_roundtrip() {
        let mock_ctrl = UdpSocket::bind("127.0.0.1:0").unwrap();
        let ctrl_port = mock_ctrl.local_addr().unwrap().port();
        mock_ctrl
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();

        let handle = thread::spawn(move || {
            let mut buf = [0u8; 1024];
            let (n, peer) = mock_ctrl.recv_from(&mut buf).unwrap();
            let req = TransportPacket::from_wire_bytes(&buf[..n], WireProfile::PhSoft34).unwrap();
            let mut reply_payload = req.payload;
            reply_payload.push(0x42);
            let resp = TransportPacket::from_payload(reply_payload);
            mock_ctrl
                .send_to(&resp.to_wire_bytes(WireProfile::PhSoft34), peer)
                .unwrap();
        });

        let cfg = UdpConfig::new_for_loopback(ctrl_port, 0, Duration::from_secs(2));
        let transport = UdpNetworkTransport::new(cfg);
        let mut session = LaserSession::new(transport, WireProfile::PhSoft34);
        session.connect().unwrap();

        let resp = session.send_command(&DeviceCommand::ReadCardInfo).unwrap();
        assert_eq!(resp, vec![0xDA, 0x00, 0x03, 0x65, 0x42]);
        handle.join().unwrap();
    }

    #[test]
    fn usb_raw_stream_two_phase_download_and_start_work_without_rx_timeout() {
        let mock = MockTransport::new("MOCK:COM5").with_framing(FramingMode::RawStream);
        let mut session = LaserSession::new(mock, WireProfile::PhSoft34);
        session.connect().unwrap();

        let work = vec![0xC0, 0x01, 0xE7, 0x00, 0xD7];
        let cancel = AtomicBool::new(false);
        let mut events = Vec::new();
        session
            .download_job_with_header("CORTE01", &work, 120.0, 80.0, &cancel, |p| events.push(p))
            .unwrap();

        assert!(!events.is_empty());
        assert_eq!(
            events.last().unwrap().bytes_sent,
            events.last().unwrap().total_bytes
        );

        let rx = session
            .send_command(&DeviceCommand::Realtime(bw_protocol::RealtimeCommand::StartWork))
            .unwrap();
        assert!(rx.is_empty());

        let sent = &session.transport_mut().sent_frames;
        assert!(sent.len() >= 3);
        let phase1_first = WireProfile::PhSoft34.decode_payload(&sent[0]);
        assert_eq!(&phase1_first[..2], &[0xE8, 0x02]);
        let start_cmd = WireProfile::PhSoft34.decode_payload(sent.last().unwrap());
        assert_eq!(start_cmd, vec![0xD8, 0x43]);
    }
}
