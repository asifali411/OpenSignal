use std::{
  collections::HashMap,
  env,
  time::{Duration, Instant},
};

use open_signal_lib::sim::{
  components::{chip::Chip, circuit::Circuit, net::Net, pin::Pin},
  evaluation::{settle, MAX_SETTLE_ITERATIONS},
  primitives::{
    chip_kind::ChipKind,
    id::{ChipInstId, NetId, PinId},
    pin_kind::PinDir,
    value::LogicValue,
  },
};
use uuid::Uuid;

const DEFAULT_SIZES: [usize; 3] = [1_000, 10_000, 100_000];
const RUNS: usize = 3;

fn main() {
  let sizes = requested_sizes();

  println!(
    "{:>10} {:>12} {:>12} {:>14} {:>14}",
    "gates", "build (ms)", "settle (ms)", "ns/gate/settle", "gates/sec"
  );

  for gates in sizes {
    let build_time = Instant::now();
    let (mut circuit, sources) = build_wide_circuit(gates);
    let build = build_time.elapsed();

    let mut best = Duration::MAX;

    for run in 0..RUNS {
      let values = HashMap::from([
        (sources[0], LogicValue::Bit(run % 2 == 0)),
        (sources[1], LogicValue::Bit(run % 2 != 0)),
      ]);
      let started = Instant::now();
      settle(
        &mut circuit,
        &HashMap::new(),
        &values,
        MAX_SETTLE_ITERATIONS,
      );
      best = best.min(started.elapsed());
    }

    let nanos = best.as_secs_f64() * 1e9;
    let per_gate = nanos / gates as f64;
    let per_second = gates as f64 / best.as_secs_f64();

    println!(
      "{:>10} {:>12.2} {:>12.2} {:>14.1} {:>14.0}",
      gates,
      build.as_secs_f64() * 1e3,
      best.as_secs_f64() * 1e3,
      per_gate,
      per_second
    );
  }
}

fn requested_sizes() -> Vec<usize> {
  if let Ok(raw) = env::var("OPEN_SIGNAL_BENCH_GATES") {
    let sizes: Vec<usize> = raw
      .split(',')
      .filter_map(|value| value.trim().parse().ok())
      .collect();

    if !sizes.is_empty() {
      return sizes;
    }
  }

  let sizes: Vec<usize> = env::args()
    .skip(1)
    .filter_map(|arg| arg.parse().ok())
    .collect();

  if sizes.is_empty() {
    DEFAULT_SIZES.to_vec()
  } else {
    sizes
  }
}

fn build_wide_circuit(gates: usize) -> (Circuit, [PinId; 2]) {
  let mut circuit = Circuit::new();
  let mut source_pins = Vec::with_capacity(2);
  let mut nets = Vec::with_capacity(2);

  for _ in 0..2 {
    let chip_id = ChipInstId(Uuid::new_v4());
    let pin_id = PinId(Uuid::new_v4());

    let mut chip = Chip::new(chip_id, ChipKind::In1);
    chip.pin_order = vec![pin_id];
    circuit.add_chip(chip);

    let mut pin = Pin::new(pin_id, PinDir::Out, chip_id);
    pin.value = LogicValue::Bit(false);
    circuit.add_pin(pin);

    let mut net = Net::new(NetId(Uuid::new_v4()));
    net.add_output(pin_id);
    nets.push(net);
    source_pins.push(pin_id);
  }

  for _ in 0..gates {
    let chip_id = ChipInstId(Uuid::new_v4());
    let input_a = PinId(Uuid::new_v4());
    let input_b = PinId(Uuid::new_v4());
    let output = PinId(Uuid::new_v4());

    let mut chip = Chip::new(chip_id, ChipKind::Nand);
    chip.pin_order = vec![input_a, input_b, output];
    circuit.add_chip(chip);

    circuit.add_pin(Pin::new(input_a, PinDir::In, chip_id));
    circuit.add_pin(Pin::new(input_b, PinDir::In, chip_id));

    let mut output_pin = Pin::new(output, PinDir::Out, chip_id);
    output_pin.value = LogicValue::Bit(false);
    circuit.add_pin(output_pin);

    nets[0].add_input(input_a);
    nets[1].add_input(input_b);
  }

  for net in nets {
    circuit.add_net(net);
  }

  (circuit, [source_pins[0], source_pins[1]])
}
