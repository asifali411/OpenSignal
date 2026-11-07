use crate::sim::primitives::value::LogicValue;

pub fn nand(a: &LogicValue, b: &LogicValue) -> LogicValue {
  match (a, b) {
    (LogicValue::Bit(x), LogicValue::Bit(y)) => LogicValue::Bit(!(*x && *y)),
    (LogicValue::Bit(false), LogicValue::Unknown)
    | (LogicValue::Unknown, LogicValue::Bit(false)) => LogicValue::Bit(true),
    (LogicValue::Bus(x), LogicValue::Bus(y)) => {
      if x.len() != y.len() {
        return LogicValue::Unknown;
      }
      LogicValue::Bus(x.iter().zip(y.iter()).map(|(x, y)| !(*x && *y)).collect())
    }
    _ => LogicValue::Unknown,
  }
}

pub fn not(a: &LogicValue) -> LogicValue {
  nand(a, a)
}

pub fn and(a: &LogicValue, b: &LogicValue) -> LogicValue {
  not(&nand(a, b))
}

pub fn or(a: &LogicValue, b: &LogicValue) -> LogicValue {
  nand(&not(a), &not(b))
}

pub fn nor(a: &LogicValue, b: &LogicValue) -> LogicValue {
  not(&or(a, b))
}

pub fn xor(a: &LogicValue, b: &LogicValue) -> LogicValue {
  let n = nand(a, b);
  nand(&nand(a, &n), &nand(b, &n))
}

pub fn xnor(a: &LogicValue, b: &LogicValue) -> LogicValue {
  not(&xor(a, b))
}

pub fn split_bus(value: &LogicValue, width: u32) -> Option<Vec<bool>> {
  match value {
    LogicValue::Bus(bits) if bits.len() == width as usize => Some(bits.clone()),
    LogicValue::Bit(bit) if width == 1 => Some(vec![*bit]),
    _ => None,
  }
}

pub fn merge_bits(bits: &[bool]) -> LogicValue {
  if bits.len() == 1 {
    LogicValue::Bit(bits[0])
  } else {
    LogicValue::Bus(bits.to_vec())
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn nand_truth_table() {
    assert_eq!(
      nand(&LogicValue::Bit(false), &LogicValue::Bit(false)),
      LogicValue::Bit(true)
    );
    assert_eq!(
      nand(&LogicValue::Bit(false), &LogicValue::Bit(true)),
      LogicValue::Bit(true)
    );
    assert_eq!(
      nand(&LogicValue::Bit(true), &LogicValue::Bit(false)),
      LogicValue::Bit(true)
    );
    assert_eq!(
      nand(&LogicValue::Bit(true), &LogicValue::Bit(true)),
      LogicValue::Bit(false)
    );
  }

  #[test]
  fn derived_gates() {
    let t = LogicValue::Bit(true);
    let f = LogicValue::Bit(false);
    assert_eq!(not(&t), f);
    assert_eq!(not(&f), t);
    assert_eq!(and(&t, &t), t);
    assert_eq!(and(&t, &f), f);
    assert_eq!(or(&t, &f), t);
    assert_eq!(or(&f, &f), f);
    assert_eq!(xor(&t, &f), t);
    assert_eq!(xor(&t, &t), f);
  }

  #[test]
  fn unknown_propagation() {
    let u = LogicValue::Unknown;
    let t = LogicValue::Bit(true);
    assert_eq!(nand(&u, &u), LogicValue::Unknown);
    assert_eq!(and(&u, &LogicValue::Bit(false)), LogicValue::Bit(false));
    assert_eq!(or(&u, &t), t);
  }

  #[test]
  fn gates_operate_bitwise_on_matching_buses() {
    let a = LogicValue::Bus(vec![false, true, true, false]);
    let b = LogicValue::Bus(vec![true, true, false, false]);
    assert_eq!(nand(&a, &b), LogicValue::Bus(vec![true, false, true, true]));
    assert_eq!(
      and(&a, &b),
      LogicValue::Bus(vec![false, true, false, false])
    );
    assert_eq!(or(&a, &b), LogicValue::Bus(vec![true, true, true, false]));
    assert_eq!(xor(&a, &b), LogicValue::Bus(vec![true, false, true, false]));
  }

  #[test]
  fn mismatched_bus_widths_are_unknown() {
    let a = LogicValue::Bus(vec![true, false]);
    let b = LogicValue::Bus(vec![true, false, true]);
    assert_eq!(nand(&a, &b), LogicValue::Unknown);
  }

  #[test]
  fn split_and_merge_preserve_bit_order() {
    let bus = LogicValue::Bus(vec![true, false, true, false]);
    let bits = split_bus(&bus, 4).unwrap();
    assert_eq!(bits, vec![true, false, true, false]);
    assert_eq!(merge_bits(&bits), bus);
  }

  #[test]
  fn split_and_merge_handle_single_bit_values() {
    let bit = LogicValue::Bit(true);
    assert_eq!(split_bus(&bit, 1), Some(vec![true]));
    assert_eq!(merge_bits(&[true]), bit);
    assert_eq!(split_bus(&bit, 2), None);
  }
}
