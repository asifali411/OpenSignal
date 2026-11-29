use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LogicValue {
  Bit(bool),
  Bus(Vec<bool>),
  Unknown,
}

impl LogicValue {
  pub fn from_bit(value: bool) -> Self {
    Self::Bit(value)
  }

  pub fn from_bits_lsb(bits: impl IntoIterator<Item = bool>) -> Self {
    Self::Bus(bits.into_iter().collect())
  }

  pub fn from_u64(value: u64, width: u32) -> Self {
    Self::Bus((0..width).map(|index| (value >> index) & 1 == 1).collect())
  }

  pub fn zero(width: u32) -> Self {
    Self::Bus(vec![false; width as usize])
  }

  pub fn width(&self) -> Option<u32> {
    match self {
      Self::Bit(_) => Some(1),
      Self::Bus(bits) => Some(bits.len() as u32),
      Self::Unknown => None,
    }
  }

  pub fn as_bits(&self) -> Option<&[bool]> {
    match self {
      Self::Bus(bits) => Some(bits),
      _ => None,
    }
  }

  pub fn to_bits(&self) -> Option<Vec<bool>> {
    match self {
      Self::Bit(value) => Some(vec![*value]),
      Self::Bus(bits) => Some(bits.clone()),
      Self::Unknown => None,
    }
  }

  pub fn bit_at(&self, index: u32) -> Option<bool> {
    match self {
      Self::Bit(value) => (index == 0).then_some(*value),
      Self::Bus(bits) => bits.get(index as usize).copied(),
      Self::Unknown => None,
    }
  }

  pub fn to_u64(&self) -> Option<u64> {
    let bits = self.to_bits()?;

    if bits.len() > 64 {
      return None;
    }

    let mut value = 0u64;
    for (index, bit) in bits.iter().enumerate() {
      if *bit {
        value |= 1 << index;
      }
    }

    Some(value)
  }

  pub fn is_unknown(&self) -> bool {
    matches!(self, Self::Unknown)
  }

  pub fn is_high(&self) -> bool {
    matches!(self, Self::Bit(true))
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn bus_bits_are_least_significant_first() {
    let value = LogicValue::from_u64(0b1010, 4);
    assert_eq!(value, LogicValue::Bus(vec![false, true, false, true]));
    assert_eq!(value.bit_at(0), Some(false));
    assert_eq!(value.bit_at(1), Some(true));
    assert_eq!(value.bit_at(2), Some(false));
    assert_eq!(value.bit_at(3), Some(true));
    assert_eq!(value.to_u64(), Some(0b1010));
  }

  #[test]
  fn bus_width_and_zero() {
    let bus = LogicValue::zero(8);
    assert_eq!(bus.width(), Some(8));
    assert_eq!(bus.to_bits(), Some(vec![false; 8]));
    assert_eq!(LogicValue::Bit(true).width(), Some(1));
    assert_eq!(LogicValue::Unknown.width(), None);
  }

  #[test]
  fn bit_value_behaves_like_a_one_bit_bus() {
    let value = LogicValue::from_bit(true);
    assert_eq!(value.to_bits(), Some(vec![true]));
    assert_eq!(value.bit_at(0), Some(true));
    assert_eq!(value.bit_at(1), None);
    assert_eq!(value.to_u64(), Some(1));
  }

  #[test]
  fn oversized_bus_cannot_convert_to_integer() {
    let value = LogicValue::zero(65);
    assert_eq!(value.to_u64(), None);
  }

  #[test]
  fn unknown_has_no_bits() {
    assert!(LogicValue::Unknown.is_unknown());
    assert!(!LogicValue::Unknown.is_high());
    assert_eq!(LogicValue::Unknown.to_bits(), None);
    assert_eq!(LogicValue::Unknown.bit_at(0), None);
  }

  #[test]
  fn bus_round_trips_through_serde() {
    let value = LogicValue::Bus(vec![true, false, true, true]);
    let json = serde_json::to_string(&value).unwrap();
    assert_eq!(json, "{\"Bus\":[true,false,true,true]}");
    assert_eq!(serde_json::from_str::<LogicValue>(&json).unwrap(), value);
  }
}
