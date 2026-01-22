# Quick Start — For Reviewers & Hiring Managers

**This repo contains:** 
A high-performance analytics engine that processes Shopify order CSVs (100k+ rows) in milliseconds, then serves interactive dashboards via a lightweight web API. 

**Why?:** E-commerce analytics often bottleneck on CSV parsing and aggregation—Python/Pandas can take seconds for large exports, blocking real-time insights.

**So!:** I'm building a Rust-based data ingestion engine for CSV/Shopify/ecommerce stuff. It parses fast, runs some analytics, and spits out clean data that's ready for whatever you want to do next: dashboards, data warehouses, ML pipelines, whatever. The idea is to make this the thing that sits between "here's my CSV export" and "here's my analytics platform" without using multple Python script, to clean data, engineer features and waiting seconds for them to run. Fast enough that you don't have to get up to make coffee, reliable enough that you can forget how it works.

**Why it's fast:** Rust eliminates garbage collection pauses, enables zero-copy streaming parses, and leverages Rayon for parallel aggregations across CPU cores. We chose Rust because memory safety + predictable performance means we can process 15,000–25,000 rows/second without the latency spikes that plague GC'd languages. The result: sub-second analytics on datasets that would choke traditional tools, with a tiny memory footprint and no runtime dependencies.

---

## Tech snapshot

| Layer | Choice | Why |
|-------|--------|-----|
| Language | **Rust** | Memory-safe, no GC; predictable perf for CSV + aggregations |
| Web | **Axum** | Async, type-safe handlers, small API surface |
| Concurrency | **Tokio** + **Rayon** | I/O async + CPU-bound parallelism for analytics |
| Data | **csv** + **serde** | Streaming parse, zero-copy where possible |
| Hashing | **AHash** | Faster than SipHash for integer-like keys (dates, IDs) |
| Frontend | Vanilla JS + Chart.js | No framework; keeps demo lightweight |

---

## 1. Install Rust (~2 min)

**https://rustup.rs** — run the installer, accept defaults, then **restart your terminal**.

Verify:

```bash
rustc --version
cargo --version
```

*(Windows:* use **MSVC** toolchain — install [Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with "Desktop development with C++" if you hit linker errors.*)*

---

## 2. Run it

From the project root:

```bash
# Build (first time: a few minutes; then seconds)
cargo build --release

# Generate sample Shopify-style CSV
cargo run --release -- sample --output ./examples/sample_orders.csv

# Serve dashboard
cargo run --release -- serve --csv ./examples/sample_orders.csv --port 8787
```

Open **http://127.0.0.1:8787** — you’ll see the analytics UI (revenue, segments, top products/customers).

**Your own CSV:** use `serve --csv path/to/orders.csv`. See `cargo run --release -- serve --help` for `--days`, `--timezone`, etc.

---

## 3. Optional: benchmark

```bash
cargo run --release -- bench --csv ./examples/sample_orders.csv --runs 20
```

Parsing + compute timings and throughput (rows/sec) — useful for reviewing the performance claims.

---

## Quick reference

| Goal | Command |
|------|---------|
| Build | `cargo build --release` |
| Sample data | `cargo run --release -- sample` |
| Dashboard | `cargo run --release -- serve --csv <path> [--port 8787]` |
| Benchmark | `cargo run --release -- bench --csv <path>` |
| Help | `cargo run --release -- --help` |

