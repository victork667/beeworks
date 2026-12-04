use bw_cad::{
    align_entities, boolean_paths, find_snap, offset_path, AlignOp, BooleanOpKind,
    CommandHistory, Document, Path2D, Point2, SnapConfig,
};
use bw_cam::{
    auto_fix_minimal_entities, build_cam_plan, compile_to_phsoft, CheckConfig, LeadType,
    OptimizeConfig, SortAlgorithm,
};
use bw_comm::{
    discover_ftdi_ports, list_all_serial_ports, Direction, FtdiSerialTransport, LaserSession,
    LaserTransport, SerialConfig, UdpConfig, UdpNetworkTransport, WireTap, WireTapEvent,
    DEFAULT_DEVICE_UDP_PORT, DEFAULT_LOCAL_UDP_PORT, DEFAULT_TIMEOUT_MS, FTDI_BAUD_RATE,
};
use bw_import::{import_file, DxfUnitMode, ImportOptions};
use bw_protocol::{
    calc_pulse_unit_um, calc_rotary_pulse_unit_um, calc_rotary_pulses_per_round,
    decode_register_replies, regs, DeviceCommand, FramingMode, RegisterGroup, RegisterReply,
    RegisterSnapshot, TransportPacket, WireProfile, WorkMode,
};
use clap::{Args, Parser, Subcommand, ValueEnum};
use std::fs;
use std::net::{Ipv4Addr, UdpSocket};
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

#[derive(Parser)]
#[command(
    name = "beeworks-cli",
    version,
    about = "BeeWorks CLI: laser controller diagnostics, calibration, CAD engine, and multi-format import"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Lists serial COM ports and highlights LaserSoft/BeeWorks-compatible FTDI USB adapters (VID_0403)
    Scan,
    /// Connects to a controller via USB FTDI (auto-detected if omitted) or UDP and runs a read-only probe
    Probe(ProbeArgs),
    /// Reads raw controller status, card info, and live state registers (100% read-only)
    Info(InfoArgs),
    /// Reads decoded card identity and millimeter-scaled live telemetry (100% read-only)
    Telemetry(InfoArgs),
    /// Captures all known controller registers into a JSON snapshot file (100% read-only)
    DumpParams(DumpParamsArgs),
    /// Compares two saved JSON parameter snapshots offline
    DiffParams(DiffParamsArgs),
    /// Calculates adjusted pulse unit (um/pulse) from expected vs measured cut length
    CalPulse(CalPulseArgs),
    /// Calculates rotary pulses per round and optional rotary pulse unit (um/pulse)
    CalRotary(CalRotaryArgs),
    /// Imports SVG, DXF, PLT, PWJ/PWJX, PDF, AI, EPS, CDR or raster image into canonical BeeWorks document
    Import(ImportCmdArgs),
    /// Runs an offline Corel-style CAD demonstration (booleans, kerf offset, align, snap, undo/redo)
    CadDemo,
    /// Plans CAM toolpaths, optimizes In-to-Out + 2-Opt, simulates time/cost, and compiles PhSoft34 for a file
    CamPlan(CamPlanArgs),
    /// Runs an offline CAM pipeline demonstration (defect check, In-to-Out, lead-in, PhSoft34 compilation)
    CamDemo,
    /// Runs a local UDP loopback self-test verifying framing, 7-bit encoding, and checksum16
    UdpEchoTest,
}

#[derive(Copy, Clone, ValueEnum)]
enum ProfileArg {
    Phsoft34,
    Phsoft38,
    PhsoftRaw,
    Ruida,
}

impl From<ProfileArg> for WireProfile {
    fn from(value: ProfileArg) -> Self {
        match value {
            ProfileArg::Phsoft34 => WireProfile::PhSoft34,
            ProfileArg::Phsoft38 => WireProfile::PhSoft38,
            ProfileArg::PhsoftRaw => WireProfile::PhSoftRaw,
            ProfileArg::Ruida => WireProfile::RuidaSwizzle0x88,
        }
    }
}

#[derive(Copy, Clone, ValueEnum)]
enum ProbeCmd {
    CardInfo,
    Status,
    ListDocs,
}

#[derive(Copy, Clone, ValueEnum)]
enum DxfUnitArg {
    Auto,
    Mm,
    Inch,
}

impl From<DxfUnitArg> for DxfUnitMode {
    fn from(value: DxfUnitArg) -> Self {
        match value {
            DxfUnitArg::Auto => DxfUnitMode::Auto,
            DxfUnitArg::Mm => DxfUnitMode::Millimeters,
            DxfUnitArg::Inch => DxfUnitMode::Inches,
        }
    }
}

#[derive(Args)]
struct ConnectionArgs {
    #[arg(long, conflicts_with = "udp")]
    usb: Option<String>,
    #[arg(long, default_value_t = FTDI_BAUD_RATE)]
    baud: u32,
    #[arg(long, conflicts_with = "usb")]
    udp: Option<Ipv4Addr>,
    #[arg(long, default_value = "0.0.0.0")]
    local_ip: Ipv4Addr,
    #[arg(long, default_value_t = DEFAULT_DEVICE_UDP_PORT)]
    port: u16,
    #[arg(long, default_value_t = DEFAULT_LOCAL_UDP_PORT)]
    local_port: u16,
    #[arg(long, value_enum, default_value_t = ProfileArg::Phsoft34)]
    profile: ProfileArg,
    #[arg(long)]
    hex_dump: bool,
}

#[derive(Args)]
struct ProbeArgs {
    #[command(flatten)]
    conn: ConnectionArgs,
    #[arg(long, value_enum, default_value_t = ProbeCmd::Status)]
    cmd: ProbeCmd,
    #[arg(long)]
    reg: Option<String>,
    #[arg(long)]
    raw_hex: Option<String>,
    #[arg(long, default_value_t = DEFAULT_TIMEOUT_MS)]
    timeout_ms: u64,
}

#[derive(Args)]
struct InfoArgs {
    #[command(flatten)]
    conn: ConnectionArgs,
    #[arg(long, default_value_t = 400)]
    timeout_ms: u64,
}

#[derive(Args)]
struct DumpParamsArgs {
    #[command(flatten)]
    conn: ConnectionArgs,
    #[arg(long)]
    out: PathBuf,
    #[arg(long, default_value_t = 400)]
    timeout_ms: u64,
}

#[derive(Args)]
struct DiffParamsArgs {
    before: PathBuf,
    after: PathBuf,
}

#[derive(Args)]
struct CalPulseArgs {
    #[arg(long)]
    current_um: f64,
    #[arg(long)]
    expected_mm: f64,
    #[arg(long)]
    measured_mm: f64,
}

#[derive(Args)]
struct CalRotaryArgs {
    #[arg(long)]
    microsteps: u32,
    #[arg(long)]
    driven_teeth: f64,
    #[arg(long)]
    motor_teeth: f64,
    #[arg(long)]
    diameter_mm: Option<f64>,
}

#[derive(Clone, Copy, ValueEnum)]
enum LeadArg {
    None,
    Line,
    Arc90,
    ArcPlusLine,
}

impl From<LeadArg> for LeadType {
    fn from(v: LeadArg) -> Self {
        match v {
            LeadArg::None => LeadType::None,
            LeadArg::Line => LeadType::Line,
            LeadArg::Arc90 => LeadType::Arc90,
            LeadArg::ArcPlusLine => LeadType::ArcPlusLine,
        }
    }
}

#[derive(Args)]
struct CamPlanArgs {
    /// Input vector/image file path (SVG, DXF, PLT, PDF, AI, PNG, etc.)
    file: PathBuf,
    /// Kerf width in millimeters (`0.0` disables kerf compensation)
    #[arg(long, default_value_t = 0.0)]
    kerf_mm: f64,
    /// Lead-in/out profile for closed cuts
    #[arg(long, value_enum, default_value_t = LeadArg::Line)]
    lead: LeadArg,
    /// Lead-in length in mm
    #[arg(long, default_value_t = 2.0)]
    lead_in_mm: f64,
    /// Lead-out length in mm
    #[arg(long, default_value_t = 1.5)]
    lead_out_mm: f64,
    /// Automatically remove empty/micro/duplicate contours before planning
    #[arg(long)]
    auto_fix: bool,
    /// Machine hourly rate for quoting
    #[arg(long, default_value_t = 120.0)]
    hourly_rate: f64,
    /// Material cost per m^2 for quoting
    #[arg(long, default_value_t = 45.0)]
    material_cost_m2: f64,
    /// Optional path to write the full JSON CAM plan
    #[arg(long)]
    out_json: Option<PathBuf>,
    /// Optional path to write compiled PhSoft34 raw job bytes
    #[arg(long)]
    out_bin: Option<PathBuf>,
}

#[derive(Args)]
struct ImportCmdArgs {
    file: PathBuf,
    #[arg(long)]
    out_json: Option<PathBuf>,
    #[arg(long)]
    center: bool,
    #[arg(long, default_value_t = 0.05)]
    merge_tol: f64,
    #[arg(long, default_value_t = 0.01)]
    dedup_tol: f64,
    #[arg(long, value_enum, default_value_t = DxfUnitArg::Auto)]
    dxf_unit: DxfUnitArg,
}

fn format_hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn parse_hex_bytes(input: &str) -> Result<Vec<u8>, String> {
    let cleaned: String = input.chars().filter(|c| !c.is_whitespace()).collect();
    if cleaned.is_empty() || !cleaned.len().is_multiple_of(2) {
        return Err("raw-hex must contain an even number of hex digits".to_string());
    }
    (0..cleaned.len())
        .step_by(2)
        .map(|i| {
            u8::from_str_radix(&cleaned[i..i + 2], 16)
                .map_err(|e| format!("invalid hex byte '{}': {e}", &cleaned[i..i + 2]))
        })
        .collect()
}

fn parse_register_id(input: &str) -> Result<u16, String> {
    let trimmed = input.trim();
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        u16::from_str_radix(hex, 16).map_err(|e| format!("invalid hex register '{input}': {e}"))
    } else {
        trimmed
            .parse::<u16>()
            .map_err(|e| format!("invalid register '{input}': {e}"))
    }
}

fn build_wire_tap(enabled: bool) -> Option<WireTap> {
    if !enabled {
        return None;
    }
    Some(Arc::new(|ev: &WireTapEvent| {
        let dir = match ev.direction {
            Direction::Tx => "TX",
            Direction::Rx => "RX",
        };
        println!("[WIRE {dir} {}B] {}", ev.bytes.len(), format_hex(&ev.bytes));
    }))
}

fn resolve_usb_port(explicit: Option<String>) -> Result<String, Box<dyn std::error::Error>> {
    if let Some(port) = explicit {
        return Ok(port);
    }
    let ftdi = discover_ftdi_ports()?;
    match ftdi.len() {
        0 => Err("no FTDI USB laser port detected; specify --usb <PORT> or --udp <IP>".into()),
        1 => {
            println!(
                "Auto-detected FTDI port: {} (serial={:?})",
                ftdi[0].port_name, ftdi[0].serial_number
            );
            Ok(ftdi[0].port_name.clone())
        }
        n => {
            let names: Vec<&str> = ftdi.iter().map(|d| d.port_name.as_str()).collect();
            Err(format!(
                "found {n} FTDI ports ({}); specify one explicitly with --usb <PORT>",
                names.join(", ")
            )
            .into())
        }
    }
}

fn format_ascii_hint(raw_u32: u32) -> String {
    raw_u32
        .to_be_bytes()
        .iter()
        .map(|&b| {
            if b.is_ascii_graphic() || b == b' ' {
                b as char
            } else {
                '.'
            }
        })
        .collect()
}

fn print_register_group<T: LaserTransport>(
    session: &mut LaserSession<T>,
    title: &str,
    reg_list: &[u16],
) {
    println!("\n=== {title} ===");
    println!(
        "{:<8} {:<12} {:<12} {:<12} {:<8} Bytes(7bit)",
        "Reg", "Hex", "Dec", "mm (i32/1k)", "ASCII"
    );
    for (reg, res) in session.read_registers_one_by_one(reg_list) {
        match res {
            Ok(RegisterReply {
                register,
                raw_u32,
                raw_bytes,
            }) => {
                let mm = (raw_u32 as i32) as f64 / 1000.0;
                println!(
                    "0x{register:04X}   0x{raw_u32:08X}   {raw_u32:<12} {mm:<12.3} {:<8} {}",
                    format_ascii_hint(raw_u32),
                    format_hex(&raw_bytes)
                );
            }
            Err(err) => {
                println!("0x{reg:04X}   N/A ({err})");
            }
        }
    }
}

fn run_session_probe<T: LaserTransport>(
    mut session: LaserSession<T>,
    args: &ProbeArgs,
) -> Result<(), Box<dyn std::error::Error>> {
    println!("Connecting to {} ...", session.endpoint_label());
    session.connect()?;
    println!("Connected.");

    let decoded = if let Some(hex) = &args.raw_hex {
        let raw = parse_hex_bytes(hex)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
        let wire_rx = session.probe_raw(&raw)?;
        println!(
            "Raw wire reply ({} bytes): {}",
            wire_rx.len(),
            format_hex(&wire_rx)
        );
        session.wire_profile().decode_payload(&wire_rx)
    } else if let Some(reg_str) = &args.reg {
        let reg = parse_register_id(reg_str)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
        session.send_command(&DeviceCommand::ReadRegister(reg))?
    } else {
        let cmd = match args.cmd {
            ProbeCmd::CardInfo => DeviceCommand::ReadCardInfo,
            ProbeCmd::Status => DeviceCommand::GetDeviceStatus,
            ProbeCmd::ListDocs => DeviceCommand::ListDocuments,
        };
        session.send_command(&cmd)?
    };

    println!(
        "Decoded protocol reply ({} bytes): {}",
        decoded.len(),
        format_hex(&decoded)
    );
    if let Ok(replies) = decode_register_replies(&decoded) {
        for r in replies {
            println!(
                "  -> Reg 0x{:04X} = 0x{:08X} ({}) | mm={:.3} | ascii={}",
                r.register,
                r.raw_u32,
                r.raw_u32,
                (r.raw_u32 as i32) as f64 / 1000.0,
                format_ascii_hint(r.raw_u32)
            );
        }
    }
    let _ = session.disconnect();
    Ok(())
}

fn run_session_info<T: LaserTransport>(
    mut session: LaserSession<T>,
) -> Result<(), Box<dyn std::error::Error>> {
    println!("Connecting to {} ...", session.endpoint_label());
    session.connect()?;
    println!("Connected (read-only register scan).");

    print_register_group(
        &mut session,
        "STATUS_REGS (ParamMgr_GetDeviceStatus)",
        regs::STATUS_REGS,
    );
    print_register_group(
        &mut session,
        "CARD_INFO_REGS (ReadCode_CardInfo)",
        regs::CARD_INFO_REGS,
    );
    print_register_group(
        &mut session,
        "CARD_STATE_REGS (ReadCode_CardState)",
        regs::CARD_STATE_REGS,
    );

    let _ = session.disconnect();
    Ok(())
}

fn format_opt_mm(val: Option<f64>) -> String {
    val.map(|v| format!("{v:.3} mm"))
        .unwrap_or_else(|| "N/A".to_string())
}

fn run_session_telemetry<T: LaserTransport>(
    mut session: LaserSession<T>,
) -> Result<(), Box<dyn std::error::Error>> {
    println!("Connecting to {} ...", session.endpoint_label());
    session.connect()?;

    let id = session.read_card_identity();
    let tel = session.read_live_telemetry();
    let _ = session.disconnect();

    println!("\n=== Card Identity ===");
    println!("  Machine Key:   {}", id.machine_key);
    println!("  Board Tag:     {}", id.board_tag);
    println!("  Secondary:     {}", id.secondary_code);
    println!("  Tertiary:      {}", id.tertiary_code);
    println!("  Extended Tag:  {}", id.extended_tag);
    println!("  Status Mode:   {:?}", id.status_mode);
    println!("  Lock Periods:  {:?}", id.lock_periods);

    println!("\n=== Live Telemetry ===");
    println!(
        "  Status Flags:  {}",
        tel.status_flags
            .map(|v| format!("0x{v:08X}"))
            .unwrap_or_else(|| "N/A".to_string())
    );
    println!("  Head X:        {}", format_opt_mm(tel.head_x_mm));
    println!("  Head Y:        {}", format_opt_mm(tel.head_y_mm));
    println!("  Origin X:      {}", format_opt_mm(tel.origin_x_mm));
    println!("  Origin Y:      {}", format_opt_mm(tel.origin_y_mm));
    println!("  Work Area X:   {}", format_opt_mm(tel.work_area_x_mm));
    println!("  Work Area Y:   {}", format_opt_mm(tel.work_area_y_mm));
    Ok(())
}

fn run_session_dump_params<T: LaserTransport>(
    mut session: LaserSession<T>,
    out_path: &PathBuf,
) -> Result<(), Box<dyn std::error::Error>> {
    println!("Connecting to {} ...", session.endpoint_label());
    session.connect()?;
    let groups = [
        RegisterGroup::Status,
        RegisterGroup::Telemetry,
        RegisterGroup::CardIdentity,
        RegisterGroup::AxisRangeAndLimits,
        RegisterGroup::FactoryLaserAndIo,
        RegisterGroup::UserCraftsParams,
    ];
    let snapshot = session.capture_snapshot(&groups);
    let _ = session.disconnect();

    let json = serde_json::to_string_pretty(&snapshot)?;
    fs::write(out_path, json)?;
    println!(
        "Saved {} register entries to {}",
        snapshot.entries.len(),
        out_path.display()
    );
    Ok(())
}

fn run_diff_params(args: &DiffParamsArgs) -> Result<(), Box<dyn std::error::Error>> {
    let before: RegisterSnapshot = serde_json::from_str(&fs::read_to_string(&args.before)?)?;
    let after: RegisterSnapshot = serde_json::from_str(&fs::read_to_string(&args.after)?)?;
    let diffs = before.diff(&after);
    if diffs.is_empty() {
        println!("No differences found between snapshots.");
        return Ok(());
    }
    println!(
        "{:<8} {:<24} {:<24} {:<24}",
        "Reg", "Name", "Before", "After"
    );
    for d in diffs {
        let fmt_opt = |o: Option<u32>| {
            o.map(|v| format!("0x{v:08X} ({v})"))
                .unwrap_or_else(|| "N/A".to_string())
        };
        println!(
            "0x{:04X}   {:<24} {:<24} {:<24}",
            d.register,
            d.name,
            fmt_opt(d.before),
            fmt_opt(d.after)
        );
    }
    Ok(())
}

fn run_cal_pulse(args: &CalPulseArgs) -> Result<(), Box<dyn std::error::Error>> {
    let new_um = calc_pulse_unit_um(args.current_um, args.expected_mm, args.measured_mm)?;
    let error_pct = ((args.measured_mm - args.expected_mm) / args.expected_mm) * 100.0;
    println!("Current pulse unit : {:.6} um/pulse", args.current_um);
    println!("Expected length    : {:.3} mm", args.expected_mm);
    println!("Measured length    : {:.3} mm", args.measured_mm);
    println!("Length error       : {error_pct:+.2}%");
    println!("New pulse unit     : {new_um:.6} um/pulse");
    Ok(())
}

fn run_cal_rotary(args: &CalRotaryArgs) -> Result<(), Box<dyn std::error::Error>> {
    let ppr = calc_rotary_pulses_per_round(args.microsteps, args.driven_teeth, args.motor_teeth)?;
    println!("Pulses per round   : {ppr:.2}");
    if let Some(diam) = args.diameter_mm {
        let um = calc_rotary_pulse_unit_um(ppr, diam)?;
        println!("Workpiece diameter : {diam:.3} mm");
        println!("Rotary pulse unit  : {um:.6} um/pulse");
    }
    Ok(())
}

fn run_import_cmd(args: &ImportCmdArgs) -> Result<(), Box<dyn std::error::Error>> {
    let opts = ImportOptions {
        center_on_bed: args.center,
        merge_connected_tolerance_mm: args.merge_tol,
        dedup_tolerance_mm: args.dedup_tol,
        dxf_unit: args.dxf_unit.into(),
        ..Default::default()
    };
    let res = import_file(&args.file, &opts)?;
    println!("=== BeeWorks Import Report ===");
    println!("  File             : {}", args.file.display());
    println!("  Format           : {:?}", res.report.format);
    println!("  Vector entities  : {}", res.report.entity_count);
    println!("  Raster entities  : {}", res.report.raster_count);
    println!("  Layers           : {}", res.report.layer_count);
    println!("  Merged segments  : {}", res.report.merged_segments);
    println!("  Closed shapes    : {}", res.report.closed_shapes);
    println!("  Deduped lines    : {}", res.report.removed_duplicates);
    if let Some(bb) = res.document.all_bbox() {
        println!(
            "  BBox (mm)        : [{:.3}, {:.3}] -> [{:.3}, {:.3}] ({:.3} x {:.3} mm)",
            bb.min_x,
            bb.min_y,
            bb.max_x,
            bb.max_y,
            bb.width(),
            bb.height()
        );
    }
    for layer in &res.document.layers {
        let count = res
            .document
            .entities
            .iter()
            .filter(|e| e.layer_id == layer.id)
            .count();
        let rcount = res
            .document
            .rasters
            .iter()
            .filter(|r| r.layer_id == layer.id)
            .count();
        if count > 0 || rcount > 0 {
            println!(
                "    Layer {:>2} {} ({}) : {:?} | {} vectors, {} rasters",
                layer.id, layer.color_hex, layer.name, layer.params.work_mode, count, rcount
            );
        }
    }
    for w in &res.report.warnings {
        println!("  [WARN] {w}");
    }
    if let Some(out) = &args.out_json {
        fs::write(out, serde_json::to_string_pretty(&res.document)?)?;
        println!("  Saved canonical BeeWorks document to {}", out.display());
    }
    Ok(())
}

fn run_cad_demo() -> Result<(), Box<dyn std::error::Error>> {
    let mut doc = Document::new("BeeWorks CAD Demo", 1300.0, 900.0);
    let mut history = CommandHistory::default();

    let plate = Path2D::rectangle(0.0, 0.0, 120.0, 80.0, 4.0)?;
    let tab = Path2D::rectangle(100.0, 20.0, 40.0, 40.0, 0.0)?;
    let hole = Path2D::ellipse(60.0, 40.0, 12.0, 12.0)?;

    let welded = boolean_paths(&plate, &tab, BooleanOpKind::Weld, 0.02)?;
    let trimmed = boolean_paths(&welded, &hole, BooleanOpKind::Trim, 0.02)?;
    let kerf_out = offset_path(&trimmed, 0.15, 0.02)?;

    let id = doc.add_entity(0, kerf_out, Some("Bracket+Kerf".to_string()));
    history.checkpoint(&doc);
    align_entities(&mut doc, &[id], AlignOp::CenterOnBed)?;

    let bb = doc.selection_bbox(&[id]).unwrap();
    let snap = find_snap(
        Point2::new(bb.center().x + 0.8, bb.center().y - 0.5),
        &doc,
        &[],
        &SnapConfig::default(),
    );

    println!("=== BeeWorks CAD Engine Demo ===");
    println!("  Weld + Trim + Kerf(+0.15mm) subpaths : {}", doc.entities[0].path.subpaths.len());
    println!(
        "  Centered on 1300x900 bed (P)         : center=({:.2}, {:.2}) size=({:.2} x {:.2} mm)",
        bb.center().x,
        bb.center().y,
        bb.width(),
        bb.height()
    );
    if let Some(hit) = snap {
        println!(
            "  Magnetic snap hit                  : {:?} at ({:.2}, {:.2}) dist={:.2} mm",
            hit.kind, hit.point.x, hit.point.y, hit.distance_mm
        );
    }
    assert!(history.undo(&mut doc));
    let before_bb = doc.selection_bbox(&[id]).unwrap();
    println!(
        "  Undo restored original center      : ({:.2}, {:.2})",
        before_bb.center().x,
        before_bb.center().y
    );
    assert!(history.redo(&mut doc));
    println!("  Redo & layer validation            : OK ({} errors)", doc.validate_layers().len());
    Ok(())
}

fn run_cam_plan(args: &CamPlanArgs) -> Result<(), Box<dyn std::error::Error>> {
    let report = import_file(&args.file, &ImportOptions::default())?;
    let mut doc = report.document;
    let check_cfg = CheckConfig::default();
    let fixed = if args.auto_fix {
        auto_fix_minimal_entities(&mut doc, &check_cfg)
    } else {
        0
    };
    let opt_cfg = OptimizeConfig {
        inside_first: true,
        algorithm: SortAlgorithm::TwoOpt,
        auto_start_point: true,
        lead_kind: args.lead.into(),
        lead_in_mm: args.lead_in_mm,
        lead_out_mm: args.lead_out_mm,
        kerf_mm: args.kerf_mm,
        ..Default::default()
    };
    let plan = build_cam_plan(
        &doc,
        &check_cfg,
        &opt_cfg,
        args.hourly_rate,
        args.material_cost_m2,
    );
    println!("=== BeeWorks CAM Plan ===");
    println!(
        "  Source file        : {} ({:?}, entities={})",
        args.file.display(),
        report.report.format,
        doc.entities.len()
    );
    if fixed > 0 {
        println!("  Auto-fixed items   : {fixed}");
    }
    println!(
        "  Geometry issues    : {} (blocking errors: {})",
        plan.issues.len(),
        plan.blocking_error_count
    );
    println!(
        "  Cut / Engrave / Lead: {:.2} mm / {:.2} mm / {:.2} mm",
        plan.stats.total_cut_mm, plan.stats.total_engrave_mm, plan.stats.total_lead_mm
    );
    println!(
        "  Rapid travel / Jumps: {:.2} mm ({} jumps)",
        plan.stats.total_rapid_mm, plan.stats.rapid_jump_count
    );
    println!(
        "  Estimated time     : {:.2} s | Total cost: {:.2}",
        plan.stats.estimated_total_time_s, plan.cost.total_cost
    );

    if let Some(json_path) = &args.out_json {
        fs::write(json_path, serde_json::to_string_pretty(&plan)?)?;
        println!("  Saved CAM JSON     : {}", json_path.display());
    }

    if plan.blocking_error_count == 0 && !plan.toolpath.segments.is_empty() {
        let compiled = compile_to_phsoft(
            &plan.toolpath,
            &doc.layers,
            WireProfile::PhSoft34,
            FramingMode::Checksum16Header,
        )?;
        println!(
            "  Compiled PhSoft34  : {} raw bytes -> {} packet(s)",
            compiled.raw_bytes.len(),
            compiled.packets.len()
        );
        if let Some(bin_path) = &args.out_bin {
            fs::write(bin_path, &compiled.raw_bytes)?;
            println!("  Saved PhSoft bin   : {}", bin_path.display());
        }
    }
    Ok(())
}

fn run_cam_demo() -> Result<(), Box<dyn std::error::Error>> {
    let mut doc = Document::new("BeeWorks CAM Demo", 1300.0, 900.0);
    let cut_layer = doc.ensure_layer_for_pen(0);
    let engrave_layer = doc.ensure_layer_for_pen(1);
    if let Some(l) = doc.layers.iter_mut().find(|l| l.id == engrave_layer) {
        l.params.work_mode = WorkMode::Engrave;
        l.params.scan_gap_mm = 0.4;
    }

    // Add outer contour before inner hole to showcase automatic In-to-Out sorting.
    let outer_id = doc.add_entity(
        cut_layer,
        Path2D::rectangle(50.0, 50.0, 120.0, 80.0, 0.0)?,
        Some("OuterFrame".into()),
    );
    let hole_id = doc.add_entity(
        cut_layer,
        Path2D::rectangle(75.0, 75.0, 25.0, 25.0, 0.0)?,
        Some("InnerHole".into()),
    );
    doc.add_entity(
        engrave_layer,
        Path2D::rectangle(115.0, 70.0, 40.0, 20.0, 0.0)?,
        Some("EngraveBadge".into()),
    );

    let plan = build_cam_plan(
        &doc,
        &CheckConfig::default(),
        &OptimizeConfig {
            inside_first: true,
            algorithm: SortAlgorithm::TwoOpt,
            auto_start_point: true,
            lead_kind: LeadType::Line,
            lead_in_mm: 2.0,
            lead_out_mm: 1.5,
            kerf_mm: 0.2,
            ..Default::default()
        },
        120.0,
        45.0,
    );
    assert_eq!(plan.blocking_error_count, 0);
    let compiled = compile_to_phsoft(
        &plan.toolpath,
        &doc.layers,
        WireProfile::PhSoft34,
        FramingMode::Checksum16Header,
    )?;

    let first_cut_entity = plan
        .toolpath
        .segments
        .iter()
        .find(|s| s.kind == bw_cam::MoveKind::Cut)
        .and_then(|s| s.entity_id);
    assert_eq!(first_cut_entity, Some(hole_id));
    assert_ne!(hole_id, outer_id);

    println!("=== BeeWorks CAM Offline Demo ===");
    println!("  In-to-Out verified : hole_id={hole_id} before outer_id={outer_id}");
    println!(
        "  Distances          : cut={:.2} mm | engrave={:.2} mm | lead={:.2} mm | rapid={:.2} mm",
        plan.stats.total_cut_mm,
        plan.stats.total_engrave_mm,
        plan.stats.total_lead_mm,
        plan.stats.total_rapid_mm
    );
    println!(
        "  Time & Cost        : {:.2} s | R$ {:.2}",
        plan.stats.estimated_total_time_s, plan.cost.total_cost
    );
    println!(
        "  PhSoft34 Output    : {} raw bytes across {} packet(s) (<= 1024 B)",
        compiled.raw_bytes.len(),
        compiled.packets.len()
    );
    Ok(())
}

fn run_scan() -> Result<(), Box<dyn std::error::Error>> {
    let ports = list_all_serial_ports()?;
    if ports.is_empty() {
        println!("No serial COM ports detected on this machine.");
        return Ok(());
    }
    println!("Detected serial ports:");
    let mut ftdi_count = 0usize;
    for dev in ports {
        let tag = if dev.is_ftdi {
            ftdi_count += 1;
            "[FTDI BeeWorks-Compatible]"
        } else if dev.vid != 0 {
            "[USB Non-FTDI]"
        } else {
            "[Native/Virtual COM]"
        };
        println!(
            "  - {:<8} VID={:04X} PID={:04X} {} product={:?} serial={:?}",
            dev.port_name, dev.vid, dev.pid, tag, dev.product, dev.serial_number
        );
    }
    println!("Total FTDI compatible ports: {ftdi_count}");
    Ok(())
}

fn run_udp_echo_test() -> Result<(), Box<dyn std::error::Error>> {
    let mock_ctrl = UdpSocket::bind("127.0.0.1:0")?;
    let ctrl_port = mock_ctrl.local_addr()?.port();
    mock_ctrl.set_read_timeout(Some(Duration::from_secs(2)))?;

    let handle = thread::spawn(move || -> std::io::Result<()> {
        let mut buf = [0u8; 1024];
        let (n, peer) = mock_ctrl.recv_from(&mut buf)?;
        let req = TransportPacket::from_wire_bytes(&buf[..n], WireProfile::PhSoft34)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e.to_string()))?;
        let mut ack_payload = req.payload;
        ack_payload.extend_from_slice(&[0xC6, 0x00]);
        let resp = TransportPacket::from_payload(ack_payload);
        mock_ctrl.send_to(&resp.to_wire_bytes(WireProfile::PhSoft34), peer)?;
        Ok(())
    });

    let cfg = UdpConfig::new_for_loopback(ctrl_port, 0, Duration::from_secs(2));
    let mut transport = UdpNetworkTransport::new(cfg);
    if let Some(tap) = build_wire_tap(true) {
        transport = transport.with_wire_tap(tap);
    }
    let mut session = LaserSession::new(transport, WireProfile::PhSoft34);
    session.connect()?;
    let reply = session.send_command(&DeviceCommand::GetDeviceStatus)?;
    handle
        .join()
        .map_err(|_| "loopback server thread panicked")??;
    println!("UDP echo loopback OK. Decoded reply: {}", format_hex(&reply));
    Ok(())
}

fn connect_and_run(
    conn: &ConnectionArgs,
    timeout_ms: u64,
    run_usb: impl FnOnce(LaserSession<FtdiSerialTransport>) -> Result<(), Box<dyn std::error::Error>>,
    run_udp: impl FnOnce(LaserSession<UdpNetworkTransport>) -> Result<(), Box<dyn std::error::Error>>,
) -> Result<(), Box<dyn std::error::Error>> {
    let profile: WireProfile = conn.profile.into();
    let tap = build_wire_tap(conn.hex_dump);
    if let Some(device_ip) = conn.udp {
        let cfg = UdpConfig::new(
            device_ip,
            conn.port,
            conn.local_ip,
            conn.local_port,
            Duration::from_millis(timeout_ms),
            2,
        )?;
        let mut transport = UdpNetworkTransport::new(cfg);
        if let Some(t) = tap {
            transport = transport.with_wire_tap(t);
        }
        run_udp(LaserSession::new(transport, profile))
    } else {
        let port = resolve_usb_port(conn.usb.clone())?;
        let mut cfg = SerialConfig::lasersoft_default(port);
        cfg.baud_rate = conn.baud;
        cfg.timeout = Duration::from_millis(timeout_ms);
        let mut transport = FtdiSerialTransport::new(cfg);
        if let Some(t) = tap {
            transport = transport.with_wire_tap(t);
        }
        run_usb(LaserSession::new(transport, profile))
    }
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let cli = Cli::parse();
    let res = match cli.command {
        Commands::Scan => run_scan(),
        Commands::UdpEchoTest => run_udp_echo_test(),
        Commands::DiffParams(args) => run_diff_params(&args),
        Commands::CalPulse(args) => run_cal_pulse(&args),
        Commands::CalRotary(args) => run_cal_rotary(&args),
        Commands::Import(args) => run_import_cmd(&args),
        Commands::CadDemo => run_cad_demo(),
        Commands::CamPlan(args) => run_cam_plan(&args),
        Commands::CamDemo => run_cam_demo(),
        Commands::Probe(args) => connect_and_run(
            &args.conn,
            args.timeout_ms,
            |s| run_session_probe(s, &args),
            |s| run_session_probe(s, &args),
        ),
        Commands::Info(args) => connect_and_run(
            &args.conn,
            args.timeout_ms,
            run_session_info,
            run_session_info,
        ),
        Commands::Telemetry(args) => connect_and_run(
            &args.conn,
            args.timeout_ms,
            run_session_telemetry,
            run_session_telemetry,
        ),
        Commands::DumpParams(args) => connect_and_run(
            &args.conn,
            args.timeout_ms,
            |s| run_session_dump_params(s, &args.out),
            |s| run_session_dump_params(s, &args.out),
        ),
    };

    if let Err(err) = res {
        eprintln!("Error: {err}");
        std::process::exit(1);
    }
}
