//! Sistema › Energía y batería: planes de energía, modo de energía, pantalla y suspensión.
use crate::cambios;
use crate::filas::*;
use windows::Win32::Foundation::{ERROR_SUCCESS, HLOCAL, LocalFree};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::Power::*;
use windows::core::{GUID, s, w};

const PANTALLA: GUID = GUID::from_u128(0x7516b95f_f776_4464_8c53_06167f40cc99);
const APAGAR_PANTALLA: GUID = GUID::from_u128(0x3c0bc021_c8a8_4e07_a973_6b14cbcb2b7e);
const BRILLO: GUID = GUID::from_u128(0xaded5e82_b909_4619_9949_f5d71dac0bcb);
const SUSPENSION: GUID = GUID::from_u128(0x238c9fa8_0aad_41ed_83f4_97be242c8f20);
const SUSPENDER: GUID = GUID::from_u128(0x29f6c1db_86da_48c5_9fdb_f2b67b1f44da);
const HIBERNAR: GUID = GUID::from_u128(0x9d7815a6_7ee4_497e_8888_515a05f02364);
const BOTONES: GUID = GUID::from_u128(0x4f971e89_eebd_4455_a8de_9e59040e7347);
const BOTON_ENCENDIDO: GUID = GUID::from_u128(0x7648efa3_dd9c_4e3e_b566_50f929386280);
const BOTON_SUSPENDER: GUID = GUID::from_u128(0x96996bc0_ad50_47ec_923b_6f41874dd9eb);
