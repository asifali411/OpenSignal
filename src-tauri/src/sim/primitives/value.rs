use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum LogicValue {
  Bit(bool),
  Bus(Vec<bool>),
  Unknown,
}

pub type Value = LogicValue;
