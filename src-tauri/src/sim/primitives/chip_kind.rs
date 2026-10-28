use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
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
