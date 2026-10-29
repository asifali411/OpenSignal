use serde::{Deserialize, Serialize};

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
  Custom(String),
}
