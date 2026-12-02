use crate::encoding::{encode_u14, encode_u32_5byte, WireProfile};
use crate::error::Result;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Logical group of controller registers extracted from `ParamMgr.dll` and `LaserSoft.exe`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum RegisterGroup {
    Status,
    Telemetry,
    CardIdentity,
    AxisRangeAndLimits,
    FactoryLaserAndIo,
    UserCraftsParams,
}

impl RegisterGroup {
    pub fn as_str(self) -> &'static str {
        match self {
            RegisterGroup::Status => "Status",
            RegisterGroup::Telemetry => "Telemetry",
            RegisterGroup::CardIdentity => "CardIdentity",
            RegisterGroup::AxisRangeAndLimits => "AxisRangeAndLimits",
            RegisterGroup::FactoryLaserAndIo => "FactoryLaserAndIo",
            RegisterGroup::UserCraftsParams => "UserCraftsParams",
        }
    }
}

/// Representation / physical scaling of a 32-bit controller register.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ValueScale {
    RawU32,
    MicrometersToMm,
    Ascii4Be,
    Ascii2Be,
    BitFlags,
    DateCode,
}

/// Safety access policy for a register.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccessMode {
    ReadOnly,
    ReadWrite,
}

/// Metadata entry describing a known 14-bit controller register.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegisterDef {
    pub id: u16,
    pub group: RegisterGroup,
    pub name: &'static str,
    pub scale: ValueScale,
    pub access: AccessMode,
}

const fn reg(
    id: u16,
    group: RegisterGroup,
    name: &'static str,
    scale: ValueScale,
    access: AccessMode,
) -> RegisterDef {
    RegisterDef {
        id,
        group,
        name,
        scale,
        access,
    }
}

/// Complete catalog of controller registers mapped from `ParamMgr.dll` and `LaserSoft.exe`.
pub const REGISTER_CATALOG: &[RegisterDef] = &[
    // Status (ParamMgr_GetDeviceStatus)
    reg(0x0200, RegisterGroup::Status, "status_flags", ValueScale::BitFlags, AccessMode::ReadOnly),
    reg(0x0201, RegisterGroup::Status, "status_doc_state", ValueScale::RawU32, AccessMode::ReadOnly),
    reg(0x0202, RegisterGroup::Status, "status_work_state", ValueScale::BitFlags, AccessMode::ReadOnly),
    reg(0x0203, RegisterGroup::Status, "status_io_or_hw", ValueScale::BitFlags, AccessMode::ReadOnly),
    reg(0x0204, RegisterGroup::Status, "status_aux_flags", ValueScale::BitFlags, AccessMode::ReadOnly),

    // Live Telemetry (positions, origin, active state)
    reg(0x0208, RegisterGroup::Telemetry, "telemetry_0208", ValueScale::RawU32, AccessMode::ReadOnly),
    reg(0x0211, RegisterGroup::Telemetry, "telemetry_0211", ValueScale::RawU32, AccessMode::ReadOnly),
    reg(0x0221, RegisterGroup::Telemetry, "origin_x_um", ValueScale::MicrometersToMm, AccessMode::ReadWrite),
    reg(0x0231, RegisterGroup::Telemetry, "origin_y_um", ValueScale::MicrometersToMm, AccessMode::ReadWrite),
    reg(0x0223, RegisterGroup::Telemetry, "head_pos_x_um", ValueScale::MicrometersToMm, AccessMode::ReadOnly),
    reg(0x0233, RegisterGroup::Telemetry, "head_pos_y_um", ValueScale::MicrometersToMm, AccessMode::ReadOnly),

    // Card Identity & Lock Info (ReadCode_CardInfo)
    reg(0x0307, RegisterGroup::CardIdentity, "card_status_mode", ValueScale::RawU32, AccessMode::ReadOnly),
    reg(0x01E5, RegisterGroup::CardIdentity, "board_revision_offset", ValueScale::RawU32, AccessMode::ReadOnly),
    reg(0x01BA, RegisterGroup::CardIdentity, "board_tag_hi", ValueScale::Ascii4Be, AccessMode::ReadOnly),
    reg(0x01BB, RegisterGroup::CardIdentity, "board_tag_lo", ValueScale::Ascii2Be, AccessMode::ReadOnly),
    reg(0x0183, RegisterGroup::CardIdentity, "machine_key_hi", ValueScale::Ascii4Be, AccessMode::ReadOnly),
    reg(0x0184, RegisterGroup::CardIdentity, "machine_key_lo", ValueScale::Ascii2Be, AccessMode::ReadOnly),
    reg(0x0185, RegisterGroup::CardIdentity, "secondary_code_hi", ValueScale::Ascii4Be, AccessMode::ReadOnly),
    reg(0x0186, RegisterGroup::CardIdentity, "secondary_code_lo", ValueScale::Ascii2Be, AccessMode::ReadOnly),
    reg(0x0187, RegisterGroup::CardIdentity, "tertiary_code_hi", ValueScale::Ascii4Be, AccessMode::ReadOnly),
    reg(0x0188, RegisterGroup::CardIdentity, "tertiary_code_lo", ValueScale::Ascii2Be, AccessMode::ReadOnly),
    reg(0x01E1, RegisterGroup::CardIdentity, "extended_tag_hi", ValueScale::Ascii4Be, AccessMode::ReadOnly),
    reg(0x01E2, RegisterGroup::CardIdentity, "extended_tag_lo", ValueScale::Ascii4Be, AccessMode::ReadOnly),
    reg(0x01C0, RegisterGroup::CardIdentity, "date_code_a", ValueScale::DateCode, AccessMode::ReadOnly),
    reg(0x01C1, RegisterGroup::CardIdentity, "date_code_b", ValueScale::DateCode, AccessMode::ReadOnly),
    reg(0x0189, RegisterGroup::CardIdentity, "lock_periods", ValueScale::RawU32, AccessMode::ReadOnly),
    reg(0x0181, RegisterGroup::CardIdentity, "date_code_c", ValueScale::DateCode, AccessMode::ReadOnly),
    reg(0x017F, RegisterGroup::CardIdentity, "card_aux_017f", ValueScale::RawU32, AccessMode::ReadOnly),

    // Axis Range and Limits (X, Y, Z, U)
    reg(0x0026, RegisterGroup::AxisRangeAndLimits, "work_area_x_um", ValueScale::MicrometersToMm, AccessMode::ReadWrite),
    reg(0x0036, RegisterGroup::AxisRangeAndLimits, "work_area_y_um", ValueScale::MicrometersToMm, AccessMode::ReadWrite),
    reg(0x0124, RegisterGroup::AxisRangeAndLimits, "axis_x_param_0124", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x0125, RegisterGroup::AxisRangeAndLimits, "axis_x_param_0125", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x0128, RegisterGroup::AxisRangeAndLimits, "axis_x_param_0128", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x0134, RegisterGroup::AxisRangeAndLimits, "axis_y_param_0134", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x0135, RegisterGroup::AxisRangeAndLimits, "axis_y_param_0135", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x0138, RegisterGroup::AxisRangeAndLimits, "axis_y_param_0138", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x0148, RegisterGroup::AxisRangeAndLimits, "axis_z_param_0148", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x0149, RegisterGroup::AxisRangeAndLimits, "axis_z_param_0149", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x014A, RegisterGroup::AxisRangeAndLimits, "axis_z_param_014a", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x014B, RegisterGroup::AxisRangeAndLimits, "axis_z_param_014b", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x0158, RegisterGroup::AxisRangeAndLimits, "axis_u_param_0158", ValueScale::RawU32, AccessMode::ReadWrite),

    // Factory Laser & IO Config
    reg(0x0004, RegisterGroup::FactoryLaserAndIo, "factory_0004", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x0005, RegisterGroup::FactoryLaserAndIo, "factory_0005", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x000C, RegisterGroup::FactoryLaserAndIo, "factory_000c", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x000E, RegisterGroup::FactoryLaserAndIo, "factory_000e", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x0010, RegisterGroup::FactoryLaserAndIo, "factory_0010", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x0011, RegisterGroup::FactoryLaserAndIo, "factory_0011", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x0012, RegisterGroup::FactoryLaserAndIo, "factory_0012", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x0013, RegisterGroup::FactoryLaserAndIo, "factory_0013", ValueScale::RawU32, AccessMode::ReadWrite),

    // User & Crafts Parameters
    reg(0x0100, RegisterGroup::UserCraftsParams, "user_0100", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x0101, RegisterGroup::UserCraftsParams, "user_0101", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x0102, RegisterGroup::UserCraftsParams, "user_0102", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x0109, RegisterGroup::UserCraftsParams, "user_0109", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x010A, RegisterGroup::UserCraftsParams, "user_010a", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x010C, RegisterGroup::UserCraftsParams, "user_010c", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x010D, RegisterGroup::UserCraftsParams, "user_010d", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x02F5, RegisterGroup::UserCraftsParams, "crafts_02f5", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x02F6, RegisterGroup::UserCraftsParams, "crafts_02f6", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x02F7, RegisterGroup::UserCraftsParams, "crafts_02f7", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x02F8, RegisterGroup::UserCraftsParams, "crafts_02f8", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x02F9, RegisterGroup::UserCraftsParams, "crafts_02f9", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x02FA, RegisterGroup::UserCraftsParams, "crafts_02fa", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x02FB, RegisterGroup::UserCraftsParams, "crafts_02fb", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x02FC, RegisterGroup::UserCraftsParams, "crafts_02fc", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x02FD, RegisterGroup::UserCraftsParams, "crafts_02fd", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x0313, RegisterGroup::UserCraftsParams, "crafts_0313", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x0314, RegisterGroup::UserCraftsParams, "crafts_0314", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x0315, RegisterGroup::UserCraftsParams, "crafts_0315", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x0316, RegisterGroup::UserCraftsParams, "crafts_0316", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x031A, RegisterGroup::UserCraftsParams, "crafts_031a", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x031D, RegisterGroup::UserCraftsParams, "crafts_031d", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x031E, RegisterGroup::UserCraftsParams, "crafts_031e", ValueScale::RawU32, AccessMode::ReadWrite),
    reg(0x031F, RegisterGroup::UserCraftsParams, "crafts_031f", ValueScale::RawU32, AccessMode::ReadWrite),
];

/// Looks up metadata for a known register ID.
pub fn lookup_register(id: u16) -> Option<&'static RegisterDef> {
    REGISTER_CATALOG.iter().find(|r| r.id == id)
}

/// Returns all register IDs belonging to `group` in catalog order.
pub fn registers_in_group(group: RegisterGroup) -> Vec<u16> {
    REGISTER_CATALOG
        .iter()
        .filter(|r| r.group == group)
        .map(|r| r.id)
        .collect()
}

/// Returns all known register IDs in catalog order.
pub fn all_catalog_registers() -> Vec<u16> {
    REGISTER_CATALOG.iter().map(|r| r.id).collect()
}

/// Encodes a single 9-byte register write command: `[0xDA, 0x01, hi7(reg), lo7(reg), 5-byte u32]`.
pub fn encode_write_register(reg: u16, value: u32) -> Result<[u8; 9]> {
    let [hi, lo] = encode_u14(reg)?;
    let val = encode_u32_5byte(value);
    Ok([0xDA, 0x01, hi, lo, val[0], val[1], val[2], val[3], val[4]])
}

/// Encodes a batch of register writes into a contiguous command buffer.
pub fn encode_write_registers(entries: &[(u16, u32)]) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(entries.len() * 9);
    for &(reg, value) in entries {
        out.extend_from_slice(&encode_write_register(reg, value)?);
    }
    Ok(out)
}

/// Single register reading captured in a backup snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegisterSnapshotEntry {
    pub register: u16,
    pub name: String,
    pub group: String,
    pub raw_u32: Option<u32>,
    pub error: Option<String>,
}

/// Full controller parameter snapshot for offline diffing and safe rollback before calibration writes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegisterSnapshot {
    pub captured_at_unix: u64,
    pub endpoint: String,
    pub wire_profile: WireProfile,
    pub entries: Vec<RegisterSnapshotEntry>,
}

/// Difference detected between two `RegisterSnapshot` captures.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegisterDiff {
    pub register: u16,
    pub name: String,
    pub before: Option<u32>,
    pub after: Option<u32>,
}

impl RegisterSnapshot {
    /// Compares `self` (before) against `other` (after), returning modified/added/removed registers sorted by ID.
    pub fn diff(&self, other: &RegisterSnapshot) -> Vec<RegisterDiff> {
        let mut map: BTreeMap<u16, (String, Option<u32>, Option<u32>)> = BTreeMap::new();

        for entry in &self.entries {
            map.insert(
                entry.register,
                (entry.name.clone(), entry.raw_u32, None),
            );
        }
        for entry in &other.entries {
            map.entry(entry.register)
                .and_modify(|slot| {
                    if slot.0.is_empty() {
                        slot.0 = entry.name.clone();
                    }
                    slot.2 = entry.raw_u32;
                })
                .or_insert_with(|| (entry.name.clone(), None, entry.raw_u32));
        }

        map.into_iter()
            .filter_map(|(register, (name, before, after))| {
                if before != after {
                    Some(RegisterDiff {
                        register,
                        name,
                        before,
                        after,
                    })
                } else {
                    None
                }
            })
            .collect()
    }
}
