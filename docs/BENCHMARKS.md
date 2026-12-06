# ng-desktop-engine — Reproducible Benchmark & Validation Scorecard

> Generated automatically by `pnpm run bench:doc` (`scripts/run-benchmarks.mjs --with-rust --strict --write-doc`).

## Environment

- **Date (UTC):** `2026-12-06T21:33:14.989Z`
- **OS / Arch:** `Linux 7.0.0-44-generic (x64)`
- **CPU:** `AMD Ryzen 5 7600X 6-Core Processor` (12 logical cores)
- **Node.js:** `v25.2.1`
- **Rust:** `rustc 1.100.0 (0ef1bc386 2026-11-09)` (`--release` profile)

---

## 1. Binary & App Weight

- **Rust Engine Binary (`target/release/ng-native-engine`):** `3.04 MB` raw (`1.41 MB` gzipped)

| App Bundle             | `app.bundle.js` (Raw) | `app.bundle.js` (Gzip) | `main.ngb` | Budget (Raw) | Status |
| :--------------------- | --------------------: | ---------------------: | ---------: | -----------: | :----: |
| `ng-linux-counter`     |              651.3 KB |               148.8 KB |     6.5 KB |   <= 5120 KB |  PASS  |
| `ng-desktop-workbench` |              382.5 KB |                  89 KB |     8.9 KB |   <= 5120 KB |  PASS  |
| `ng-canvas-studio`     |              267.9 KB |                62.2 KB |       3 KB |   <= 5120 KB |  PASS  |

---

## 2. Live `--release` Process Metrics (Booted Angular Ivy Pokédex)

Measured by spawning `target/release/ng-native-engine --headless --test-ipc=stdio --config dist/ng-linux-counter/ng-desktop.runtime.json`:

| Metric                                     |                          Measured Value |     Budget | Status |
| :----------------------------------------- | --------------------------------------: | ---------: | :----: |
| **Cold Start (3-run median)**              | `92.6 ms` (runs: 90.89, 94.64, 92.6 ms) | <= 1000 ms |  PASS  |
| **Live Process Memory (`VmRSS`)**          |                              `77.45 MB` |  <= 128 MB |  PASS  |
| **Idle CPU Usage (500ms quiet window)**    |                                    `0%` |    <= 5.0% |  PASS  |
| **Stdio IPC `eval` Latency (50-call avg)** |                           `0.034 ms/op` |          — |  INFO  |

---

## 3. Rust Core Engine Throughput (`cargo test --release --test test_benchmarks`)

| Subsystem Benchmark                                             |    Measured Time / Value |   Budget | Status |
| :-------------------------------------------------------------- | -----------------------: | -------: | :----: |
| `Arena` 10,000 widget inserts + borrow-checked lookups          |                `1.34 ms` | < 200 ms |  PASS  |
| `BinaryOpCodec` 10,000 WireOps encode + decode                  | `1.66 ms` (297780 bytes) | < 250 ms |  PASS  |
| `parse_canvas_commands` 5,000 2D vector draw ops                |                `3.60 ms` | < 250 ms |  PASS  |
| `parse_gpu_commands` 1,000 WGSL GPU draw ops                    |                `0.35 ms` | < 200 ms |  PASS  |
| `NativeSqliteDatabase` 1,000 transactional inserts + `COUNT(*)` |                `1.14 ms` |        — |  PASS  |
| `AppPermissions` 100,000 scoped network/FS checks               |              `293.01 ms` |        — |  PASS  |
| Test Runner `VmRSS`                                             |               `10484 KB` |        — |  INFO  |

---

## 4. TypeScript / Angular Framework Throughput & Heap Consumption

| Benchmark                                                      | Measured Value |    Budget | Status |
| :------------------------------------------------------------- | -------------: | --------: | :----: |
| `FenwickOffsetTree` 100k rows + 10k `setSize` + 10k `offsetOf` |      `3.39 ms` | <= 250 ms |  PASS  |
| `sortGridRows` 10,000 rows multi-column stable sort            |      `8.64 ms` | <= 350 ms |  PASS  |
| `parseStylesCss` 1,000 CSS + `@media` parses                   |        `29 ms` | <= 400 ms |  PASS  |
| V8 Heap Delta (100k Fenwick + 10k Grid)                        |      `4.76 MB` |  <= 64 MB |  PASS  |

---

## 5. Security & Quality Parity

- **Static Permission Analysis (`analyzeProjectPermissions`):** 3/3 apps free of full-system-access (PASS)
- **Monorepo Package Parity (`scripts/packages-manifest.mjs`):** 9 canonical packages aligned across manifest, tsconfig, and docs catalog (PASS)

## Reproducing Locally

```bash
pnpm run build
cargo build --release
pnpm run bench:full
```
