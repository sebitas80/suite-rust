//! Aplicaciones: instaladas, predeterminadas, las que arrancan solas y las opciones avanzadas.
use crate::cambios::{self, Raiz, de_ancho};
use crate::filas::*;
use crate::fondo;
use kit::shell;
use std::path::PathBuf;
use std::sync::Mutex;
use windows::ApplicationModel::PackageSignatureKind;
use windows::Management::Deployment::PackageManager;
use windows::Win32::System::Com::{CoTaskMemFree, IBindCtx};
use windows::Win32::UI::Shell::{ASSOCF_NONE, ASSOCSTR_FRIENDLYAPPNAME, AssocQueryStringW, IShellItem, OAIF_ALLOW_REGISTRATION, OAIF_REGISTER_EXT, OPENASINFO, SHCreateItemFromParsingName, SHOpenWithDialog, SIGDN_NORMALDISPLAY};
use windows::core::{HSTRING, PCWSTR, PWSTR};

