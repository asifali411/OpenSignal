# OpenSignal

A desktop digital logic simulator. Build circuits from gates, wire them together on an infinite canvas, package them into reusable chips, and watch signals propagate in real time.

OpenSignal is built with **Tauri**, a **React 19** frontend, and a **Rust** simulation engine.

> [!WARNING]
> **OpenSignal is under heavy construction and will NOT work properly.**
> Expect bugs, crashes, missing features, and unfinished UI. Behavior can change between commits, and **saved projects and chips may break or become unreadable after updates**. Don't rely on it for anything important yet, and keep backups of any circuits you care about.
>
> Bug reports and feedback are very welcome in the issue tracker.

## Features

**Circuit design**
- Infinite canvas with pan and zoom, grid snapping, and chip dragging
- Click-and-drag wiring with routed wires and hover highlighting
- Undo and redo for every edit

**Chips**
- Built-in chips: input, output, logic gates, splitter, merger, clock, and 7-segment display
- **Custom chips:** save any circuit as a chip, reuse it, and nest it inside other chips
- Chip definitions are versioned, so changes propagate to every instance
- Cycle detection prevents a chip from containing itself
- Import and export chips to share them between projects

**Simulation**
- Rust engine with an event-driven evaluation queue and gate delays
- Multi-bit signals with width validation
- Adjustable simulation speed, single-step mode, and a configurable clock
- Compiled chips and command coalescing for large circuits

**Projects**
- Create, open, and delete projects from the home screen
- Autosave, plus manual save and load
- Light and dark themes

## Getting started

### Prerequisites

- [Node.js](https://nodejs.org/) 18 or later
- [Rust](https://www.rust-lang.org/tools/install) (latest stable)
- Platform dependencies for Tauri. See the [Tauri prerequisites guide](https://tauri.app/start/prerequisites/) for Windows, macOS, and Linux.

### Run in development

```bash
git clone https://github.com/asifali411/OpenSignal.git
cd OpenSignal
npm install
npm run tauri dev
```

### Build for production

```bash
npm run tauri build
```

Installers and binaries are written to `src-tauri/target/release/bundle/`.

## Usage

1. From the home screen, create a new project or open an existing one.
2. Pick chips from the tray and click the canvas to place them.
3. Drag from one pin to another to create a wire.
4. Toggle input chips to drive the circuit and read the results on output chips and displays.
5. Use the speed control to slow down, pause, or step through the simulation.
6. To make a reusable component, build the circuit with input and output chips, then save it as a chip. It will appear in the tray.

## Architecture

OpenSignal separates the interface from the simulation. The UI never evaluates logic itself. It sends **commands** to the engine and receives **events** back.

```
React UI  ──commands──▶  Tauri bridge  ──▶  Rust simulator
   ▲                                              │
   └────────────── events (changed values) ◀──────┘
```

- **Frontend (`src/`)**: React 19, canvas rendering, context providers for project, world, canvas, and chip state.
- **Bridge**: batched command submission with coalescing, and subscriptions that deliver only changed values.
- **Engine (`src-tauri/`)**: circuits, chips, pins, nets, an evaluation queue, validation, and logic evaluation.

## Testing

```bash
cd src-tauri
cargo test      # logic gates, circuit components, validation
cargo bench     # simulator performance benchmarks
```

## Roadmap

- Migration tooling for circuits saved with the pre-redesign version
- More built-in chips (flip-flops, registers, memory)
- Waveform and logic analyzer view
- Prebuilt release binaries

## Contributing

Contributions are welcome. To get started:

1. Fork the repository and create a branch from `main`.
2. Make your changes, and run `cargo test` before opening a PR.
3. Open a pull request describing what changed and why.

Bug reports and feature ideas are welcome in the issue tracker.

## License

Released under the [MIT License](LICENSE).