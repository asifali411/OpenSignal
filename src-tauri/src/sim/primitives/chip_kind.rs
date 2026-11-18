use serde::{Deserialize, Serialize};

use crate::sim::primitives::{id::ChipDefId, pin_kind::PinDir};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChipKind {
  In1,
  Out1,
  Nand,
  And,
  Or,
  Not,
  Nor,
  Xor,
  Xnor,
  Splitter,
  Merger,
  Clock,
  Seg7,
  Custom(ChipDefId),
}

impl ChipKind {
  pub fn pin_dirs(&self) -> Option<Vec<PinDir>> {
    let dirs = match self {
      ChipKind::In1 => vec![PinDir::Out],
      ChipKind::Out1 => vec![PinDir::In],
      ChipKind::Nand
      | ChipKind::And
      | ChipKind::Or
      | ChipKind::Nor
      | ChipKind::Xor
      | ChipKind::Xnor => {
        vec![PinDir::In, PinDir::In, PinDir::Out]
      }
      ChipKind::Not => vec![PinDir::In, PinDir::Out],
      ChipKind::Clock => vec![PinDir::Out],
      ChipKind::Seg7 => vec![PinDir::In; 7],
      ChipKind::Splitter | ChipKind::Merger | ChipKind::Custom(_) => return None,
    };
    Some(dirs)
  }
}
