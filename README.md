# Meridian Optics

An open-source optical design workbench in its first development milestone. Meridian is a working name. The initial target is sequential imaging on Linux and macOS, from a single lens through an optimized multi-element design.

**[Explore the roadmap and focus lab](Meridian.html)** · [Milestones](ROADMAP.md) · [Task tracker](TRACKER.md) · [Architecture](docs/architecture.md)

Download or open `Meridian.html` in a modern browser with JavaScript enabled. It is a standalone file with no server, external assets or network requests. Repository hosting sites may show the source until you download it.

## Try the first experiment

Select **Focus lab** and switch between **Paraxial focus** and **Minimum RMS**. A spherical lens brings rays near its rim to a focus slightly sooner than rays near the axis. Moving the detector about 0.53 mm toward the lens reduces the geometric RMS spot radius by about two thirds.

| 10 mm parallel beam | Gap behind lens | RMS spot radius |
| --- | ---: | ---: |
| Paraxial focus | 49.153 mm | 39.26 µm |
| Minimum RMS | 48.625 mm | 13.11 µm |

The offline viewer projects rays precomputed by the Rust tracer. The prescription is fixed. The CPU library supports sequences of centered spheres and planes with circular clear apertures, constant indices and collimated input. It returns one transmitted or failed outcome per ray. The CLI uses one example and 128 equal-area rings. See [the independent calculation](docs/optics.md) for conventions and error budgets.

This is a feasibility prototype. There is no native editor, general file loader, dispersion, diffraction, optimization or GPU execution yet. Do not rely on this prototype for fabrication decisions.

## Build from source

Use a Linux or macOS machine with a system C linker and [rustup](https://rustup.rs/). The workspace selects Rust 1.90.0 and has no third-party Rust dependencies. Python 3.9+ and Make are used for developer checks and regenerating the offline page.

```sh
cargo run --locked
cargo run --locked -- --gap-mm 48.625
cargo run --locked -- --samples > rays.csv
make check
```

`--samples` outputs radial launch heights, exit heights, exit z relative to the rear vertex (all metres) and dimensionless slope. The final row is the marginal ray, excluded from RMS. The CLI accepts detector gaps of 0 through 100 mm.

## Development

- [Roadmap and exit tests](ROADMAP.md) · [35 initial tasks and prerequisites](TRACKER.md)
- [Architecture decisions](docs/architecture.md) · [GPU feasibility and benchmarks](docs/compute.md)
- [Desktop workflows](docs/workbench.md) · [Optical tests](docs/optics.md) · [Upstream research](docs/references.md)
- [Contribution and agent handoff](AGENTS.md) · [MIT license](LICENSE)

M0 has been tested locally on x86-64 Linux. A GitHub Actions matrix is configured for Linux and macOS. A macOS run and native app packaging are still outstanding.
