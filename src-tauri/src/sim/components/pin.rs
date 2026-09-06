use crate::sim::primitives::{
  id::{ChipId, PinId},
  pin_kind::PinKind,
  value::Value,
};

#[derive(Debug, Clone)]
pub struct Pin {
  pub id: PinId,
  pub kind: PinKind,
  pub chip: ChipId,
}
